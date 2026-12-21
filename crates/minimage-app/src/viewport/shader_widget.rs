use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use iced::mouse;
use iced::widget::shader::{self, Action, Pipeline, Primitive, Viewport};
use iced::{Event, Point, Rectangle};
use minimage_core::decoder::types::DecodedFrame;
use minimage_core::gpu::engine::DevelopParams;
use minimage_core::wgpu;

use crate::viewport::camera::SpringCamera;

#[derive(Debug, Clone, Copy, Default)]
pub struct GlassRegion {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub tint_alpha: f32,
    pub active: bool,
    pub bright: bool,
    /// When true, `aero_viewport.wgsl` also renders a 20-tap GPU frosted blur behind this rect.
    /// When false, the rect still shields floating Iced v3.2 glass overlays from photo pan/zoom/grab.
    pub blur_backdrop: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewportUniforms {
    viewport: [f32; 2],
    img_size: [f32; 2],
    pan: [f32; 2],
    scale: f32,
    rotation: f32,
    flip_h: f32,
    has_image: f32,
    has_after: f32,
    split_active: f32,
    split_x: f32,
    clipping_warn: f32,
    dpr: f32,
    time: f32,
    dev_a: [f32; 4],
    dev_b: [f32; 4],
    vignette_pad: [f32; 4],
    glass_rects: [[f32; 4]; 6],
    glass_meta: [[f32; 4]; 6],
}

#[derive(Debug, Clone)]
pub enum ViewportEvent {
    ZoomAtCursor { x: f32, y: f32, multiplier: f32 },
    PanDelta { dx: f32, dy: f32 },
    SplitDrag { ratio: f32 },
    DoubleClick { x: f32, y: f32 },
    ViewportResized { width: f32, height: f32 },
    ClickCanvasOutsidePopovers,
}

#[derive(Debug, Default)]
pub struct ViewportInteractionState {
    dragging_pan: bool,
    dragging_split: bool,
    last_cursor: Option<Point>,
    last_click_at: Option<Instant>,
    last_click_pos: Option<Point>,
    last_bounds_size: (f32, f32),
}

pub struct AeroViewportProgram {
    pub base_frame: Option<(u64, Arc<DecodedFrame>)>,
    pub after_frame: Option<(u64, Arc<DecodedFrame>)>,
    pub camera: SpringCamera,
    pub develop: DevelopParams,
    pub split_active: bool,
    pub split_x: f32,
    pub clipping_warn: bool,
    pub glass_regions: [GlassRegion; 6],
    pub modal_open: bool,
    pub popover_open: bool,
    pub backdrop_alpha: f32,
    pub panel_alpha: f32,
    pub time_sec: f32,
}

impl shader::Program<ViewportEvent> for AeroViewportProgram {
    type State = ViewportInteractionState;
    type Primitive = AeroViewportPrimitive;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<ViewportEvent>> {
        // Track layout resize cleanly without swallowing pointer interactions
        if !matches!(event, Event::Mouse(_))
            && ((state.last_bounds_size.0 - bounds.width).abs() > 0.5
                || (state.last_bounds_size.1 - bounds.height).abs() > 0.5)
        {
            state.last_bounds_size = (bounds.width, bounds.height);
            return Some(Action::publish(ViewportEvent::ViewportResized {
                width: bounds.width,
                height: bounds.height,
            }));
        }

        // Block all viewport interactions while a modal scrim is active
        if self.modal_open {
            state.dragging_pan = false;
            state.dragging_split = false;
            state.last_cursor = None;
            return None;
        }

        let Some(pos) = cursor.position_in(bounds) else {
            if let Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event {
                state.dragging_pan = false;
                state.dragging_split = false;
                state.last_cursor = None;
            }
            return None;
        };

        // Ignore mouse interaction when hovering inside an active floating VisionOS glass panel
        // or the top spatial header / Dynamic Island strip (y <= 58)
        let inside_glass = pos.y <= 58.0
            || self.glass_regions.iter().any(|g| {
                g.active
                    && pos.x >= g.x
                    && pos.x <= g.x + g.w
                    && pos.y >= g.y
                    && pos.y <= g.y + g.h
            });
        if inside_glass && !state.dragging_pan && !state.dragging_split {
            return None;
        }

        self.base_frame.as_ref()?;

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if self.popover_open {
                    return None;
                }
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 60.0,
                };
                if dy.abs() > 0.001 {
                    let mult = if dy > 0.0 { 1.16 } else { 1.0 / 1.16 };
                    return Some(
                        Action::publish(ViewportEvent::ZoomAtCursor {
                            x: pos.x,
                            y: pos.y,
                            multiplier: mult,
                        })
                        .and_capture(),
                    );
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.popover_open {
                    return Some(
                        Action::publish(ViewportEvent::ClickCanvasOutsidePopovers).and_capture(),
                    );
                }
                // Check if grabbing the Before/After Split Curtain handle/line
                if self.split_active {
                    let split_px = self.split_x * bounds.width;
                    if (pos.x - split_px).abs() <= 18.0 {
                        state.dragging_split = true;
                        state.last_cursor = Some(pos);
                        return Some(Action::capture());
                    }
                }

                // Double-click detection -> Fit <-> 100% (time < 300ms AND distance <= 8px)
                let now = Instant::now();
                if let (Some(prev), Some(prev_pos)) = (state.last_click_at, state.last_click_pos) {
                    let dist = ((pos.x - prev_pos.x).powi(2) + (pos.y - prev_pos.y).powi(2)).sqrt();
                    if now.duration_since(prev).as_millis() < 300 && dist <= 8.0 {
                        state.last_click_at = None;
                        state.last_click_pos = None;
                        state.dragging_pan = false;
                        return Some(
                            Action::publish(ViewportEvent::DoubleClick { x: pos.x, y: pos.y })
                                .and_capture(),
                        );
                    }
                }
                state.last_click_at = Some(now);
                state.last_click_pos = Some(pos);
                state.dragging_pan = true;
                state.last_cursor = Some(pos);
                return Some(Action::capture());
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging_pan || state.dragging_split {
                    state.dragging_pan = false;
                    state.dragging_split = false;
                    state.last_cursor = None;
                    return Some(Action::capture());
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging_split {
                    let ratio = (pos.x / bounds.width.max(1.0)).clamp(0.03, 0.97);
                    return Some(Action::publish(ViewportEvent::SplitDrag { ratio }).and_capture());
                }
                if state.dragging_pan {
                    if let Some(prev) = state.last_cursor {
                        let dx = pos.x - prev.x;
                        let dy = pos.y - prev.y;
                        state.last_cursor = Some(pos);
                        if dx.abs() > 0.01 || dy.abs() > 0.01 {
                            return Some(
                                Action::publish(ViewportEvent::PanDelta { dx, dy }).and_capture(),
                            );
                        }
                    }
                }
            }
            _ => {}
        }

