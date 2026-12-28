use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::decoder::raw_pipeline::cpu_demosaic_bayer;
use crate::decoder::types::RawBayerData;
use crate::gpu::probe::GpuEngineInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistogramData {
    pub r: Vec<u32>,
    pub g: Vec<u32>,
    pub b: Vec<u32>,
    pub luma: Vec<u32>,
    pub total_pixels: u32,
    pub shadow_clip_pct: f32,
    pub highlight_clip_pct: f32,
    pub compute_ms: f64,
    pub backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopParams {
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub temperature: f32,
    pub tint: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub vignette: f32,
}

impl Default for DevelopParams {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            temperature: 0.0,
            tint: 0.0,
            saturation: 0.0,
            vibrance: 0.0,
            vignette: 0.0,
        }
    }
}

impl DevelopParams {
    pub fn is_identity(&self) -> bool {
        self.exposure.abs() <= 0.001
            && self.contrast.abs() <= 0.001
            && self.highlights.abs() <= 0.001
            && self.shadows.abs() <= 0.001
            && self.temperature.abs() <= 0.001
            && self.tint.abs() <= 0.001
            && self.saturation.abs() <= 0.001
            && self.vibrance.abs() <= 0.001
            && self.vignette.abs() <= 0.001
    }
}

/// Non-destructive normalized crop rectangle (`0.0..=1.0`) + fine horizon straighten (`-45°..=+45°`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropStraightenParams {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub straighten_deg: f32,
}

impl Default for CropStraightenParams {
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
            straighten_deg: 0.0,
        }
    }
}

impl CropStraightenParams {
    pub const MIN_SPAN: f32 = 0.05;

    pub fn is_identity(&self) -> bool {
        self.left <= 0.0005
            && self.top <= 0.0005
            && self.right >= 0.9995
            && self.bottom >= 0.9995
            && self.straighten_deg.abs() <= 0.01
    }

    pub fn is_cropped(&self) -> bool {
        self.left > 0.0005 || self.top > 0.0005 || self.right < 0.9995 || self.bottom < 0.9995
    }

    pub fn sanitized(&self) -> Self {
        let mut l = self.left.clamp(0.0, 1.0 - Self::MIN_SPAN);
        let mut t = self.top.clamp(0.0, 1.0 - Self::MIN_SPAN);
        let mut r = self.right.clamp(Self::MIN_SPAN, 1.0);
        let mut b = self.bottom.clamp(Self::MIN_SPAN, 1.0);
        if r - l < Self::MIN_SPAN {
            r = (l + Self::MIN_SPAN).min(1.0);
            l = (r - Self::MIN_SPAN).max(0.0);
        }
        if b - t < Self::MIN_SPAN {
            b = (t + Self::MIN_SPAN).min(1.0);
            t = (b - Self::MIN_SPAN).max(0.0);
        }
        Self {
            left: l,
            top: t,
            right: r,
            bottom: b,
            straighten_deg: self.straighten_deg.clamp(-45.0, 45.0),
        }
    }

