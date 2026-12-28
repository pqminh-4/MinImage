use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

/// Renders MinImage's calm 2-tone diagonal Plum Slate + Warm Silver backdrop
/// in pure tiny-skia for both Photographic Darkroom (`#121215`) and Warm Gallery Light (`#F6F5F3`).
pub struct AeroBackdropCanvas {
    pub uninstall_tint: bool,
    pub is_light: bool,
}

impl<Message> canvas::Program<Message> for AeroBackdropCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        let cols = 24usize;
        let rows = 20usize;
        let cw = w / cols as f32 + 1.0;
        let ch = h / rows as f32 + 1.0;

        let (c_tl, c_mid, c_br) = if self.is_light {
            if self.uninstall_tint {
                (
                    (0.955_f32, 0.895_f32, 0.905_f32),
                    (0.960_f32, 0.953_f32, 0.942_f32),
                    (0.945_f32, 0.915_f32, 0.895_f32),
                )
            } else {
                (
                    (0.912_f32, 0.888_f32, 0.948_f32), // Soft Plum Mist
                    (0.964_f32, 0.960_f32, 0.952_f32), // Warm Gallery Porcelain (#F6F5F3)
                    (0.942_f32, 0.916_f32, 0.885_f32), // Warm Silver-Sand
                )
            }
        } else if self.uninstall_tint {
            (
                (0.145_f32, 0.088_f32, 0.112_f32),
                (0.075_f32, 0.074_f32, 0.086_f32),
                (0.112_f32, 0.095_f32, 0.096_f32),
            )
        } else {
            (
                (0.125_f32, 0.096_f32, 0.168_f32), // Deep Plum Slate
                (0.072_f32, 0.072_f32, 0.086_f32), // Darkroom Graphite
                (0.128_f32, 0.112_f32, 0.104_f32), // Warm Silver-Taupe
            )
        };

        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for ry in 0..rows {
            let v = (ry as f32 + 0.5) / rows as f32;
            for cx in 0..cols {
                let u = (cx as f32 + 0.5) / cols as f32;
                let diag = (u * 0.62 + v * 0.38).clamp(0.0, 1.0);
                let (r, g, b) = if diag < 0.5 {
                    let t = diag * 2.0;
                    (
                        lerp(c_tl.0, c_mid.0, t),
                        lerp(c_tl.1, c_mid.1, t),
                        lerp(c_tl.2, c_mid.2, t),
                    )
                } else {
                    let t = (diag - 0.5) * 2.0;
                    (
                        lerp(c_mid.0, c_br.0, t),
                        lerp(c_mid.1, c_br.1, t),
                        lerp(c_mid.2, c_br.2, t),
                    )
                };
                frame.fill_rectangle(
                    Point::new(cx as f32 * (w / cols as f32), ry as f32 * (h / rows as f32)),
                    Size::new(cw, ch),
                    Color::from_rgb(r, g, b),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}