        None
    }

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        AeroViewportPrimitive {
            base_frame: self.base_frame.clone(),
            after_frame: self.after_frame.clone(),
            camera: self.camera.clone(),
            develop: self.develop.clone(),
            split_active: self.split_active,
            split_x: self.split_x,
            clipping_warn: self.clipping_warn,
            glass_regions: self.glass_regions,
            modal_open: self.modal_open,
            backdrop_alpha: self.backdrop_alpha,
            panel_alpha: self.panel_alpha,
            time_sec: self.time_sec,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.modal_open || self.popover_open {
            return mouse::Interaction::default();
        }
        if state.dragging_split {
            return mouse::Interaction::ResizingHorizontally;
        }
        if state.dragging_pan {
            return mouse::Interaction::Grabbing;
        }
        if let Some(pos) = cursor.position_in(bounds) {
            let inside_glass = pos.y <= 58.0
                || self.glass_regions.iter().any(|g| {
                    g.active
                        && pos.x >= g.x
                        && pos.x <= g.x + g.w
                        && pos.y >= g.y
                        && pos.y <= g.y + g.h
                });
            if inside_glass {
                return mouse::Interaction::default();
            }
            if self.split_active && self.base_frame.is_some() {
                let split_px = self.split_x * bounds.width;
                if (pos.x - split_px).abs() <= 16.0 {
                    return mouse::Interaction::ResizingHorizontally;
                }
            }
            if self.base_frame.is_some() {
                return mouse::Interaction::Grab;
            }
        }
        mouse::Interaction::default()
    }
}

