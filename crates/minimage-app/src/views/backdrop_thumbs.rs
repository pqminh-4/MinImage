use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Geometry, Path};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropVisual {
    Transparent,
    Solid,
    Studio,
    AiBokeh,
}

/// Custom-painted rounded miniature visual chips cached via `canvas::Cache` (zero per-frame tessellation).
pub struct BackdropThumbCanvas {
    pub kind: BackdropVisual,
}

impl<Message> canvas::Program<Message> for BackdropThumbCanvas {
    type State = canvas::Cache;

    fn draw(
        &self,
        cache: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let geom = cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width.max(1.0);
            let h = bounds.height.max(1.0);
            let r = 9.0f32;
            let round_base = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), r.into());

            match self.kind {
                BackdropVisual::Transparent => {
                    frame.fill(&round_base, Color::from_rgba(0.42, 0.48, 0.55, 0.55));
                    let cell = 7.0f32;
                    let cols = (w / cell).ceil() as usize;
                    let rows = (h / cell).ceil() as usize;
                    for row_i in 0..rows {
                        for col_i in 0..cols {
                            if (row_i + col_i) % 2 == 0 {
                                let x = col_i as f32 * cell;
                                let y = row_i as f32 * cell;
                                let cx = x + cell * 0.5;
                                let cy = y + cell * 0.5;
                                if inside_rounded_rect(cx, cy, w, h, r) {
                                    frame.fill_rectangle(
                                        Point::new(x, y),
                                        Size::new(cell.min(w - x), cell.min(h - y)),
                                        Color::from_rgba(0.86, 0.90, 0.94, 0.54),
                                    );
                                }
                            }
                        }
                    }
                }
                BackdropVisual::Solid => {
                    frame.fill(&round_base, Color::from_rgb(0.95, 0.96, 0.98));
                    let inner = Path::rounded_rectangle(
                        Point::new(w * 0.14, h * 0.22),
                        Size::new(w * 0.72, h * 0.56),
                        Radius::from(6.0),
                    );
                    frame.fill(&inner, Color::from_rgba(0.20, 0.28, 0.42, 0.14));
                }
                BackdropVisual::Studio => {
                    frame.fill(&round_base, Color::from_rgb(0.86, 0.88, 0.91));
                    let inner_floor = Path::rounded_rectangle(
                        Point::new(0.0, h * 0.66),
                        Size::new(w, h * 0.34),
                        Radius {
                            top_left: 0.0,
                            top_right: 0.0,
                            bottom_right: r,
                            bottom_left: r,
                        },
                    );
                    frame.fill(&inner_floor, Color::from_rgb(0.68, 0.72, 0.78));

                    for &(rad, alpha) in &[
                        (w * 0.34, 0.18f32),
                        (w * 0.24, 0.24),
                        (w * 0.15, 0.30),
                    ] {
                        frame.fill(
                            &Path::circle(Point::new(w * 0.5, h * 0.38), rad),
                            Color::from_rgba(1.0, 0.99, 0.96, alpha),
                        );
                    }
                }
                BackdropVisual::AiBokeh => {
                    frame.fill(&round_base, Color::from_rgb(0.16, 0.24, 0.36));
                    let lower_glow = Path::rounded_rectangle(
                        Point::new(0.0, h * 0.42),
                        Size::new(w, h * 0.58),
                        Radius {
                            top_left: 0.0,
                            top_right: 0.0,
                            bottom_right: r,
                            bottom_left: r,
                        },
                    );
                    frame.fill(&lower_glow, Color::from_rgba(0.28, 0.22, 0.18, 0.55));

                    type BokehOrb = (f32, f32, f32, (f32, f32, f32));
                    let orbs: &[BokehOrb] = &[
                        (0.22, 0.34, 11.5, (0.56, 0.80, 1.0)),
                        (0.46, 0.28, 13.0, (1.0, 0.86, 0.64)),
                        (0.76, 0.36, 12.5, (1.0, 0.72, 0.42)),
                        (0.32, 0.68, 12.0, (0.98, 0.78, 0.54)),
                        (0.64, 0.66, 10.5, (0.64, 0.86, 1.0)),
                        (0.84, 0.72, 9.5, (1.0, 0.86, 0.66)),
                    ];
                    for &(fx, fy, rad, (cr, cg, cb)) in orbs {
                        let c = Point::new(w * fx, h * fy);
                        frame.fill(&Path::circle(c, rad), Color::from_rgba(cr, cg, cb, 0.22));
                        frame.fill(
                            &Path::circle(c, rad * 0.74),
                            Color::from_rgba(cr, cg, cb, 0.34),
                        );
                        frame.fill(
                            &Path::circle(c, rad * 0.44),
                            Color::from_rgba(1.0, 0.98, 0.92, 0.30),
                        );
                    }
                }
            }
        });

        vec![geom]
    }
}

fn inside_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    let cx = (x - w * 0.5).abs() - (w * 0.5 - r);
    let cy = (y - h * 0.5).abs() - (h * 0.5 - r);
    cx.max(0.0).hypot(cy.max(0.0)) <= r
}
