use iced::widget::{button, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector};

// ── MinDesign v3.2 — Option 2: Ultra-Minimal Focus & Solar Amber-Rose Palette ──

pub const TEXT_PRIMARY: Color = Color::from_rgba(0.97, 0.985, 1.0, 0.96);
pub const TEXT_SECONDARY: Color = Color::from_rgba(0.84, 0.89, 0.95, 0.78);
pub const TEXT_MUTED: Color = Color::from_rgba(0.74, 0.80, 0.88, 0.56);
pub const TEXT_DARK: Color = Color::from_rgb(0.06, 0.08, 0.12);

pub const SOLAR_AMBER: Color = Color::from_rgb(0.9608, 0.6196, 0.0431); // #F59E0B
pub const SOLAR_ROSE: Color = Color::from_rgb(0.9255, 0.2824, 0.6000); // #EC4899
pub const SOLAR_CORAL: Color = Color::from_rgb(0.9843, 0.4431, 0.5216); // #FB7185

pub const EMERALD_BRIGHT: Color = Color::from_rgb(0.42, 0.92, 0.72);
pub const AMBER_WARN: Color = Color::from_rgb(0.98, 0.75, 0.28);
pub const ROSE_DANGER: Color = Color::from_rgb(0.98, 0.44, 0.52);
pub const SKY_ACCENT: Color = Color::from_rgb(0.46, 0.76, 1.0);

pub const FONT_UI: Font = minstudio_ui::fonts::UI_REGULAR;
pub const FONT_MONO: Font = minstudio_ui::fonts::MONO_REGULAR;

pub fn minimage_studio_theme() -> minstudio_ui::StudioTheme {
    minstudio_ui::StudioTheme::with_glass(
        minstudio_ui::AppId::MinImage,
        minstudio_ui::ThemeMode::VisionGlass,
        None,
        minstudio_ui::BackdropStatus::AcrylicActive,
        minstudio_ui::GlassSettings::balanced(),
    )
}

pub fn minimage_studio_theme_for(
    mode: minstudio_ui::ThemeMode,
    backdrop: minstudio_ui::BackdropStatus,
    glass: minstudio_ui::GlassSettings,
) -> minstudio_ui::StudioTheme {
    minstudio_ui::StudioTheme::with_glass(
        minstudio_ui::AppId::MinImage,
        mode,
        None,
        backdrop,
        glass,
    )
}

/// Borderless Spatial Floating Header glass capsule (MinDesign v3.2 Option 2 — all 5 ThemeModes).
pub fn spatial_header_pill(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    move |th| minstudio_ui::theme::header_pill_style(t)(th)
}

/// Option 2 (Ultra-Minimal Focus): Solar Amber-Rose signature version badge (`v2.2.2`).
pub fn solar_version_badge(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    minstudio_ui::theme::badge_pill_style(t.accent_soft, t.accent_border, t.accent_text)
}

/// Option 2 (Ultra-Minimal Focus): Slim Left Hover-Expand Pill Dock powered by MinDesign v3.2
/// adaptive frosting (`60px` airy collapsed pill -> `208px` dense high-frost expanded menu).
pub fn focus_left_dock_style(
    ms: &minstudio_ui::StudioTheme,
    expand_ratio: f32,
) -> impl Fn(&Theme) -> container::Style {
    minstudio_ui::theme::floating_dock_style_expanded(*ms, expand_ratio)
}