#[derive(Debug)]
pub struct AeroViewportPrimitive {
    base_frame: Option<(u64, Arc<DecodedFrame>)>,
    after_frame: Option<(u64, Arc<DecodedFrame>)>,
    camera: SpringCamera,
    develop: DevelopParams,
    split_active: bool,
    split_x: f32,
    clipping_warn: bool,
    glass_regions: [GlassRegion; 6],
    modal_open: bool,
    backdrop_alpha: f32,
    panel_alpha: f32,
    time_sec: f32,
}

pub struct AeroViewportPipeline {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    fallback_tex: wgpu::Texture,
    fallback_view: wgpu::TextureView,
    base_id: u64,
    base_tex: Option<wgpu::Texture>,
    base_view: Option<wgpu::TextureView>,
    after_id: u64,
    after_tex: Option<wgpu::Texture>,
    after_view: Option<wgpu::TextureView>,
    bind_group: wgpu::BindGroup,
}

impl AeroViewportPipeline {
    fn upload_clamped_rgba_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &DecodedFrame,
        label: &str,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let max_dim = device.limits().max_texture_dimension_2d.max(1);
        if frame.width > max_dim || frame.height > max_dim {
            let s = (max_dim as f64) / (frame.width.max(frame.height) as f64);
            let nw = (frame.width as f64 * s).floor().max(1.0) as u32;
            let nh = (frame.height as f64 * s).floor().max(1.0) as u32;
            if let Ok(resized) = minimage_core::decoder::resize_rgba_simd(
                &frame.rgba,
                frame.width,
                frame.height,
                nw,
                nh,
            ) {
                return Self::create_rgba_texture(device, queue, nw, nh, &resized, label);
            }
            // Safe nearest fallback downscale so we never panic wgpu or mismatch dimensions
            let mut down = vec![0u8; (nw as usize) * (nh as usize) * 4];
            let sw = frame.width as usize;
            let sh = frame.height as usize;
            for y in 0..nh as usize {
                let sy = (y * sh / nh as usize).min(sh.saturating_sub(1));
                for x in 0..nw as usize {
                    let sx = (x * sw / nw as usize).min(sw.saturating_sub(1));
                    let si = (sy * sw + sx) * 4;
                    let di = (y * nw as usize + x) * 4;
                    if si + 4 <= frame.rgba.len() {
                        down[di..di + 4].copy_from_slice(&frame.rgba[si..si + 4]);
                    }
                }
            }
            Self::create_rgba_texture(device, queue, nw, nh, &down, label)
        } else {
            Self::create_rgba_texture(device, queue, frame.width, frame.height, &frame.rgba, label)
        }
    }

    fn create_rgba_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        rgba: &[u8],
        label: &str,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let w = width.max(1);
        let h = height.max(1);
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let expected = (w as usize) * (h as usize) * 4;
        if rgba.len() >= expected {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba[..expected],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }

        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        (tex, view)
    }

    fn rebuild_bind_group(&mut self, device: &wgpu::Device) {
        let base_v = self.base_view.as_ref().unwrap_or(&self.fallback_view);
        let after_v = self
            .after_view
            .as_ref()
            .unwrap_or(base_v);

        self.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aero_viewport_bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(base_v),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(after_v),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
    }
}

impl Pipeline for AeroViewportPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aero_viewport.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("aero_viewport.wgsl").into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aero_viewport_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aero_viewport_pl"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("aero_viewport_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aero_viewport_uniforms"),
            size: std::mem::size_of::<ViewportUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("aero_viewport_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let (fallback_tex, fallback_view) =
            Self::create_rgba_texture(device, queue, 1, 1, &[12, 18, 28, 255], "aero_fallback");

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aero_viewport_bg_init"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&fallback_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&fallback_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        Self {
            pipeline,
            bgl,
            uniform_buf,
            sampler,
            fallback_tex,
            fallback_view,
            base_id: 0,
            base_tex: None,
            base_view: None,
            after_id: 0,
            after_tex: None,
            after_view: None,
            bind_group,
        }
    }
}

