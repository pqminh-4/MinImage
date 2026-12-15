use iced::widget::{button, checkbox, container};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector};

pub const TEXT_PRIMARY: Color = Color::from_rgba(0.97, 0.985, 1.0, 0.96);
pub const TEXT_SECONDARY: Color = Color::from_rgba(0.84, 0.89, 0.95, 0.78);
pub const TEXT_MUTED: Color = Color::from_rgba(0.72, 0.79, 0.88, 0.56);
pub const TEXT_DARK: Color = Color::from_rgb(0.06, 0.08, 0.13);

pub const EMERALD_BRIGHT: Color = Color::from_rgb(0.42, 0.92, 0.72);
pub const SKY_ACCENT: Color = Color::from_rgb(0.48, 0.78, 1.0);
pub const ROSE_DANGER: Color = Color::from_rgb(0.98, 0.44, 0.52);

pub const FONT_UI: Font = Font::with_name("Segoe UI");
pub const FONT_MONO: Font = Font::with_name("Consolas");

pub fn ui_semibold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..FONT_UI
    }
}

pub fn mono_medium() -> Font {
    Font {
        weight: iced::font::Weight::Medium,
        ..FONT_MONO
    }
}

/// Primary VisionOS frosted crystal card floating over the alpine twilight canvas.
pub fn vision_card(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(0.095, 0.135, 0.205, 0.66))),
        border: Border {
            color: Color::from_rgba(0.84, 0.91, 1.0, 0.28),
            width: 1.15,
            radius: 24.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.02, 0.06, 0.52),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        snap: false,
    }
}

/// Inner subtle frosted card for Customize options, paths, and status summaries.
pub fn inner_glass_card(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.065))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn card_hairline(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
        ..Default::default()
    }
}

pub fn badge_pill(bg: Color, border_c: Color, text_c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(text_c),
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn check_halo_circle(bg: Color, border_c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_c,
            width: 1.5,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: border_c.scale_alpha(0.45),
            offset: Vector::ZERO,
            blur_radius: 18.0,
        },
        snap: false,
    }
}

/// Signature Aero Prism solid luminous white CTA pill.
pub fn luminous_white_cta(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, blur) = match status {
        button::Status::Hovered => (Color::WHITE, 22.0),
        button::Status::Pressed => (Color::from_rgba(0.90, 0.93, 0.97, 0.96), 10.0),
        button::Status::Disabled => (Color::from_rgba(1.0, 1.0, 1.0, 0.42), 0.0),
        button::Status::Active => (Color::from_rgba(0.98, 0.99, 1.0, 0.96), 16.0),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_DARK,
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.96),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.30),
            offset: Vector::new(0.0, 2.0),
            blur_radius: blur,
        },
        snap: false,
    }
}

pub fn emerald_glass_pill(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_c) = match status {
        button::Status::Hovered => (
            Color::from_rgba(0.20, 0.72, 0.52, 0.52),
            Color::from_rgba(0.54, 0.96, 0.78, 0.72),
        ),
        button::Status::Pressed => (
            Color::from_rgba(0.16, 0.60, 0.44, 0.60),
            Color::from_rgba(0.54, 0.96, 0.78, 0.55),
        ),
        _ => (
            Color::from_rgba(0.18, 0.66, 0.48, 0.36),
            Color::from_rgba(0.48, 0.94, 0.74, 0.52),
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb(0.92, 1.0, 0.96),
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn glass_chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            Color::from_rgba(1.0, 1.0, 1.0, 0.20)
        } else {
            match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.15),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, if active { 0.48 } else { 0.18 }),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.14),
        button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.22),
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn window_close_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(0.88, 0.22, 0.26, 0.88),
        button::Status::Pressed => Color::from_rgba(0.74, 0.16, 0.20, 0.94),
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn danger_glass_cta(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(0.92, 0.26, 0.34, 0.82),
        button::Status::Pressed => Color::from_rgba(0.80, 0.20, 0.28, 0.90),
        _ => Color::from_rgba(0.88, 0.24, 0.32, 0.62),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: Color::from_rgba(1.0, 0.56, 0.62, 0.65),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.92, 0.26, 0.34, 0.28),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 14.0,
        },
        snap: false,
    }
}

pub fn aero_checkbox(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let checked = matches!(
        status,
        checkbox::Status::Active { is_checked: true }
            | checkbox::Status::Hovered { is_checked: true }
            | checkbox::Status::Disabled { is_checked: true }
    );
    let hovered = matches!(status, checkbox::Status::Hovered { .. });
    checkbox::Style {
        background: Background::Color(if checked {
            Color::from_rgba(0.32, 0.66, 1.0, 0.85)
        } else if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.07)
        }),
        icon_color: Color::WHITE,
        border: Border {
            color: if checked {
                Color::from_rgba(0.70, 0.88, 1.0, 0.90)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.32)
            },
            width: 1.0,
            radius: 5.0.into(),
        },
        text_color: Some(TEXT_PRIMARY),
    }
}