/// Option 2 (Ultra-Minimal Focus): Solar Amber-Rose active orb on the Slim Left Pill Dock
/// matching `minimage_02_minimal.png` (`#F59E0B -> #EC4899 -> #FB7185` glow circle).
pub fn solar_dock_orb_button(
    ms: &minstudio_ui::StudioTheme,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        if active {
            let hovered = matches!(status, button::Status::Hovered);
            let grad = iced::gradient::Linear::new(iced::Radians(2.356))
                .add_stop(0.0, SOLAR_AMBER)
                .add_stop(0.55, SOLAR_ROSE)
                .add_stop(1.0, SOLAR_CORAL);
            button::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
                text_color: Color::WHITE,
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.85 } else { 0.62 }),
                    width: 1.2,
                    radius: 999.0.into(),
                },
                shadow: if t.is_lite {
                    Shadow::default()
                } else {
                    Shadow {
                        color: Color::from_rgba(
                            SOLAR_ROSE.r,
                            SOLAR_ROSE.g,
                            SOLAR_ROSE.b,
                            if hovered { 0.58 } else { 0.44 },
                        ),
                        offset: Vector::new(0.0, 4.0),
                        blur_radius: if hovered { 20.0 } else { 15.0 },
                    }
                },
                snap: false,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => t.surface_card_hover,
                button::Status::Pressed => t.accent_soft,
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: t.text_secondary,
                border: Border {
                    color: if matches!(status, button::Status::Hovered) {
                        t.border_hairline
                    } else {
                        Color::TRANSPARENT
                    },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }
}

/// Option 2 (Ultra-Minimal Focus): Solar Amber-Rose gradient primary pill CTA (Welcome Open CTA).
pub fn solar_primary_cta(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let pressed = matches!(status, button::Status::Pressed);
        let disabled = matches!(status, button::Status::Disabled);
        let grad = iced::gradient::Linear::new(iced::Radians(2.356))
            .add_stop(0.0, SOLAR_AMBER)
            .add_stop(0.58, SOLAR_ROSE)
            .add_stop(1.0, SOLAR_CORAL);
        button::Style {
            background: Some(if disabled {
                Background::Color(t.surface_subtle)
            } else if pressed {
                Background::Color(SOLAR_ROSE)
            } else {
                Background::Gradient(iced::Gradient::Linear(grad))
            }),
            text_color: if disabled { t.text_muted } else { Color::WHITE },
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.72 } else { 0.46 }),
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: if t.is_lite || pressed || disabled {
                Shadow::default()
            } else {
                Shadow {
                    color: Color::from_rgba(
                        SOLAR_AMBER.r,
                        SOLAR_ROSE.g,
                        SOLAR_CORAL.b,
                        if hovered { 0.54 } else { 0.38 },
                    ),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: if hovered { 26.0 } else { 20.0 },
                }
            },
            snap: true,
        }
    }
}

