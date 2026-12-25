use iced::gradient::Linear;
use iced::widget::{button, checkbox, container};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme, Vector};

pub const TEXT_PRIMARY: Color = Color::from_rgb8(0xF3, 0xF2, 0xF5);
pub const TEXT_SECONDARY: Color = Color::from_rgb8(0xAC, 0xA9, 0xB5);
pub const TEXT_MUTED: Color = Color::from_rgb8(0x7B, 0x78, 0x85);
pub const TEXT_DARK: Color = Color::from_rgb8(0x14, 0x13, 0x17);

pub const EMERALD_BRIGHT: Color = Color::from_rgb8(0x4A, 0xD1, 0x95);
pub const SKY_ACCENT: Color = Color::from_rgb8(0xB6, 0x9C, 0xF8);
pub const ROSE_DANGER: Color = Color::from_rgb8(0xF0, 0x6A, 0x7B);

pub const FONT_UI: Font = Font::with_name("Inter");
pub const FONT_MONO: Font = Font::with_name("JetBrains Mono");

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

fn satin_vertical(top: Color, bottom: Color) -> Background {
    Background::Gradient(iced::Gradient::Linear(
        Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom),
    ))
}

/// Primary frosted studio card over the Plum Slate + Warm Silver backdrop.
pub fn vision_card(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(0.11, 0.11, 0.135, 0.88))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.13),
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 28.0,
        },
        snap: false,
    }
}

/// Inner subtle frosted card for Customize options, paths, and status summaries.
pub fn inner_glass_card(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.045))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.095),
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn card_hairline(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.095))),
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
            width: 1.4,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Tactile macOS Sequoia Warm-Silver Satin CTA (zero neon bloom).
pub fn luminous_white_cta(_theme: &Theme, status: button::Status) -> button::Style {
    let (top, bottom, border_c) = match status {
        button::Status::Hovered => (
            Color::from_rgb8(0xFA, 0xF7, 0xF2),
            Color::from_rgb8(0xEB, 0xE5, 0xDC),
            Color::from_rgba(1.0, 1.0, 1.0, 0.72),
        ),
        button::Status::Pressed => (
            Color::from_rgb8(0xE2, 0xDC, 0xD2),
            Color::from_rgb8(0xD6, 0xCF, 0xC4),
            Color::from_rgba(1.0, 1.0, 1.0, 0.48),
        ),
        button::Status::Disabled => (
            Color::from_rgba(0.92, 0.90, 0.87, 0.36),
            Color::from_rgba(0.92, 0.90, 0.87, 0.36),
            Color::TRANSPARENT,
        ),
        button::Status::Active => (
            Color::from_rgb8(0xF3, 0xEF, 0xE8),
            Color::from_rgb8(0xE3, 0xDD, 0xD3),
            Color::from_rgba(1.0, 1.0, 1.0, 0.56),
        ),
    };
    button::Style {
        background: Some(satin_vertical(top, bottom)),
        text_color: TEXT_DARK,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn emerald_glass_pill(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_c) = match status {
        button::Status::Hovered => (
            Color::from_rgba(0.18, 0.62, 0.44, 0.44),
            Color::from_rgba(0.38, 0.86, 0.64, 0.58),
        ),
        button::Status::Pressed => (
            Color::from_rgba(0.14, 0.52, 0.36, 0.52),
            Color::from_rgba(0.38, 0.86, 0.64, 0.48),
        ),
        _ => (
            Color::from_rgba(0.16, 0.56, 0.40, 0.30),
            Color::from_rgba(0.36, 0.84, 0.62, 0.42),
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb8(0xE6, 0xFB, 0xF1),
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn glass_chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            SKY_ACCENT.scale_alpha(0.20)
        } else {
            match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.11),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: if active {
                    SKY_ACCENT.scale_alpha(0.48)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                },
                width: 1.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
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
        button::Status::Hovered => Color::from_rgb8(0xDC, 0x26, 0x26),
        button::Status::Pressed => Color::from_rgb8(0xB9, 0x1C, 0x1C),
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
        button::Status::Hovered => Color::from_rgb8(0xDC, 0x26, 0x26),
        button::Status::Pressed => Color::from_rgb8(0xB9, 0x1C, 0x1C),
        _ => Color::from_rgba(0.84, 0.24, 0.30, 0.72),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: Color::from_rgba(1.0, 0.56, 0.62, 0.45),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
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
            Color::from_rgb8(0x7C, 0x3A, 0xED)
        } else if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.12)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.06)
        }),
        icon_color: Color::WHITE,
        border: Border {
            color: if checked {
                SKY_ACCENT
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.26)
            },
            width: 1.0,
            radius: 5.0.into(),
        },
        text_color: Some(TEXT_PRIMARY),
    }
}
