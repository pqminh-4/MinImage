use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

/// Renders MinImage's signature Aero Prism Alpine Blue-Hour Twilight landscape
/// cleanly in pure software tiny-skia (100% crash-proof on any Windows PC without GPU drivers).
pub struct AeroBackdropCanvas {
    pub uninstall_tint: bool,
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
        let horizon_y = h * 0.60;

        // 1. Deep blue-hour twilight sky gradient (80 smooth bands -> zero banding)
        let bands = 80usize;
        for i in 0..bands {
            let t = i as f32 / (bands - 1) as f32;
            let y0 = t * h;
            let bh = h / bands as f32 + 1.2;
            let c = if y0 < horizon_y {
                let st = (y0 / horizon_y).clamp(0.0, 1.0);
                if self.uninstall_tint {
                    Color::from_rgb(
                        0.06 + st * 0.11,
                        0.07 + st * 0.07,
                        0.12 + st * 0.10,
                    )
                } else {
                    Color::from_rgb(
                        0.045 + st * 0.105,
                        0.075 + st * 0.145,
                        0.145 + st * 0.205,
                    )
                }
            } else {
                let wt = ((y0 - horizon_y) / (h - horizon_y).max(1.0)).clamp(0.0, 1.0);
                if self.uninstall_tint {
                    Color::from_rgb(
                        0.09 * (1.0 - wt * 0.55),
                        0.065 * (1.0 - wt * 0.55),
                        0.105 * (1.0 - wt * 0.50),
                    )
                } else {
                    Color::from_rgb(
                        0.07 * (1.0 - wt * 0.62),
                        0.11 * (1.0 - wt * 0.62),
                        0.17 * (1.0 - wt * 0.58),
                    )
                }
            };
            frame.fill_rectangle(Point::new(0.0, y0), Size::new(w, bh), c);
        }

        // 2. Silky smooth Gaussian atmospheric halo behind center VisionOS card
        let halo_col = if self.uninstall_tint {
            (0.94, 0.36, 0.48)
        } else {
            (0.32, 0.60, 1.0)
        };
        let halo_steps = 28usize;
        let max_rad = w * 0.50;
        let min_rad = w * 0.06;
        for i in 0..halo_steps {
            let t = i as f32 / (halo_steps - 1) as f32; // 0 = outer, 1 = inner
            let rad = max_rad * (1.0 - t) + min_rad * t;
            // Gentle bell-shaped per-layer alpha so overlapping disks integrate into a seamless glow
            let alpha = 0.0045 + 0.0085 * (t * t);
            frame.fill(
                &Path::circle(Point::new(w * 0.50, h * 0.40), rad),
                Color::from_rgba(halo_col.0, halo_col.1, halo_col.2, alpha),
            );
        }

        // 3. Distant atmospheric mountain silhouette
        let far_ridge = Path::new(|b| {
            b.move_to(Point::new(0.0, horizon_y));
            let steps = 48usize;
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                let peak = 0.055
                    + 0.085 * (u * 5.2 + 0.6).sin().abs()
                    + 0.048 * (u * 11.4 + 1.9).sin().abs()
                    + 0.032 * (-(u - 0.72).powi(2) * 18.0).exp();
                b.line_to(Point::new(u * w, horizon_y - peak * h));
            }
            b.line_to(Point::new(w, horizon_y));
            b.close();
        });
        frame.fill(
            &far_ridge,
            if self.uninstall_tint {
                Color::from_rgba(0.11, 0.09, 0.15, 0.75)
            } else {
                Color::from_rgba(0.085, 0.135, 0.225, 0.78)
            },
        );

        // 4. Foreground alpine ridge (matching MinImage Welcome shader composition)
        let near_ridge = Path::new(|b| {
            b.move_to(Point::new(0.0, horizon_y));
            let steps = 48usize;
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                let left_peak = 0.20 * (-(u - 0.13).powi(2) * 24.0).exp();
                let right_peak = 0.14 * (-(u - 0.88).powi(2) * 20.0).exp();
                let mid = 0.03 * (u * 7.8 + 0.3).sin().abs();
                b.line_to(Point::new(u * w, horizon_y - (left_peak + right_peak + mid) * h));
            }
            b.line_to(Point::new(w, horizon_y));
            b.close();
        });
        frame.fill(&near_ridge, Color::from_rgba(0.035, 0.055, 0.095, 0.90));

        // 5. Mirrored dark glass lake reflections below horizon
        let reflection = Path::new(|b| {
            b.move_to(Point::new(0.0, horizon_y));
            let steps = 48usize;
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                let left_peak = 0.18 * (-(u - 0.13).powi(2) * 24.0).exp();
                let right_peak = 0.12 * (-(u - 0.88).powi(2) * 20.0).exp();
                b.line_to(Point::new(u * w, horizon_y + (left_peak + right_peak + 0.015) * h));
            }
            b.line_to(Point::new(w, horizon_y));
            b.close();
        });
        frame.fill(&reflection, Color::from_rgba(0.025, 0.04, 0.075, 0.58));

        // 6. Subtle luminous horizon water shimmer line
        frame.fill_rectangle(
            Point::new(0.0, horizon_y - 0.5),
            Size::new(w, 1.0),
            Color::from_rgba(0.70, 0.86, 1.0, 0.09),
        );

        vec![frame.into_geometry()]
    }
}
