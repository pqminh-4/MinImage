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
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let is_light = matches!(theme, Theme::Light);
        let geom = self.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width.max(1.0);
            let h = bounds.height.max(1.0);

            // Subtle optical background grid (25% / 50% / 75% tonal stops) adapted to Darkroom & Warm Gallery Light
            let bg_color = if is_light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.065)
            } else {
                Color::from_rgba(0.04, 0.04, 0.055, 0.44)
            };
            frame.fill_rectangle(Point::ORIGIN, Size::new(w, h), bg_color);

            let grid_color = if is_light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.13)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.09)
            };
            let grid_stroke = Stroke::default().with_color(grid_color).with_width(1.0);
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
                        Stroke::default().with_color(stroke_c).with_width(1.15),
                    );
                };

            let (r_fill, r_stroke, g_fill, g_stroke, b_fill, b_stroke, l_fill, l_stroke) =
                if is_light {
                    (
                        Color::from_rgba(0.84, 0.18, 0.24, 0.20),
                        Color::from_rgba(0.76, 0.12, 0.18, 0.80),
                        Color::from_rgba(0.10, 0.60, 0.34, 0.20),
                        Color::from_rgba(0.08, 0.50, 0.26, 0.80),
                        Color::from_rgba(0.16, 0.40, 0.84, 0.20),
                        Color::from_rgba(0.12, 0.34, 0.78, 0.82),
                        Color::from_rgba(0.14, 0.13, 0.18, 0.14),
                        Color::from_rgba(0.14, 0.13, 0.18, 0.88),
                    )
                } else {
                    (
                        Color::from_rgba(0.98, 0.36, 0.40, 0.24),
                        Color::from_rgba(1.0, 0.46, 0.50, 0.70),
                        Color::from_rgba(0.32, 0.90, 0.60, 0.24),
                        Color::from_rgba(0.42, 0.96, 0.68, 0.70),
                        Color::from_rgba(0.38, 0.66, 1.0, 0.26),
                        Color::from_rgba(0.50, 0.78, 1.0, 0.74),
                        Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                        Color::from_rgba(1.0, 1.0, 1.0, 0.85),
                    )
                };

            draw_channel(frame, &self.data.r, r_fill, r_stroke);
            draw_channel(frame, &self.data.g, g_fill, g_stroke);
            draw_channel(frame, &self.data.b, b_fill, b_stroke);
            draw_channel(frame, &self.data.luma, l_fill, l_stroke);
        });

        vec![geom]
    }
}
