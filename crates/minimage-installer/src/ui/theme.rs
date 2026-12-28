use iced::gradient::Linear;
use iced::widget::{button, checkbox, container};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme};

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

#[derive(Debug, Clone, Copy)]
pub struct StudioPalette {
    pub is_light: bool,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_on_cta: Color,
    pub amber: Color,
    pub plum: Color,
    pub emerald: Color,
    pub rose: Color,
}

pub fn palette(is_light: bool) -> StudioPalette {
    if is_light {
        StudioPalette {
            is_light: true,
            text_primary: Color::from_rgb8(0x18, 0x17, 0x1C),
            text_secondary: Color::from_rgb8(0x52, 0x4F, 0x5A),
            text_muted: Color::from_rgb8(0x7C, 0x78, 0x86),
            text_on_cta: Color::from_rgb8(0xFA, 0xF9, 0xF6),
            amber: Color::from_rgb8(0xB4, 0x53, 0x09),
            plum: Color::from_rgb8(0x7C, 0x5C, 0xC4),
            emerald: Color::from_rgb8(0x15, 0x80, 0x3D),
            rose: Color::from_rgb8(0xBE, 0x12, 0x3C),
        }
    } else {
        StudioPalette {
            is_light: false,
            text_primary: Color::from_rgb8(0xF3, 0xF2, 0xF5),
            text_secondary: Color::from_rgb8(0xAC, 0xA9, 0xB5),
            text_muted: Color::from_rgb8(0x7B, 0x78, 0x85),
            text_on_cta: Color::from_rgb8(0x14, 0x13, 0x17),
            amber: Color::from_rgb8(0xE5, 0xA2, 0x45),
            plum: Color::from_rgb8(0x9A, 0x7B, 0xE0),
            emerald: Color::from_rgb8(0x4A, 0xD1, 0x95),
            rose: Color::from_rgb8(0xF0, 0x6A, 0x7B),
        }
    }
}

fn is_light_theme(theme: &Theme) -> bool {
    matches!(theme, Theme::Light)
}

fn satin_vertical(top: Color, bottom: Color) -> Background {
    Background::Gradient(iced::Gradient::Linear(
        Linear::new(Radians(std::f32::consts::PI))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom),
    ))
}

/// Subtle outer rim giving tactile separation around `vision_card` without using
/// `Quad.shadow` (which `iced_tiny_skia 0.14.1` draws unclipped during partial damage).
pub fn vision_card_rim(theme: &Theme) -> container::Style {
    let light = is_light_theme(theme);
    container::Style {
        background: Some(Background::Color(if light {
            Color::from_rgba(0.10, 0.09, 0.14, 0.045)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.28)
        })),
        border: Border {
            color: if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.07)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.36)
            },
            width: 1.0,
            radius: 19.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
        text_color: None,
    }
}

/// Primary frosted studio card over the Plum Slate + Warm Silver backdrop.
/// NOTE: `shadow` MUST remain `Shadow::default()` on `iced_tiny_skia 0.14.1`, because its
/// software `draw_quad` ignores `clip_mask` when blitting shadow pixmaps during partial-damage redraws.
pub fn vision_card(theme: &Theme) -> container::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    if light {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(0.985, 0.980, 0.968, 0.94))),
            border: Border {
                color: Color::from_rgba(0.11, 0.10, 0.14, 0.12),
                width: 1.0,
                radius: 18.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    } else {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(0.115, 0.113, 0.14, 0.92))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                width: 1.0,
                radius: 18.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Inner subtle frosted card for Customize options, paths, and status summaries.
