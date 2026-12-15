use iced::widget::{button, container, scrollable, slider, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector};

// ── Aero Prism VisionOS Color Palette ───────────────────────────────────────

pub const TEXT_PRIMARY: Color = Color::from_rgba(0.97, 0.985, 1.0, 0.96);
pub const TEXT_SECONDARY: Color = Color::from_rgba(0.84, 0.89, 0.95, 0.78);
pub const TEXT_MUTED: Color = Color::from_rgba(0.74, 0.80, 0.88, 0.56);
pub const TEXT_DARK: Color = Color::from_rgb(0.06, 0.08, 0.12);

pub const EMERALD_BRIGHT: Color = Color::from_rgb(0.42, 0.92, 0.72);
pub const AMBER_WARN: Color = Color::from_rgb(0.98, 0.75, 0.28);
pub const ROSE_DANGER: Color = Color::from_rgb(0.98, 0.44, 0.52);
pub const SKY_ACCENT: Color = Color::from_rgb(0.46, 0.76, 1.0);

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

/// Subtle translucent card nested inside a VisionOS glass panel (for metrics, model rows, file lists).
pub fn inner_glass_card(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.075))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Elevated dark-crystal floating popover (e.g. More menu or Toast pill).
pub fn floating_popover(_theme: &Theme) -> container::Style {
    container::Style {
        text_color: Some(TEXT_PRIMARY),
        background: Some(Background::Color(Color::from_rgba(0.08, 0.11, 0.16, 0.84))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.24),
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        snap: false,
    }
}

/// Soft vertical divider inside the bottom curved glass capsule.
pub fn capsule_divider(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.20))),
        ..Default::default()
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

/// Demo 3 signature Left Crystal Dock button:
/// Active item renders as a luminous solid white circle (`#FFFFFF`) with dark icon!
pub fn dock_icon_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        if active {
            button::Style {
                background: Some(Background::Color(Color::WHITE)),
                text_color: TEXT_DARK,
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.9),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.42),
                    offset: Vector::ZERO,
                    blur_radius: 14.0,
                },
                snap: false,
            }
        } else {
            let bg = match status {
                button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.24),
                _ => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: TEXT_PRIMARY,
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                shadow: Shadow::default(),
                snap: false,
            }
        }
    }
}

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

/// Window close button (whisper-clean until hovered red).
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
