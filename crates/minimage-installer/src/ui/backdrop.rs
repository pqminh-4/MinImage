use iced::gradient::Linear;
use iced::widget::container;
use iced::{Background, Color, Degrees, Gradient, Shadow, Theme};

/// Renders MinImage's calm 2-tone diagonal Plum Slate + Warm Silver backdrop
/// as a single smooth `tiny-skia` linear gradient container (zero 24x20 banding,
/// zero uncached per-frame canvas damage).
pub fn backdrop_container(uninstall_tint: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let is_light = matches!(theme, Theme::Light);

        let (c_tl, c_mid, c_br) = if is_light {
            if uninstall_tint {
                (
                    Color::from_rgb(0.955, 0.895, 0.905),
                    Color::from_rgb(0.960, 0.953, 0.942),
                    Color::from_rgb(0.945, 0.915, 0.895),
                )
            } else {
                (
                    Color::from_rgb(0.912, 0.888, 0.948), // Soft Plum Mist
                    Color::from_rgb(0.964, 0.960, 0.952), // Warm Gallery Porcelain (#F6F5F3)
                    Color::from_rgb(0.942, 0.916, 0.885), // Warm Silver-Sand
                )
            }
        } else if uninstall_tint {
            (
                Color::from_rgb(0.145, 0.088, 0.112),
                Color::from_rgb(0.075, 0.074, 0.086),
                Color::from_rgb(0.112, 0.095, 0.096),
            )
        } else {
            (
                Color::from_rgb(0.125, 0.096, 0.168), // Deep Plum Slate
                Color::from_rgb(0.072, 0.072, 0.086), // Darkroom Graphite
                Color::from_rgb(0.128, 0.112, 0.104), // Warm Silver-Taupe
            )
        };

        // 125 deg maps top-left (Plum Slate) -> center (Graphite/Porcelain) -> bottom-right (Warm Silver)
        let grad = Linear::new(Degrees(125.0))
            .add_stop(0.0, c_tl)
            .add_stop(0.5, c_mid)
            .add_stop(1.0, c_br);

        container::Style {
            background: Some(Background::Gradient(Gradient::Linear(grad))),
            shadow: Shadow::default(),
            ..Default::default()
        }
    }
}
