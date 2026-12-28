use iced::gradient::Linear;
use iced::widget::{button, checkbox, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme, Vector};

// ── MinImage — macOS Sequoia / Arc Tactile Craft (Photographic Darkroom) ────
// Curated 2-Tone Editorial Pairing: Plum Slate (#9A7BE0 / #7C5CC4) + Warm Silver (#C8C6CC)
// Clean tactile studio palette: zero neon orbs, zero blue glare, zero external UI-kit coupling.

pub const FONT_UI: Font = Font::with_name("Inter");
pub const FONT_DISPLAY: Font = Font::with_name("Be Vietnam Pro");
pub const FONT_MONO: Font = Font::with_name("JetBrains Mono");

pub fn ui_semibold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..FONT_UI
    }
}

pub fn display_semibold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..FONT_DISPLAY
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
    // Semantic macOS Settings muted tones for the 5 studio tools & telemetry
    pub amber: Color,
    pub plum: Color,
    pub sapphire: Color,
    pub teal: Color,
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
            sapphire: Color::from_rgb8(0x1D, 0x4E, 0xD8),
            teal: Color::from_rgb8(0x0F, 0x76, 0x6E),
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
            sapphire: Color::from_rgb8(0x78, 0xAE, 0xF8),
            teal: Color::from_rgb8(0x45, 0xCE, 0xBD),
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

// ── Container Styles ────────────────────────────────────────────────────────

/// Transparent overlay slot aligned pixel-for-pixel over a real-time GPU frosted glass region.
pub fn glass_overlay_slot(theme: &Theme) -> container::Style {
    let p = palette(is_light_theme(theme));
    container::Style {
        text_color: Some(p.text_primary),
        background: None,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Subtle translucent nested card inside studio drawers/modals (airier, crisp hairline).
pub fn inner_glass_card(theme: &Theme) -> container::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    if light {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(0.99, 0.99, 0.98, 0.72))),
            border: Border {
                color: Color::from_rgba(0.11, 0.10, 0.14, 0.09),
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
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.09),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Elevated tactile floating popover (More menu / Toast).
pub fn floating_popover(theme: &Theme) -> container::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    if light {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(0.99, 0.99, 0.98, 0.96))),
            border: Border {
                color: Color::from_rgba(0.11, 0.10, 0.14, 0.12),
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.08, 0.07, 0.12, 0.14),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 22.0,
            },
            snap: false,
        }
    } else {
        container::Style {
            text_color: Some(p.text_primary),
            background: Some(Background::Color(Color::from_rgba(0.11, 0.11, 0.135, 0.95))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.13),
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.46),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 24.0,
            },
            snap: false,
        }
    }
}

/// Hairline vertical divider inside the bottom control pill.
pub fn capsule_divider(theme: &Theme) -> container::Style {
    let c = if is_light_theme(theme) {
        Color::from_rgba(0.11, 0.10, 0.14, 0.13)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
    };
    container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}

/// Subtle horizontal hairline inside cards and modals.
pub fn card_hairline(theme: &Theme) -> container::Style {
    let c = if is_light_theme(theme) {
        Color::from_rgba(0.11, 0.10, 0.14, 0.09)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.09)
    };
    container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}

/// Small semantic badge pill (no glow).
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

/// Active filmstrip thumbnail ring (tactile warm silver / amber highlight, zero glow).
pub fn filmstrip_thumb_frame(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let light = is_light_theme(theme);
        let p = palette(light);
        container::Style {
            background: Some(Background::Color(if light {
                Color::from_rgba(0.10, 0.09, 0.13, 0.06)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.30)
            })),
            border: Border {
                color: if active {
                    p.amber
                } else if light {
                    Color::from_rgba(0.11, 0.10, 0.14, 0.14)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                },
                width: if active { 2.0 } else { 1.0 },
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
            text_color: Some(p.text_primary),
        }
    }
}

// ── Button Styles ───────────────────────────────────────────────────────────