    pub fn output_dimensions(&self, width: u32, height: u32) -> (u32, u32) {
        let s = self.sanitized();
        let ow = ((s.right - s.left) * width as f32).round().max(1.0) as u32;
        let oh = ((s.bottom - s.top) * height as f32).round().max(1.0) as u32;
        (ow.min(width.max(1)), oh.min(height.max(1)))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatteCompositeOptions {
    /// 0=Transparent, 1=Solid, 2=Gradient, 3=AI Bokeh Blur
    pub backdrop_mode: u32,
    pub edge_feather: f32,
    pub edge_shift: f32,
    pub decontaminate: f32,
    pub backdrop_a: [f32; 4],
    pub backdrop_b: [f32; 4],
    pub bokeh_radius: f32,
}

impl Default for MatteCompositeOptions {
    fn default() -> Self {
        Self {
            backdrop_mode: 0,
            edge_feather: 0.25,
            edge_shift: 0.0,
            decontaminate: 0.65,
            backdrop_a: [0.06, 0.08, 0.13, 1.0],
            backdrop_b: [0.16, 0.13, 0.10, 1.0],
            bokeh_radius: 10.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HistogramUniform {
    width: u32,
    height: u32,
    _pad0: u32,
    _pad1: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawDemosaicUniform {
    width: u32,
    height: u32,
    cfa_pattern: u32,
    _pad: u32,
    black_level: [f32; 4],
    white_level: [f32; 4],
    wb_coeffs: [f32; 4],
    cam_to_srgb_r: [f32; 4],
    cam_to_srgb_g: [f32; 4],
    cam_to_srgb_b: [f32; 4],
    exposure_mult: f32,
    _pad1: f32,
    _pad2: f32,
    _pad3: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DevelopMatteUniform {
    width: u32,
    height: u32,
    has_mask: u32,
    backdrop_mode: u32,
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    temperature: f32,
    tint: f32,
    saturation: f32,
    vibrance: f32,
    vignette: f32,
    edge_feather: f32,
    edge_shift: f32,
    decontaminate: f32,
    backdrop_a: [f32; 4],
    backdrop_b: [f32; 4],
    bokeh_radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

pub struct GpuEngine {
    pub info: GpuEngineInfo,
    device: wgpu::Device,
    queue: wgpu::Queue,
    max_storage_bytes: u64,
    histogram_pipeline: wgpu::ComputePipeline,
    histogram_bgl: wgpu::BindGroupLayout,
    raw_pipeline: wgpu::ComputePipeline,
    raw_bgl: wgpu::BindGroupLayout,
    develop_pipeline: wgpu::ComputePipeline,
    develop_bgl: wgpu::BindGroupLayout,
}

impl GpuEngine {
    /// Initializes the DX12-primary `wgpu` Compute Engine (only instantiating Vulkan/GL if DX12 fails).
    pub fn new() -> Result<Self, String> {
        let dx12_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });

        let adapter = pollster::block_on(dx12_instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok()
        .or_else(|| {
            let fallback_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
                ..Default::default()
            });
            pollster::block_on(fallback_instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            }))
            .ok()
        })
        .or_else(|| {
            pollster::block_on(dx12_instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
            .ok()
        })
        .ok_or_else(|| "No wgpu DX12/Vulkan adapter available".to_string())?;

        let ad_info = adapter.get_info();
        let ad_limits = adapter.limits();

        let max_storage_bytes = ad_limits
            .max_storage_buffer_binding_size
            .min(512 * 1024 * 1024);
        let max_buf_bytes = ad_limits.max_buffer_size.min(512 * 1024 * 1024);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("MinImage DX12 Compute Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: ad_limits.max_texture_dimension_2d,
                    max_storage_buffer_binding_size: max_storage_bytes,
                    max_buffer_size: max_buf_bytes,
                    ..wgpu::Limits::default()
                },
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            },
        ))
        .map_err(|e| format!("wgpu request_device failed: {e}"))?;

        let info = GpuEngineInfo {
            available: true,
            adapter_name: ad_info.name,
            backend: format!("{:?}", ad_info.backend),
            device_type: format!("{:?}", ad_info.device_type),
            driver: ad_info.driver,
            driver_info: ad_info.driver_info,
            max_texture_dim: ad_limits.max_texture_dimension_2d,
            error: None,
        };

        // 1. Histogram Compute Pipeline
        let hist_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("histogram.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/histogram.wgsl").into()),
        });
        let histogram_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hist_bgl"),
            entries: &[
                uniform_entry(0),
                storage_ro_entry(1),
                storage_rw_entry(2),
            ],
        });
        let hist_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hist_pl"),
            bind_group_layouts: &[&histogram_bgl],
            push_constant_ranges: &[],
        });
        let histogram_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("hist_pipeline"),
            layout: Some(&hist_pl),
            module: &hist_shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // 2. RAW Malvar-He-Cutler Demosaic Pipeline
        let raw_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("raw_demosaic.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/raw_demosaic.wgsl").into()),
        });
        let raw_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("raw_bgl"),
            entries: &[
                uniform_entry(0),
                storage_ro_entry(1),
                storage_rw_entry(2),
            ],
        });
        let raw_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("raw_pl"),
            bind_group_layouts: &[&raw_bgl],
            push_constant_ranges: &[],
        });
        let raw_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("raw_pipeline"),
            layout: Some(&raw_pl),
            module: &raw_shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // 3. Develop + AI Matte Pipeline
        let dev_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("develop_and_matte.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/develop_and_matte.wgsl").into()),
        });
        let develop_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dev_bgl"),
            entries: &[
                uniform_entry(0),
                storage_ro_entry(1),
                storage_ro_entry(2),
                storage_rw_entry(3),
            ],
        });
        let dev_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dev_pl"),
            bind_group_layouts: &[&develop_bgl],
            push_constant_ranges: &[],
        });
        let develop_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("dev_pipeline"),
            layout: Some(&dev_pl),
            module: &dev_shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        Ok(Self {
            info,
            device,
            queue,
            max_storage_bytes: max_storage_bytes as u64,
            histogram_pipeline,
            histogram_bgl,
            raw_pipeline,
            raw_bgl,
            develop_pipeline,
            develop_bgl,
        })
    }

    /// Computes exact 256-bin R, G, B, and Luminance histograms on DX12 GPU (< 0.5 ms).
    pub fn compute_histogram(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<HistogramData, String> {
        let started = Instant::now();
        let px_bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "Histogram dimensions overflow".to_string())?;
        if px_bytes == 0 || rgba.len() < px_bytes {
            return Err("Invalid RGBA buffer for GPU histogram".to_string());
        }
        if (px_bytes as u64) > self.max_storage_bytes {
            return Err("Image exceeds GPU storage buffer limit (using CPU histogram fallback)".to_string());
        }

        let u_data = HistogramUniform {
            width,
            height,
            _pad0: 0,
            _pad1: 0,
        };
        let u_buf = create_init_buffer(
            &self.device,
            "hist_u",
            bytemuck::bytes_of(&u_data),
            wgpu::BufferUsages::UNIFORM,
        );
        let px_buf = create_init_buffer(
            &self.device,
            "hist_px",
            &rgba[..px_bytes],
            wgpu::BufferUsages::STORAGE,
        );
        let bins_bytes = 1024 * std::mem::size_of::<u32>();
        let out_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hist_out"),
            size: bins_bytes as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hist_read"),
            size: bins_bytes as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hist_bg"),
            layout: &self.histogram_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: px_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hist_enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("hist_pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.histogram_pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(width.div_ceil(16), height.div_ceil(16), 1);
        }
        enc.copy_buffer_to_buffer(&out_buf, 0, &read_buf, 0, bins_bytes as u64);
        self.queue.submit(Some(enc.finish()));

        let raw_bytes = map_read_buffer(&self.device, &read_buf)?;
        let bins: &[u32] = bytemuck::cast_slice(&raw_bytes);

        let r = bins[0..256].to_vec();
        let g = bins[256..512].to_vec();
        let b = bins[512..768].to_vec();
        let luma = bins[768..1024].to_vec();
        let total = width.saturating_mul(height).max(1);
        let shadow_clip_pct = (luma[0] as f32 / total as f32) * 100.0;
        let highlight_clip_pct = (luma[255] as f32 / total as f32) * 100.0;

        Ok(HistogramData {
            r,
            g,
            b,
            luma,
            total_pixels: total,
            shadow_clip_pct,
            highlight_clip_pct,
            compute_ms: started.elapsed().as_secs_f64() * 1000.0,
            backend: format!("wgpu-{}", self.info.backend),
        })
    }

    /// Runs 5x5 Malvar-He-Cutler Bayer RAW demosaic directly on DX12 GPU.
    pub fn demosaic_raw(&self, bayer: &RawBayerData, exposure_ev: f32) -> Result<Vec<u8>, String> {
        let px_count = (bayer.width as usize)
            .checked_mul(bayer.height as usize)
            .ok_or_else(|| "RAW dimensions overflow".to_string())?;
        if px_count == 0 || bayer.pixels.len() < px_count {
            return Err("RAW Bayer buffer shorter than width*height".to_string());
        }
        let out_size = (px_count as u64).saturating_mul(4);
        if out_size > self.max_storage_bytes {
            return Err("RAW output exceeds GPU storage buffer limit (using CPU demosaic fallback)".to_string());
        }

        // Pack u16 slice into 4-byte aligned bytes for WGSL storage<array<u32>>
        let mut raw_bytes: Vec<u8> = bytemuck::cast_slice(&bayer.pixels[..px_count]).to_vec();
        if !raw_bytes.len().is_multiple_of(4) {
            raw_bytes.resize(raw_bytes.len() + (4 - raw_bytes.len() % 4), 0);
        }

        let u_data = RawDemosaicUniform {
            width: bayer.width,
            height: bayer.height,
            cfa_pattern: bayer.cfa_pattern,
            _pad: 0,
            black_level: bayer.black_level,
            white_level: bayer.white_level,
            wb_coeffs: bayer.wb_coeffs,
            cam_to_srgb_r: bayer.cam_to_srgb[0],
            cam_to_srgb_g: bayer.cam_to_srgb[1],
            cam_to_srgb_b: bayer.cam_to_srgb[2],
            exposure_mult: 2.0f32.powf(exposure_ev),
            _pad1: 0.0,
            _pad2: 0.0,
            _pad3: 0.0,
        };

        let u_buf = create_init_buffer(
            &self.device,
            "raw_u",
            bytemuck::bytes_of(&u_data),
            wgpu::BufferUsages::UNIFORM,
        );
        let in_buf = create_init_buffer(
            &self.device,
            "raw_in",
            &raw_bytes,
            wgpu::BufferUsages::STORAGE,
        );
        let out_size = (px_count * 4) as u64;
        let out_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("raw_out"),
            size: out_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("raw_read"),
            size: out_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("raw_bg"),
            layout: &self.raw_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: in_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("raw_enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("raw_pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.raw_pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(bayer.width.div_ceil(16), bayer.height.div_ceil(16), 1);
        }
        enc.copy_buffer_to_buffer(&out_buf, 0, &read_buf, 0, out_size);
        self.queue.submit(Some(enc.finish()));

        map_read_buffer(&self.device, &read_buf)
    }

    /// Runs GPU non-destructive Develop + optional AI Alpha Matting Decontamination & Bokeh Composite.
    pub fn apply_develop_and_matte(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
        dev: &DevelopParams,
        alpha_mask: Option<&[u8]>,
        matte_opts: Option<&MatteCompositeOptions>,
    ) -> Result<Vec<u8>, String> {
        let px_count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| "Develop dimensions overflow".to_string())?;
        let byte_len = px_count
            .checked_mul(4)
            .ok_or_else(|| "Develop byte size overflow".to_string())?;
        if px_count == 0 || rgba.len() < byte_len {
            return Err("Invalid RGBA buffer for GPU develop/matte".to_string());
        }
        if (byte_len as u64) > self.max_storage_bytes {
            return Err("Image exceeds GPU storage buffer limit (using CPU develop fallback)".to_string());
        }

        let m_opts = matte_opts.cloned().unwrap_or_default();
        let has_mask = alpha_mask.is_some();

        let mut mask_aligned = if let Some(m) = alpha_mask {
            let mut v = m[..px_count.min(m.len())].to_vec();
            v.resize(px_count, 255);
            v
        } else {
            vec![255u8; 4]
        };
        if mask_aligned.len() % 4 != 0 {
            mask_aligned.resize(mask_aligned.len() + (4 - mask_aligned.len() % 4), 255);
        }

        let u_data = DevelopMatteUniform {
            width,
            height,
            has_mask: if has_mask { 1 } else { 0 },
            backdrop_mode: m_opts.backdrop_mode,
            exposure: dev.exposure,
            contrast: dev.contrast,
            highlights: dev.highlights,
            shadows: dev.shadows,
            temperature: dev.temperature,
            tint: dev.tint,
            saturation: dev.saturation,
            vibrance: dev.vibrance,
            vignette: dev.vignette,
            edge_feather: m_opts.edge_feather,
            edge_shift: m_opts.edge_shift,
            decontaminate: m_opts.decontaminate,
            backdrop_a: m_opts.backdrop_a,
            backdrop_b: m_opts.backdrop_b,
            bokeh_radius: m_opts.bokeh_radius,
            _pad0: 0.0,
            _pad1: 0.0,
            _pad2: 0.0,
        };

        let u_buf = create_init_buffer(
            &self.device,
            "dev_u",
            bytemuck::bytes_of(&u_data),
            wgpu::BufferUsages::UNIFORM,
        );
        let in_buf = create_init_buffer(
            &self.device,
            "dev_in",
            &rgba[..byte_len],
            wgpu::BufferUsages::STORAGE,
        );
        let mask_buf = create_init_buffer(
            &self.device,
            "dev_mask",
            &mask_aligned,
            wgpu::BufferUsages::STORAGE,
        );

        let out_size = byte_len as u64;
        let out_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dev_out"),
            size: out_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dev_read"),
            size: out_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dev_bg"),
            layout: &self.develop_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: in_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: mask_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dev_enc"),
            });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dev_pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.develop_pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(width.div_ceil(16), height.div_ceil(16), 1);
        }
        enc.copy_buffer_to_buffer(&out_buf, 0, &read_buf, 0, out_size);
        self.queue.submit(Some(enc.finish()));

        map_read_buffer(&self.device, &read_buf)
    }
}

