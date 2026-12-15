use iced::mouse;
use iced::widget::canvas::{self, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use minimage_core::gpu::engine::HistogramData;

/// Smooth 4-channel vector RGB + Luminance histogram cached via `canvas::Cache`
/// so 120–240 FPS camera/hover redraws cost zero CPU tessellation!
pub struct HistogramCanvas<'a> {
    pub data: &'a HistogramData,
    pub cache: &'a canvas::Cache,
}

impl<'a, Message> canvas::Program<Message> for HistogramCanvas<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let geom = self.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width.max(1.0);
            let h = bounds.height.max(1.0);

            // Subtle optical background grid (25% / 50% / 75% tonal stops)
            frame.fill_rectangle(
                Point::ORIGIN,
                Size::new(w, h),
                Color::from_rgba(0.02, 0.04, 0.07, 0.32),
            );
            let grid_stroke = Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.09))
                .with_width(1.0);
            for frac in [0.25f32, 0.5, 0.75] {
                let x = w * frac;
                frame.stroke(
                    &Path::line(Point::new(x, 0.0), Point::new(x, h)),
                    grid_stroke,
                );
            }

            // Robust peak normalization (ignore extreme single-bin 0/255 clipping spikes)
            let mut max_val = 1u32;
            for i in 2..254 {
                max_val = max_val
                    .max(self.data.r.get(i).copied().unwrap_or(0))
                    .max(self.data.g.get(i).copied().unwrap_or(0))
                    .max(self.data.b.get(i).copied().unwrap_or(0))
                    .max(self.data.luma.get(i).copied().unwrap_or(0));
            }
            let norm = (max_val as f32).max(1.0);

            let draw_channel =
                |frame: &mut canvas::Frame, bins: &[u32], fill_c: Color, stroke_c: Color| {
                    if bins.len() < 256 {
                        return;
                    }
                    let step = w / 255.0;
                    let fill_path = Path::new(|b| {
                        b.move_to(Point::new(0.0, h));
                        for (i, &val) in bins.iter().take(256).enumerate() {
                            let v = ((val as f32 / norm).sqrt()).min(1.0);
                            let y = h - v * (h - 6.0);
                            b.line_to(Point::new(i as f32 * step, y));
                        }
                        b.line_to(Point::new(w, h));
                        b.close();
                    });
                    frame.fill(&fill_path, fill_c);

                    let line_path = Path::new(|b| {
                        for (i, &val) in bins.iter().take(256).enumerate() {
                            let v = ((val as f32 / norm).sqrt()).min(1.0);
                            let y = h - v * (h - 6.0);
                            let pt = Point::new(i as f32 * step, y);
                            if i == 0 {
                                b.move_to(pt);
                            } else {
                                b.line_to(pt);
                            }
                        }
                    });
                    frame.stroke(
                        &line_path,
                        Stroke::default().with_color(stroke_c).with_width(1.1),
                    );
                };

            draw_channel(
                frame,
                &self.data.r,
                Color::from_rgba(0.98, 0.36, 0.40, 0.24),
                Color::from_rgba(1.0, 0.46, 0.50, 0.70),
            );
            draw_channel(
                frame,
                &self.data.g,
                Color::from_rgba(0.32, 0.90, 0.60, 0.24),
                Color::from_rgba(0.42, 0.96, 0.68, 0.70),
            );
            draw_channel(
                frame,
                &self.data.b,
                Color::from_rgba(0.38, 0.66, 1.0, 0.26),
                Color::from_rgba(0.50, 0.78, 1.0, 0.74),
            );
            draw_channel(
                frame,
                &self.data.luma,
                Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                Color::from_rgba(1.0, 1.0, 1.0, 0.85),
            );
        });

        vec![geom]
    }
}