/// Left vertical studio rail button with macOS Settings semantic muted accent on active state.
pub fn dock_icon_button(
    active: bool,
    accent: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        if active {
            button::Style {
                background: Some(Background::Color(accent.scale_alpha(if light {
                    0.15
                } else {
                    0.22
                }))),
                text_color: accent,
                border: Border {
                    color: accent.scale_alpha(if light { 0.38 } else { 0.45 }),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.07)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.09)
                    }
                }
                button::Status::Pressed => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.12)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.14)
                    }
                }
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.text_secondary,
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }
}

/// Tactile macOS Sequoia Satin Primary CTA (Warm Silver in Darkroom · Deep Plum-Obsidian in Light Gallery).
/// Subtle ~4% vertical sheen + 1px specular border, zero neon glow.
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
                Color::from_rgba(0.24, 0.21, 0.30, 0.42),
                Color::from_rgba(0.24, 0.21, 0.30, 0.42),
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
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if light { 0.14 } else { 0.28 }),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
        snap: false,
    }
}

/// Tactile Forest Emerald satin pill (`Copy Clean` / `Scrub All` / Update ready).
pub fn emerald_glass_pill(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let (top, bottom, border_c, fg) = if light {
        match status {
            button::Status::Hovered => (
                Color::from_rgb8(0x18, 0x8F, 0x45),
                Color::from_rgb8(0x14, 0x76, 0x39),
                Color::from_rgba(0.07, 0.42, 0.20, 0.35),
                Color::WHITE,
            ),
            button::Status::Pressed => (
                Color::from_rgb8(0x12, 0x6F, 0x35),
                Color::from_rgb8(0x10, 0x62, 0x2F),
                Color::from_rgba(0.07, 0.42, 0.20, 0.45),
                Color::WHITE,
            ),
            button::Status::Disabled => (
                Color::from_rgba(0.08, 0.50, 0.24, 0.35),
                Color::from_rgba(0.08, 0.50, 0.24, 0.35),
                Color::TRANSPARENT,
                Color::from_rgba(1.0, 1.0, 1.0, 0.72),
            ),
            button::Status::Active => (
                Color::from_rgb8(0x16, 0x83, 0x3F),
                Color::from_rgb8(0x12, 0x6D, 0x34),
                Color::from_rgba(0.07, 0.42, 0.20, 0.28),
                Color::WHITE,
            ),
        }
    } else {
        match status {
            button::Status::Hovered => (
                Color::from_rgba(0.18, 0.62, 0.44, 0.44),
                Color::from_rgba(0.14, 0.52, 0.36, 0.44),
                Color::from_rgba(0.38, 0.86, 0.64, 0.56),
                Color::from_rgb8(0xEC, 0xFD, 0xF5),
            ),
            button::Status::Pressed => (
                Color::from_rgba(0.14, 0.52, 0.36, 0.52),
                Color::from_rgba(0.12, 0.44, 0.30, 0.52),
                Color::from_rgba(0.38, 0.86, 0.64, 0.48),
                Color::from_rgb8(0xEC, 0xFD, 0xF5),
            ),
            button::Status::Disabled => (
                Color::from_rgba(0.16, 0.48, 0.35, 0.18),
                Color::from_rgba(0.16, 0.48, 0.35, 0.18),
                Color::from_rgba(0.38, 0.86, 0.64, 0.16),
                Color::from_rgba(0.82, 0.94, 0.88, 0.45),
            ),
            button::Status::Active => (
                Color::from_rgba(0.16, 0.56, 0.40, 0.32),
                Color::from_rgba(0.13, 0.48, 0.34, 0.32),
                Color::from_rgba(0.36, 0.84, 0.62, 0.40),
                Color::from_rgb8(0xE6, 0xFB, 0xF1),
            ),
        }
    };
    button::Style {
        background: Some(satin_vertical(top, bottom)),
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

/// Secondary studio chip / toggle button with crisp hairline border.
pub fn glass_chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        if active {
            button::Style {
                background: Some(Background::Color(if light {
                    p.plum.scale_alpha(0.13)
                } else {
                    p.plum.scale_alpha(0.22)
                })),
                text_color: if light { p.plum } else { p.text_primary },
                border: Border {
                    color: p.plum.scale_alpha(if light { 0.38 } else { 0.50 }),
                    width: 1.0,
                    radius: 9.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.08)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.11)
                    }
                }
                button::Status::Pressed => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.13)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                    }
                }
                button::Status::Disabled => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.025)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.03)
                    }
                }
                button::Status::Active => {
                    if light {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.72)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.065)
                    }
                }
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if matches!(status, button::Status::Disabled) {
                    p.text_muted
                } else {
                    p.text_primary
                },
                border: Border {
                    color: if light {
                        Color::from_rgba(0.11, 0.10, 0.14, 0.12)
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
}

/// Compact rounded-rect tile button for Windows 11 Default Apps 42-format / 21-RAW grid.
pub fn assoc_tile_button(is_default: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_c) = if is_default {
            (
                p.emerald.scale_alpha(if hovered {
                    0.22
                } else if light {
                    0.11
                } else {
                    0.15
                }),
                p.emerald.scale_alpha(if hovered { 0.55 } else { 0.36 }),
            )
        } else if light {
            (
                Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.92 } else { 0.68 }),
                Color::from_rgba(0.11, 0.10, 0.14, if hovered { 0.22 } else { 0.10 }),
            )
        } else {
            (
                Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.10 } else { 0.05 }),
                Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.24 } else { 0.11 }),
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Ghost icon/text button for bottom capsule, top chrome, and window controls.
pub fn ghost_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        let bg = if active {
            if light {
                Color::from_rgba(0.10, 0.09, 0.14, 0.10)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
            }
        } else {
            match status {
                button::Status::Hovered => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.07)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.10)
                    }
                }
                button::Status::Pressed => {
                    if light {
                        Color::from_rgba(0.10, 0.09, 0.14, 0.12)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                    }
                }
                _ => Color::TRANSPARENT,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: if active {
                    if light {
                        Color::from_rgba(0.11, 0.10, 0.14, 0.18)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                    }
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Window close button (whisper-clean until hovered crimson).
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

/// Subtle danger pill (for Cancel / Delete).
pub fn danger_glass_button(theme: &Theme, status: button::Status) -> button::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let bg = match status {
        button::Status::Hovered => p.rose.scale_alpha(if light { 0.20 } else { 0.34 }),
        button::Status::Pressed => p.rose.scale_alpha(if light { 0.28 } else { 0.44 }),
        _ => p.rose.scale_alpha(if light { 0.11 } else { 0.18 }),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if light {
            p.rose
        } else {
            Color::from_rgb8(0xFF, 0xD8, 0xDE)
        },
        border: Border {
            color: p.rose.scale_alpha(0.38),
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Backdrop thumbnail card button inside Offline AI Studio.
pub fn backdrop_card_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        let border_c = if active {
            p.plum
        } else if matches!(status, button::Status::Hovered) {
            if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.36)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.38)
            }
        } else if light {
            Color::from_rgba(0.11, 0.10, 0.14, 0.14)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
        };
        button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: p.text_primary,
            border: Border {
                color: border_c,
                width: if active { 1.8 } else { 1.0 },
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Circular solid color swatch button for Solid Backdrop mode in AI Cutout.
pub fn solid_swatch_button(
    swatch: Color,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let light = is_light_theme(theme);
        let p = palette(light);
        let border_c = if active {
            p.amber
        } else if matches!(status, button::Status::Hovered) {
            if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.50)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.55)
            }
        } else if light {
            Color::from_rgba(0.11, 0.10, 0.14, 0.22)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.22)
        };
        button::Style {
            background: Some(Background::Color(swatch)),
            text_color: p.text_primary,
            border: Border {
                color: border_c,
                width: if active { 2.0 } else { 1.0 },
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

// ── Slider, TextInput, Scrollable Styles ────────────────────────────────────

/// Precision optical slider (tactile hairline track + warm silver/amber indicator).
pub fn aero_slider(theme: &Theme, status: slider::Status) -> slider::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let knob_radius = match status {
        slider::Status::Dragged => 7.0,
        slider::Status::Hovered => 6.6,
        slider::Status::Active => 5.8,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(if light {
                    p.plum
                } else {
                    Color::from_rgb8(0xE8, 0xE4, 0xDF)
                }),
                Background::Color(if light {
                    Color::from_rgba(0.11, 0.10, 0.14, 0.14)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18)
                }),
            ),
            width: 3.0,
            border: Border {
                radius: 2.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: knob_radius,
            },
            background: Background::Color(if light { Color::WHITE } else { Color::from_rgb8(0xF7, 0xF5, 0xF2) }),
            border_width: 1.2,
            border_color: if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.24)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.30)
            },
        },
    }
}