pub fn inner_glass_card(theme: &Theme) -> container::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    if light {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 0.99, 0.78))),
            border: Border {
                color: Color::from_rgba(0.11, 0.10, 0.14, 0.095),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    } else {
        container::Style {
            text_color: Some(p.text_primary),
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
}

pub fn card_hairline(theme: &Theme) -> container::Style {
    let c = if is_light_theme(theme) {
        Color::from_rgba(0.11, 0.10, 0.14, 0.095)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.095)
    };
    container::Style {
        background: Some(Background::Color(c)),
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
    move |theme| {
        let p = palette(is_light_theme(theme));
        container::Style {
            text_color: Some(p.text_primary),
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
}

/// Tactile macOS Sequoia Satin Primary CTA (Warm Silver in Darkroom · Deep Plum-Obsidian in Light Gallery).
pub fn luminous_white_cta(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let (top, bottom, border_c) = if light {
        match status {
            button::Status::Hovered => (
                Color::from_rgb8(0x36, 0x2F, 0x44),
                Color::from_rgb8(0x28, 0x22, 0x34),
                Color::from_rgba(0.14, 0.11, 0.20, 0.40),
            ),
            button::Status::Pressed => (
                Color::from_rgb8(0x22, 0x1D, 0x2C),
                Color::from_rgb8(0x1C, 0x18, 0x24),
                Color::from_rgba(0.14, 0.11, 0.20, 0.48),
            ),
            button::Status::Disabled => (
                Color::from_rgba(0.24, 0.21, 0.30, 0.38),
                Color::from_rgba(0.24, 0.21, 0.30, 0.38),
                Color::TRANSPARENT,
            ),
            button::Status::Active => (
                Color::from_rgb8(0x2B, 0x25, 0x37),
                Color::from_rgb8(0x1F, 0x1B, 0x29),
                Color::from_rgba(0.12, 0.10, 0.18, 0.35),
            ),
        }
    } else {
        match status {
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
        }
    };
    button::Style {
        background: Some(satin_vertical(top, bottom)),
        text_color: p.text_on_cta,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn emerald_glass_pill(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let (bg, border_c, fg) = if light {
        match status {
            button::Status::Hovered => (
                Color::from_rgb8(0x18, 0x8F, 0x45),
                Color::from_rgba(0.07, 0.42, 0.20, 0.38),
                Color::WHITE,
            ),
            button::Status::Pressed => (
                Color::from_rgb8(0x12, 0x6F, 0x35),
                Color::from_rgba(0.07, 0.42, 0.20, 0.48),
                Color::WHITE,
            ),
            _ => (
                Color::from_rgb8(0x16, 0x83, 0x3F),
                Color::from_rgba(0.07, 0.42, 0.20, 0.28),
                Color::WHITE,
            ),
        }
    } else {
        match status {
            button::Status::Hovered => (
                Color::from_rgba(0.18, 0.62, 0.44, 0.44),
                Color::from_rgba(0.38, 0.86, 0.64, 0.58),
                Color::from_rgb8(0xE6, 0xFB, 0xF1),
            ),
            button::Status::Pressed => (
                Color::from_rgba(0.14, 0.52, 0.36, 0.52),
                Color::from_rgba(0.38, 0.86, 0.64, 0.48),
                Color::from_rgb8(0xE6, 0xFB, 0xF1),
            ),
            _ => (
                Color::from_rgba(0.16, 0.56, 0.40, 0.30),
                Color::from_rgba(0.36, 0.84, 0.62, 0.42),
                Color::from_rgb8(0xE6, 0xFB, 0xF1),
            ),
        }
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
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
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        let bg = if active {
            p.plum.scale_alpha(if light { 0.14 } else { 0.22 })
        } else if light {
            match status {
                button::Status::Hovered => Color::from_rgba(0.10, 0.09, 0.14, 0.08),
                button::Status::Pressed => Color::from_rgba(0.10, 0.09, 0.14, 0.13),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.78),
            }
        } else {
            match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.11),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active && light { p.plum } else { p.text_primary },
            border: Border {
                color: if active {
                    p.plum.scale_alpha(if light { 0.40 } else { 0.48 })
                } else if light {
                    Color::from_rgba(0.11, 0.10, 0.14, 0.13)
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

pub fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let bg = if light {
        match status {
            button::Status::Hovered => Color::from_rgba(0.10, 0.09, 0.14, 0.07),
            button::Status::Pressed => Color::from_rgba(0.10, 0.09, 0.14, 0.13),
            _ => Color::TRANSPARENT,
        }
    } else {
        match status {
            button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            _ => Color::TRANSPARENT,
        }
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: p.text_primary,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn window_close_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = palette(is_light_theme(theme));
    let (bg, fg) = match status {
        button::Status::Hovered => (Color::from_rgb8(0xDC, 0x26, 0x26), Color::WHITE),
        button::Status::Pressed => (Color::from_rgb8(0xB9, 0x1C, 0x1C), Color::WHITE),
        _ => (Color::TRANSPARENT, p.text_primary),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn danger_glass_cta(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let bg = match status {
        button::Status::Hovered => Color::from_rgb8(0xDC, 0x26, 0x26),
        button::Status::Pressed => Color::from_rgb8(0xB9, 0x1C, 0x1C),
        _ => {
            if light {
                Color::from_rgb8(0xC8, 0x1E, 0x2B)
            } else {
                Color::from_rgba(0.84, 0.24, 0.30, 0.78)
            }
        }
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: Color::from_rgba(1.0, 0.56, 0.62, if light { 0.30 } else { 0.45 }),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn aero_checkbox(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let checked = matches!(
        status,
        checkbox::Status::Active { is_checked: true }
            | checkbox::Status::Hovered { is_checked: true }
            | checkbox::Status::Disabled { is_checked: true }
    );
    let hovered = matches!(status, checkbox::Status::Hovered { .. });

    let bg = if checked {
        if light {
            Color::from_rgb8(0x7C, 0x5C, 0xC4)
        } else {
            Color::from_rgb8(0x8B, 0x6B, 0xD6)
        }
    } else if light {
        if hovered {
            Color::from_rgba(0.11, 0.10, 0.14, 0.08)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.86)
        }
    } else if hovered {
        Color::from_rgba(1.0, 1.0, 1.0, 0.12)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
    };

    let border_c = if checked {
        p.plum
    } else if light {
        Color::from_rgba(0.11, 0.10, 0.14, 0.26)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.26)
    };

    checkbox::Style {
        background: Background::Color(bg),
        icon_color: Color::WHITE,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 5.0.into(),
        },
        text_color: Some(p.text_primary),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::backdrop;

    /// Regression guard for `iced_tiny_skia 0.14.1`: its `draw_quad` ignores `clip_mask` when
    /// drawing `Quad.shadow`, causing partial-damage redraws (hover / progress ticks) to paint
    /// an unclipped accumulating black box over the entire installer window.
    #[test]
    fn test_tiny_skia_installer_styles_never_emit_quad_shadows() {
        let themes = [Theme::Dark, Theme::Light];
        let statuses = [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ];

        for theme in &themes {
            for tint in [false, true] {
                assert_eq!(
                    backdrop::backdrop_container(tint)(theme).shadow.color.a,
                    0.0
                );
            }
            assert_eq!(vision_card_rim(theme).shadow.color.a, 0.0);
            assert_eq!(vision_card(theme).shadow.color.a, 0.0);
            assert_eq!(inner_glass_card(theme).shadow.color.a, 0.0);
            assert_eq!(card_hairline(theme).shadow.color.a, 0.0);
            assert_eq!(
                badge_pill(Color::WHITE, Color::BLACK, Color::WHITE)(theme)
                    .shadow
                    .color
                    .a,
                0.0
            );
            assert_eq!(
                check_halo_circle(Color::WHITE, Color::BLACK)(theme)
                    .shadow
                    .color
                    .a,
                0.0
            );

            for status in statuses {
                assert_eq!(luminous_white_cta(theme, status).shadow.color.a, 0.0);
                assert_eq!(emerald_glass_pill(theme, status).shadow.color.a, 0.0);
                assert_eq!(glass_chip_button(false)(theme, status).shadow.color.a, 0.0);
                assert_eq!(glass_chip_button(true)(theme, status).shadow.color.a, 0.0);
                assert_eq!(ghost_button(theme, status).shadow.color.a, 0.0);
                assert_eq!(window_close_button(theme, status).shadow.color.a, 0.0);
                assert_eq!(danger_glass_cta(theme, status).shadow.color.a, 0.0);
            }
        }
    }
}