/// Option 2 (Ultra-Minimal Focus): Unobtrusive quick-toggle chip inside the Top Dynamic Island.
pub fn island_toggle_pill(
    ms: &minstudio_ui::StudioTheme,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            t.accent_soft
        } else if hovered {
            t.surface_card_hover
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                t.accent_text
            } else if hovered {
                t.text_primary
            } else {
                t.text_secondary
            },
            border: Border {
                color: if active {
                    t.accent_border
                } else if hovered {
                    t.border_hairline
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Option 2 (Ultra-Minimal Focus): Sleek on-demand floating right inspector glass panel (collapsed by default).
pub fn focus_floating_inspector_style(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    move |th| {
        let mut s = minstudio_ui::theme::workstation_inspector_style(t)(th);
        s.border.radius = 24.0.into();
        if !t.is_lite {
            s.border.color = t.specular_top;
            s.border.width = 1.15;
        }
        s
    }
}

/// Option 2 (Ultra-Minimal Focus): Airy focal drop-target well inside `focus_stage_frame`.
pub fn focus_drop_zone_style(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    move |_theme| container::Style {
        text_color: Some(t.text_primary),
        background: Some(Background::Color(if t.is_dark {
            Color::from_rgba(0.06, 0.08, 0.14, if t.is_lite { 0.85 } else { 0.36 })
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.56)
        })),
        border: Border {
            color: t.accent_border,
            width: 1.2,
            radius: 20.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Theme-aware translucent card nested inside floating Option 2 glass panels (all 5 ThemeModes).
pub fn themed_inner_card(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    move |_theme| container::Style {
        text_color: Some(t.text_primary),
        background: Some(Background::Color(t.surface_inset)),
        border: Border {
            color: t.border_hairline,
            width: 1.0,
            radius: 15.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Theme-aware chip button with Solar Amber-Rose active state across all 5 ThemeModes.
pub fn themed_chip_button(
    ms: &minstudio_ui::StudioTheme,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let disabled = matches!(status, button::Status::Disabled);
        if active {
            button::Style {
                background: Some(Background::Color(t.accent_soft)),
                text_color: t.accent_text,
                border: Border {
                    color: t.accent_border,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => t.surface_card_hover,
                button::Status::Pressed => t.accent_soft,
                button::Status::Disabled => Color::from_rgba(1.0, 1.0, 1.0, 0.03),
                button::Status::Active => t.surface_subtle,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if disabled { t.text_muted } else { t.text_primary },
                border: Border {
                    color: t.border_hairline,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        }
    }
}

/// Theme-aware ghost button across all 5 ThemeModes.
pub fn themed_ghost_button(
    ms: &minstudio_ui::StudioTheme,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            t.accent_soft
        } else if hovered {
            t.surface_subtle
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                t.accent_text
            } else if hovered {
                t.text_primary
            } else {
                t.text_secondary
            },
            border: Border {
                color: if active {
                    t.accent_border
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Theme-aware emerald translucent pill (`Copy Clean`) with high WCAG contrast in Dark & Light modes.
pub fn themed_emerald_pill(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let pressed = matches!(status, button::Status::Pressed);
        let disabled = matches!(status, button::Status::Disabled);
        let (bg, border_c, fg) = if t.is_dark {
            (
                if disabled {
                    Color::from_rgba(0.20, 0.55, 0.42, 0.20)
                } else if pressed {
                    Color::from_rgba(0.16, 0.60, 0.44, 0.62)
                } else if hovered {
                    Color::from_rgba(0.20, 0.72, 0.52, 0.56)
                } else {
                    Color::from_rgba(0.18, 0.66, 0.48, 0.40)
                },
                Color::from_rgba(0.48, 0.94, 0.74, if hovered { 0.72 } else { 0.50 }),
                Color::from_rgb(0.92, 1.0, 0.96),
            )
        } else {
            (
                if disabled {
                    Color::from_rgba(0.02, 0.58, 0.41, 0.12)
                } else if pressed {
                    Color::from_rgba(0.02, 0.58, 0.41, 0.30)
                } else if hovered {
                    Color::from_rgba(0.02, 0.58, 0.41, 0.24)
                } else {
                    t.ok_bg
                },
                t.ok,
                t.ok_text,
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Theme-aware luminous white / high-contrast obsidian CTA (`Save Clean PNG`, `Run Batch`).
pub fn themed_luminous_cta(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    minstudio_ui::theme::tactile_white_cta_style(*ms)
}

/// Theme-aware danger pill (`Cancel`, `Delete`).
pub fn themed_danger_button(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                Color {
                    a: if t.is_dark { 0.42 } else { 0.26 },
                    ..t.danger
                }
            } else {
                t.danger_bg
            })),
            text_color: t.danger_text,
            border: Border {
                color: Color {
                    a: 0.48,
                    ..t.danger
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Theme-aware window close button.
pub fn themed_window_close_button(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = *ms;
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                Color::from_rgba(0.88, 0.22, 0.26, 0.90)
            } else {
                Color::TRANSPARENT
            })),
            text_color: if hovered { Color::WHITE } else { t.text_primary },
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Theme-aware vertical divider inside floating capsules & Dynamic Island.
pub fn themed_divider(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let c = ms.border_hairline;
    move |_theme| container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}

/// Theme-aware popover container (Glass Settings, More actions, Toast).
pub fn themed_popover(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    glass_popover_card(ms)
}

/// Theme-aware optical slider with Solar Amber-Rose active rail.
pub fn themed_slider(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    minstudio_ui::theme::glass_slider_style(*ms)
}

/// Theme-aware frosted text input.
pub fn themed_text_input(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    minstudio_ui::theme::glass_input_style(*ms)
}

/// Theme-aware minimal scrollbar.
pub fn themed_scrollable(
    ms: &minstudio_ui::StudioTheme,
) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    minstudio_ui::theme::glass_scrollable_style(*ms)
}

/// Dense floating Glass Settings / Popover card adapting cleanly to all 5 ThemeModes.
pub fn glass_popover_card(ms: &minstudio_ui::StudioTheme) -> impl Fn(&Theme) -> container::Style {
    let t = *ms;
    let alpha = t.glass.menu_expanded_frost.clamp(0.84, 0.97);
    let bg = if t.is_lite {
        t.surface_elevated
    } else if t.is_dark {
        Color::from_rgba(0.055, 0.078, 0.125, alpha)
    } else {
        Color::from_rgba(0.975, 0.986, 1.0, alpha.max(0.92))
    };
    move |_theme| container::Style {
        text_color: Some(t.text_primary),
        background: Some(Background::Color(bg)),
        border: Border {
            color: if t.is_lite {
                t.border_strong
            } else {
                t.specular_top
            },
            width: 1.2,
            radius: 20.0.into(),
        },
        shadow: if t.is_lite {
            Shadow::default()
        } else {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.60 } else { 0.18 }),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 36.0,
            }
        },
        snap: true,
    }
}

pub fn display_semibold() -> Font {
    minstudio_ui::fonts::DISPLAY_SEMIBOLD
}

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

// ── Container Styles ────────────────────────────────────────────────────────

/// Transparent overlay container positioned directly over a GPU SDF real-time frosted glass region.
pub fn glass_overlay_slot(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: None,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Subtle translucent card nested inside a VisionOS glass panel (MinDesign v2 Cut-Glass).
pub fn inner_glass_card(_theme: &Theme) -> container::Style {
    let ms = minimage_studio_theme();
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(ms.cut_glass_bg(false)),
        border: Border {
            color: ms.border_strong,
            width: 1.0,
            radius: 15.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.36),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        snap: false,
    }
}

/// Soft horizontal hairline inside VisionOS cards.
pub fn card_hairline(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
        ..Default::default()
    }
}

/// Small badge pill (Emerald / Amber / Sky / Neutral).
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

/// Active filmstrip thumbnail ring.
pub fn filmstrip_thumb_frame(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.26))),
        border: Border {
            color: if active {
                Color::from_rgba(1.0, 1.0, 1.0, 0.95)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            },
            width: if active { 2.0 } else { 1.0 },
            radius: 10.0.into(),
        },
        shadow: if active {
            Shadow {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.30),
                offset: Vector::ZERO,
                blur_radius: 10.0,
            }
        } else {
            Shadow::default()
        },
        snap: false,
        text_color: Some(TEXT_PRIMARY),
    }
}

// ── Button Styles ───────────────────────────────────────────────────────────

/// Demo 3 signature Luminous Solid White Pill CTA (`Save Clean PNG (0 EXIF)`).
pub fn luminous_white_cta(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, blur) = match status {
        button::Status::Hovered => (Color::from_rgba(1.0, 1.0, 1.0, 1.0), 22.0),
        button::Status::Pressed => (Color::from_rgba(0.90, 0.93, 0.97, 0.96), 10.0),
        button::Status::Disabled => (Color::from_rgba(1.0, 1.0, 1.0, 0.42), 0.0),
        button::Status::Active => (Color::from_rgba(0.98, 0.99, 1.0, 0.96), 16.0),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_DARK,
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.95),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.34),
            offset: Vector::new(0.0, 2.0),
            blur_radius: blur,
        },
        snap: false,
    }
}