/// CPU fallback histogram if no GPU adapter is present.
pub fn compute_histogram_cpu(rgba: &[u8], width: u32, height: u32) -> HistogramData {
    let started = Instant::now();
    let mut r = vec![0u32; 256];
    let mut g = vec![0u32; 256];
    let mut b = vec![0u32; 256];
    let mut luma = vec![0u32; 256];

    for px in rgba.as_chunks::<4>().0 {
        r[px[0] as usize] += 1;
        g[px[1] as usize] += 1;
        b[px[2] as usize] += 1;
        let l = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32)
            .round()
            .clamp(0.0, 255.0) as usize;
        luma[l] += 1;
    }

    let total = width.saturating_mul(height).max(1);
    HistogramData {
        shadow_clip_pct: (luma[0] as f32 / total as f32) * 100.0,
        highlight_clip_pct: (luma[255] as f32 / total as f32) * 100.0,
        r,
        g,
        b,
        luma,
        total_pixels: total,
        compute_ms: started.elapsed().as_secs_f64() * 1000.0,
        backend: "cpu-fallback".to_string(),
    }
}

#[inline]
fn srgb_to_linear_ch(s: f32) -> f32 {
    let c = s.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb_ch(v: f32) -> f32 {
    let c = v.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn contrast_pivot_ch(v: f32, k: f32) -> f32 {
    if v <= 1e-6 {
        0.0
    } else {
        0.18 * (v / 0.18).powf(k)
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn apply_develop_linear_pixel(col_in: [f32; 3], u: f32, v: f32, dev: &DevelopParams) -> [f32; 3] {
    let exp_mult = 2.0f32.powf(dev.exposure);
    let mut r = col_in[0].max(0.0) * exp_mult * (1.0 + dev.temperature * 0.14 + dev.tint * 0.04);
    let mut g = col_in[1].max(0.0) * exp_mult * (1.0 - dev.tint * 0.10);
    let mut b = col_in[2].max(0.0) * exp_mult * (1.0 - dev.temperature * 0.14 + dev.tint * 0.04);
    r = r.max(0.0);
    g = g.max(0.0);
    b = b.max(0.0);

    let luma_lin = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let luma_p = linear_to_srgb_ch(luma_lin);
    let sh_w = (1.0 - luma_p).clamp(0.0, 1.0).powi(2);
    let hi_w = luma_p.clamp(0.0, 1.0).powi(2);
    let tone_mult = 2.0f32.powf(dev.shadows * 1.15 * sh_w + dev.highlights * 0.95 * hi_w);
    r *= tone_mult;
    g *= tone_mult;
    b *= tone_mult;

    if dev.contrast.abs() > 0.0005 {
        let contrast_k = (1.0 + dev.contrast * 0.85).max(0.05);
        r = contrast_pivot_ch(r, contrast_k);
        g = contrast_pivot_ch(g, contrast_k);
        b = contrast_pivot_ch(b, contrast_k);
    }

    let l2 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let max_ch = r.max(g.max(b));
    let min_ch = r.min(g.min(b));
    let cur_sat = ((max_ch - min_ch) / max_ch.max(0.001)).clamp(0.0, 1.0);
    let sat_k = (1.0 + dev.saturation + dev.vibrance * (1.0 - cur_sat)).max(0.0);
    r = l2 + (r - l2) * sat_k;
    g = l2 + (g - l2) * sat_k;
    b = l2 + (b - l2) * sat_k;

    if dev.vignette > 0.001 {
        let d = ((u - 0.5).hypot(v - 0.5)) * std::f32::consts::SQRT_2;
        let vig = 1.0 - dev.vignette * smoothstep(0.45, 1.05, d);
        r *= vig;
        g *= vig;
        b *= vig;
    }

    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
}

/// Rayon-parallel Linear-Light CPU fallback for Develop (100% parity with `aero_viewport.wgsl`
/// and `develop_and_matte.wgsl` so Save/Copy/Live Histogram NEVER silently drop edits!).
pub fn apply_develop_cpu(
    rgba: &[u8],
    width: u32,
    height: u32,
    dev: &DevelopParams,
) -> Vec<u8> {
    use rayon::prelude::*;

    let w = width as usize;
    let h = height as usize;
    let total = w.saturating_mul(h).saturating_mul(4);
    if total == 0 || rgba.len() < total {
        return rgba.to_vec();
    }

    let mut out = vec![0u8; total];
    let inv_w = 1.0 / (w as f32);
    let inv_h = 1.0 / (h as f32);

    out.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let src_row = &rgba[y * w * 4..(y + 1) * w * 4];
            let v = (y as f32 + 0.5) * inv_h;
            for x in 0..w {
                let d = x * 4;
                let u = (x as f32 + 0.5) * inv_w;
                let lin = [
                    srgb_to_linear_ch(src_row[d] as f32 / 255.0),
                    srgb_to_linear_ch(src_row[d + 1] as f32 / 255.0),
                    srgb_to_linear_ch(src_row[d + 2] as f32 / 255.0),
                ];
                let out_lin = apply_develop_linear_pixel(lin, u, v, dev);
                dst_row[d] = (linear_to_srgb_ch(out_lin[0]) * 255.0).round() as u8;
                dst_row[d + 1] = (linear_to_srgb_ch(out_lin[1]) * 255.0).round() as u8;
                dst_row[d + 2] = (linear_to_srgb_ch(out_lin[2]) * 255.0).round() as u8;
                dst_row[d + 3] = src_row[d + 3];
            }
        });
    out
}

/// CPU fallback for AI alpha matte composition when GPU is absent (supports Transparent, Solid,
/// Studio Gradient, AND Background-aware Portrait Bokeh Blur + Edge Feather + Decontamination).
pub fn composite_matte_cpu(
    rgba: &[u8],
    alpha_mask: &[u8],
    width: u32,
    height: u32,
    opts: &MatteCompositeOptions,
) -> Vec<u8> {
    use rayon::prelude::*;

    let w = width as usize;
    let h = height as usize;
    let total = w.saturating_mul(h).saturating_mul(4);
    if total == 0 || rgba.len() < total {
        return rgba.to_vec();
    }

    let fetch_mask = |ix: isize, iy: isize| -> f32 {
        let x = ix.clamp(0, (w as isize) - 1) as usize;
        let y = iy.clamp(0, (h as isize) - 1) as usize;
        alpha_mask.get(y * w + x).copied().unwrap_or(255) as f32 / 255.0
    };
    let fetch_lin = |ix: isize, iy: isize| -> [f32; 3] {
        let x = ix.clamp(0, (w as isize) - 1) as usize;
        let y = iy.clamp(0, (h as isize) - 1) as usize;
        let d = (y * w + x) * 4;
        [
            srgb_to_linear_ch(rgba[d] as f32 / 255.0),
            srgb_to_linear_ch(rgba[d + 1] as f32 / 255.0),
            srgb_to_linear_ch(rgba[d + 2] as f32 / 255.0),
        ]
    };

    let bg_a_lin = [
        srgb_to_linear_ch(opts.backdrop_a[0]),
        srgb_to_linear_ch(opts.backdrop_a[1]),
        srgb_to_linear_ch(opts.backdrop_a[2]),
    ];

    let mut out = vec![0u8; total];
    out.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let iy = y as isize;
            for x in 0..w {
                let ix = x as isize;
                let d = x * 4;
                let mut a = fetch_mask(ix, iy);
                if opts.edge_feather > 0.01 {
                    let avg = (fetch_mask(ix - 1, iy - 1)
                        + fetch_mask(ix, iy - 1)
                        + fetch_mask(ix + 1, iy - 1)
                        + fetch_mask(ix - 1, iy)
                        + a * 2.0
                        + fetch_mask(ix + 1, iy)
                        + fetch_mask(ix - 1, iy + 1)
                        + fetch_mask(ix, iy + 1)
                        + fetch_mask(ix + 1, iy + 1))
                        * 0.1;
                    a = a + (avg - a) * opts.edge_feather.clamp(0.0, 1.0);
                }
                a = ((a + opts.edge_shift - 0.5)
                    * (1.0 + (1.0 - opts.edge_feather) * 0.35)
                    + 0.5)
                    .clamp(0.0, 1.0);

                let mut fg = fetch_lin(ix, iy);
                if opts.decontaminate > 0.01 && a > 0.02 && a < 0.96 {
                    let mut acc = [0.0f32; 3];
                    let mut wsum = 0.0f32;
                    for dy in -2..=2 {
                        for dx in -2..=2 {
                            let na = fetch_mask(ix + dx, iy + dy);
                            if na > 0.88 {
                                let nc = fetch_lin(ix + dx, iy + dy);
                                acc[0] += nc[0] * na;
                                acc[1] += nc[1] * na;
                                acc[2] += nc[2] * na;
                                wsum += na;
                            }
                        }
                    }
                    if wsum > 0.01 {
                        let k = opts.decontaminate * (1.0 - a);
                        for c in 0..3 {
                            fg[c] = fg[c] * (1.0 - k) + (acc[c] / wsum) * k;
                        }
                    }
                }

                let (out_lin, out_a) = match opts.backdrop_mode {
                    0 => (fg, a),
                    1 => (
                        [
                            bg_a_lin[0] * (1.0 - a) + fg[0] * a,
                            bg_a_lin[1] * (1.0 - a) + fg[1] * a,
                            bg_a_lin[2] * (1.0 - a) + fg[2] * a,
                        ],
                        1.0,
                    ),
                    2 => {
                        let t = ((x as f32 / w.max(1) as f32) * 0.45
                            + (y as f32 / h.max(1) as f32) * 0.55)
                            .clamp(0.0, 1.0);
                        let bg = [
                            srgb_to_linear_ch(
                                opts.backdrop_a[0] * (1.0 - t) + opts.backdrop_b[0] * t,
                            ),
                            srgb_to_linear_ch(
                                opts.backdrop_a[1] * (1.0 - t) + opts.backdrop_b[1] * t,
                            ),
                            srgb_to_linear_ch(
                                opts.backdrop_a[2] * (1.0 - t) + opts.backdrop_b[2] * t,
                            ),
                        ];
                        (
                            [
                                bg[0] * (1.0 - a) + fg[0] * a,
                                bg[1] * (1.0 - a) + fg[1] * a,
                                bg[2] * (1.0 - a) + fg[2] * a,
                            ],
                            1.0,
                        )
                    }
                    _ => {
                        let radius = opts.bokeh_radius.clamp(2.0, 24.0);
                        let mut acc = [0.0f32; 3];
                        let mut wsum = 0.0f32;
                        let golden_angle = 2.399_963_1_f32;
                        for i in 0..16 {
                            let fi = i as f32;
                            let r = ((fi + 0.5) / 16.0).sqrt() * radius;
                            let ang = fi * golden_angle;
                            let sx = ix + (ang.cos() * r).round() as isize;
                            let sy = iy + (ang.sin() * r).round() as isize;
                            let sm = fetch_mask(sx, sy);
                            let bg_w = 1.0 - 0.96 * smoothstep(0.35, 0.85, sm);
                            let wt = bg_w * (-(fi / 16.0) * 0.65).exp();
                            let sc = fetch_lin(sx, sy);
                            acc[0] += sc[0] * wt;
                            acc[1] += sc[1] * wt;
                            acc[2] += sc[2] * wt;
                            wsum += wt;
                        }
                        let inv = 1.0 / wsum.max(0.001);
                        let bg = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
                        (
                            [
                                bg[0] * (1.0 - a) + fg[0] * a,
                                bg[1] * (1.0 - a) + fg[1] * a,
                                bg[2] * (1.0 - a) + fg[2] * a,
                            ],
                            1.0,
                        )
                    }
                };

                dst_row[d] = (linear_to_srgb_ch(out_lin[0]) * 255.0).round() as u8;
                dst_row[d + 1] = (linear_to_srgb_ch(out_lin[1]) * 255.0).round() as u8;
                dst_row[d + 2] = (linear_to_srgb_ch(out_lin[2]) * 255.0).round() as u8;
                dst_row[d + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        });
    out
}

pub fn demosaic_raw_with_fallback(
    gpu: Option<&GpuEngine>,
    bayer: &RawBayerData,
    exposure_ev: f32,
) -> (Vec<u8>, &'static str) {
    if let Some(engine) = gpu {
        if let Ok(rgba) = engine.demosaic_raw(bayer, exposure_ev) {
            return (rgba, "wgpu-dx12-malvar5x5");
        }
    }
    (cpu_demosaic_bayer(bayer, exposure_ev), "rawler-cpu-demosaic")
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn storage_ro_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn storage_rw_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn create_init_buffer(
    device: &wgpu::Device,
    label: &str,
    data: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let aligned_len = data.len().max(4).div_ceil(4) * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: aligned_len as u64,
        usage,
        mapped_at_creation: true,
    });
    {
        let mut view = buffer.slice(..).get_mapped_range_mut();
        view[..data.len()].copy_from_slice(data);
    }
    buffer.unmap();
    buffer
}

fn map_read_buffer(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Result<Vec<u8>, String> {
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|_| "GPU readback channel closed".to_string())?
        .map_err(|e| format!("GPU buffer map failed: {e}"))?;

    let data = slice.get_mapped_range().to_vec();
    buffer.unmap();
    Ok(data)
}

/// Applies non-destructive fine horizon straighten (`-45°..=+45°`) and normalized crop rectangle
/// in parallel using bilinear filtering, matching `aero_viewport.wgsl` pixel coordinates 1:1.
pub fn apply_crop_straighten_cpu(
    rgba: &[u8],
    width: u32,
    height: u32,
    params: &CropStraightenParams,
) -> (u32, u32, Vec<u8>) {
    use rayon::prelude::*;

    if width == 0 || height == 0 || params.is_identity() {
        return (width, height, rgba.to_vec());
    }

    let p = params.sanitized();
    let (out_w, out_h) = p.output_dimensions(width, height);
    let sw = width as usize;
    let sh = height as usize;
    if rgba.len() < sw.saturating_mul(sh).saturating_mul(4) {
        return (width, height, rgba.to_vec());
    }

    let rad = (-p.straighten_deg).to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    let has_rot = p.straighten_deg.abs() > 0.01;

    let origin_x = p.left * width as f32;
    let origin_y = p.top * height as f32;
    let half_w = width as f32 * 0.5;
    let half_h = height as f32 * 0.5;
    let ow_usize = out_w as usize;

    let mut out = vec![0u8; ow_usize.saturating_mul(out_h as usize).saturating_mul(4)];
    out.par_chunks_exact_mut(ow_usize * 4)
        .enumerate()
        .for_each(|(oy, row)| {
            let py = origin_y + oy as f32 + 0.5;
            for ox in 0..ow_usize {
                let px = origin_x + ox as f32 + 0.5;
                let (sx_f, sy_f) = if has_rot {
                    let rx = px - half_w;
                    let ry = py - half_h;
                    (
                        rx * cs - ry * sn + half_w - 0.5,
                        rx * sn + ry * cs + half_h - 0.5,
                    )
                } else {
                    (px - 0.5, py - 0.5)
                };

                let dst = ox * 4;
                if sx_f < -0.5
                    || sy_f < -0.5
                    || sx_f > (width as f32 - 0.5)
                    || sy_f > (height as f32 - 0.5)
                {
                    row[dst..dst + 4].copy_from_slice(&[0, 0, 0, 0]);
                    continue;
                }

                let x0 = sx_f.floor().clamp(0.0, (sw - 1) as f32) as usize;
                let y0 = sy_f.floor().clamp(0.0, (sh - 1) as f32) as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let y1 = (y0 + 1).min(sh - 1);
                let fx = (sx_f - x0 as f32).clamp(0.0, 1.0);
                let fy = (sy_f - y0 as f32).clamp(0.0, 1.0);

                let i00 = (y0 * sw + x0) * 4;
                let i10 = (y0 * sw + x1) * 4;
                let i01 = (y1 * sw + x0) * 4;
                let i11 = (y1 * sw + x1) * 4;

                let w00 = (1.0 - fx) * (1.0 - fy);
                let w10 = fx * (1.0 - fy);
                let w01 = (1.0 - fx) * fy;
                let w11 = fx * fy;

                for c in 0..4 {
                    let v = rgba[i00 + c] as f32 * w00
                        + rgba[i10 + c] as f32 * w10
                        + rgba[i01 + c] as f32 * w01
                        + rgba[i11 + c] as f32 * w11;
                    row[dst + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        });

    (out_w, out_h, out)
}