/// Tactile frosted text input (Command Palette search, suffix input).
pub fn glass_text_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(if light {
            Color::from_rgba(1.0, 1.0, 1.0, 0.86)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.065)
        }),
        border: Border {
            color: if focused {
                p.plum.scale_alpha(0.70)
            } else if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.14)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        icon: p.text_secondary,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: p.plum.scale_alpha(0.30),
    }
}

/// Consistent Darkroom / Warm Gallery Light checkbox styled with Plum Slate accent.
pub fn studio_checkbox(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let light = is_light_theme(theme);
    let p = palette(light);
    let checked = matches!(
        status,
        checkbox::Status::Active { is_checked: true }
            | checkbox::Status::Hovered { is_checked: true }
            | checkbox::Status::Disabled { is_checked: true }
    );
    let hovered = matches!(status, checkbox::Status::Hovered { .. });
    let disabled = matches!(status, checkbox::Status::Disabled { .. });

    let bg = if checked {
        let base = if light {
            Color::from_rgb8(0x7C, 0x5C, 0xC4)
        } else {
            Color::from_rgb8(0x8B, 0x6B, 0xD6)
        };
        if disabled {
            base.scale_alpha(0.45)
        } else if hovered {
            if light {
                Color::from_rgb8(0x6E, 0x4E, 0xB8)
            } else {
                Color::from_rgb8(0x9A, 0x7B, 0xE0)
            }
        } else {
            base
        }
    } else if light {
        if hovered {
            Color::from_rgba(0.11, 0.10, 0.14, 0.08)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.85)
        }
    } else if hovered {
        Color::from_rgba(1.0, 1.0, 1.0, 0.13)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.065)
    };

    let border_c = if checked {
        if light {
            Color::from_rgb8(0x6B, 0x4C, 0xB3)
        } else {
            Color::from_rgb8(0xB3, 0x99, 0xEE)
        }
    } else if light {
        Color::from_rgba(0.11, 0.10, 0.14, if hovered { 0.34 } else { 0.24 })
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.38 } else { 0.24 })
    };

    checkbox::Style {
        background: Background::Color(bg),
        icon_color: Color::WHITE,
        border: Border {
            color: border_c,
            width: 1.0,
            radius: 5.0.into(),
        },
        text_color: Some(if disabled { p.text_muted } else { p.text_primary }),
    }
}

/// Minimal hairline scrollbar matching Sequoia/Arc craft.
pub fn glass_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let light = is_light_theme(theme);
    let mut base = scrollable::default(theme, status);
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
            if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.32)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.34)
            }
        }
        _ => {
            if light {
                Color::from_rgba(0.11, 0.10, 0.14, 0.15)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.15)
            }
        }
    };
    base.container = container::Style::default();
    base.vertical_rail.background = None;
    base.vertical_rail.border = Border::default();
    base.vertical_rail.scroller.background = Background::Color(scroller_color);
    base.vertical_rail.scroller.border = Border {
        radius: 999.0.into(),
        ..Default::default()
    };
    base.horizontal_rail.background = None;
    base.horizontal_rail.border = Border::default();
    base.horizontal_rail.scroller.background = Background::Color(scroller_color);
    base.horizontal_rail.scroller.border = Border {
        radius: 999.0.into(),
        ..Default::default()
    };
    base
}