/// Demo 3 signature Emerald Translucent Pill (`Copy Clean`).
pub fn emerald_glass_pill(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_c) = match status {
        button::Status::Hovered => (
            Color::from_rgba(0.20, 0.72, 0.52, 0.56),
            Color::from_rgba(0.54, 0.96, 0.78, 0.70),
        ),
        button::Status::Pressed => (
            Color::from_rgba(0.16, 0.60, 0.44, 0.62),
            Color::from_rgba(0.54, 0.96, 0.78, 0.55),
        ),
        button::Status::Disabled => (
            Color::from_rgba(0.20, 0.55, 0.42, 0.20),
            Color::from_rgba(0.54, 0.96, 0.78, 0.16),
        ),
        button::Status::Active => (
            Color::from_rgba(0.18, 0.66, 0.48, 0.42),
            Color::from_rgba(0.48, 0.94, 0.74, 0.50),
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

/// Frosted glass chip / secondary action pill (toggleable active state).
pub fn glass_chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        if active {
            button::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.24))),
                text_color: Color::WHITE,
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.62),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                button::Status::Disabled => Color::from_rgba(1.0, 1.0, 1.0, 0.04),
                button::Status::Active => Color::from_rgba(1.0, 1.0, 1.0, 0.09),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if matches!(status, button::Status::Disabled) {
                    TEXT_MUTED
                } else {
                    TEXT_PRIMARY
                },
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }
}