impl Primitive for AeroViewportPrimitive {
    type Pipeline = AeroViewportPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let mut dirty_bg = false;

        // Upload base photo texture ONCE per frame_id change (zero per-frame uploads!)
        match &self.base_frame {
            Some((id, frame)) if *id != pipeline.base_id => {
                let (tex, view) = AeroViewportPipeline::upload_clamped_rgba_texture(
                    device,
                    queue,
                    frame,
                    "aero_base_photo",
                );
                pipeline.base_tex = Some(tex);
                pipeline.base_view = Some(view);
                pipeline.base_id = *id;
                dirty_bg = true;
            }
            None if pipeline.base_id != 0 => {
                pipeline.base_tex = None;
                pipeline.base_view = None;
                pipeline.base_id = 0;
                dirty_bg = true;
            }
            _ => {}
        }

        // Upload comparison/AI frame texture ONCE when changed (also clamped to max_texture_dimension_2d!)
        match &self.after_frame {
            Some((id, frame)) if *id != pipeline.after_id => {
                let (tex, view) = AeroViewportPipeline::upload_clamped_rgba_texture(
                    device,
                    queue,
                    frame,
                    "aero_after_photo",
                );
                pipeline.after_tex = Some(tex);
                pipeline.after_view = Some(view);
                pipeline.after_id = *id;
                dirty_bg = true;
            }
            None if pipeline.after_id != 0 => {
                pipeline.after_tex = None;
                pipeline.after_view = None;
                pipeline.after_id = 0;
                dirty_bg = true;
            }
            _ => {}
        }

        if dirty_bg {
            pipeline.rebuild_bind_group(device);
        }

        let dpr = viewport.scale_factor();
        let phys_w = (bounds.width * dpr).max(1.0);
        let phys_h = (bounds.height * dpr).max(1.0);

        let (img_w, img_h) = match &self.base_frame {
            Some((_, f)) => (f.width as f32, f.height as f32),
            None => (1.0, 1.0),
        };

        let mut glass_rects = [[0.0f32; 4]; 6];
        let mut glass_meta = [[0.0f32; 4]; 6];
        for (i, g) in self.glass_regions.iter().enumerate() {
            glass_rects[i] = [g.x * dpr, g.y * dpr, g.w * dpr, g.h * dpr];
            glass_meta[i] = [
                g.radius * dpr,
                g.tint_alpha,
                if g.active && g.blur_backdrop { 1.0 } else { 0.0 },
                if g.bright { 1.0 } else { 0.0 },
            ];
        }

        let uniforms = ViewportUniforms {
            viewport: [phys_w, phys_h],
            img_size: [img_w, img_h],
            pan: [self.camera.pan_x * dpr, self.camera.pan_y * dpr],
            scale: self.camera.scale * dpr,
            rotation: self.camera.rotation_deg.to_radians(),
            flip_h: if self.camera.flip_h { -1.0 } else { 1.0 },
            has_image: if self.base_frame.is_some() { 1.0 } else { 0.0 },
            has_after: if self.after_frame.is_some() { 1.0 } else { 0.0 },
            split_active: if self.split_active { 1.0 } else { 0.0 },
            split_x: self.split_x,
            clipping_warn: if self.clipping_warn { 1.0 } else { 0.0 },
            dpr,
            time: self.time_sec,
            dev_a: [
                self.develop.exposure,
                self.develop.contrast,
                self.develop.highlights,
                self.develop.shadows,
            ],
            dev_b: [
                self.develop.temperature,
                self.develop.tint,
                self.develop.saturation,
                self.develop.vibrance,
            ],
            vignette_pad: [
                self.develop.vignette,
                self.backdrop_alpha,
                if self.modal_open { 1.0 } else { 0.0 },
                self.panel_alpha,
            ],
            glass_rects,
            glass_meta,
        };

        queue.write_buffer(&pipeline.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        let _ = &pipeline.fallback_tex;
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..4, 0..1);
        true
    }
}