/// Compact rounded-rect tile button for Windows 11 Default Apps 42-format / 21-RAW grid.
pub fn assoc_tile_button(is_default: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_c) = if is_default {
            (
                Color::from_rgba(0.18, 0.68, 0.48, if hovered { 0.30 } else { 0.18 }),
                Color::from_rgba(0.42, 0.92, 0.72, if hovered { 0.65 } else { 0.40 }),
            )
        } else {
            (
                Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.14 } else { 0.07 }),
                Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.36 } else { 0.16 }),
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Ghost icon/text button for bottom capsule, top chrome, and window controls.
pub fn ghost_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            Color::from_rgba(1.0, 1.0, 1.0, 0.20)
        } else {
            match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                _ => Color::TRANSPARENT,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { Color::WHITE } else { TEXT_PRIMARY },
            border: Border {
                color: if active {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.35)
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Subtle danger pill (for Cancel / Delete).
pub fn danger_glass_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(0.92, 0.28, 0.36, 0.42),
        button::Status::Pressed => Color::from_rgba(0.84, 0.22, 0.30, 0.55),
        _ => Color::from_rgba(0.92, 0.28, 0.36, 0.22),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb(1.0, 0.86, 0.88),
        border: Border {
            color: Color::from_rgba(0.98, 0.44, 0.52, 0.42),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Backdrop thumbnail card button inside Offline AI Studio (active luminous white ring).
pub fn backdrop_card_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let border_c = if active {
            Color::from_rgba(1.0, 1.0, 1.0, 0.95)
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.45)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.16)
        };
        button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_c,
                width: if active { 1.8 } else { 1.0 },
                radius: 12.0.into(),
            },
            shadow: if active {
                Shadow {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.28),
                    offset: Vector::ZERO,
                    blur_radius: 12.0,
                }
            } else {
                Shadow::default()
            },
            snap: false,
        }
    }
}

/// Circular solid color swatch button for Solid Backdrop mode in AI Cutout.
pub fn solid_swatch_button(
    swatch: Color,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let border_c = if active {
            Color::WHITE
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.65)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.25)
        };
        button::Style {
            background: Some(Background::Color(swatch)),
            text_color: TEXT_PRIMARY,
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

/// Demo 3 VisionOS optical slider: crisp white fill + frosted inactive track + pure white circle knob.
pub fn aero_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let knob_radius = match status {
        slider::Status::Dragged => 7.5,
        slider::Status::Hovered => 7.0,
        slider::Status::Active => 6.2,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.94)),
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.22)),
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
            background: Background::Color(Color::WHITE),
            border_width: 1.0,
            border_color: Color::from_rgba(0.0, 0.0, 0.0, 0.22),
        },
    }
}

/// Frosted glass text input (Command Palette search, suffix input).
pub fn glass_text_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.09)),
        border: Border {
            color: if focused {
                Color::from_rgba(1.0, 1.0, 1.0, 0.55)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            },
            width: 1.0,
            radius: 12.0.into(),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(0.46, 0.76, 1.0, 0.35),
    }
}

/// Minimal translucent scrollbar matching VisionOS.
pub fn glass_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut base = scrollable::default(theme, status);
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
            Color::from_rgba(1.0, 1.0, 1.0, 0.42)
        }
        _ => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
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
