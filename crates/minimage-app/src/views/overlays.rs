use iced::widget::{
    button, column, container, image as iced_image, mouse_area, row, scrollable, slider, text,
    Space,
};
use iced::{Alignment, Color, ContentFit, Element, Length, Padding};

use crate::icons;
use crate::state::{DockTool, Message, MinImageApp, ModalKind, UpdateStatus};
use crate::theme;

/// Minimal Borderless Spatial Floating Header capsules (MinDesign v3.2 Option 2 — Ultra-Minimal Focus):
/// Top-left Solar Amber-Rose brand + version badge, transparent drag strip, and top-right glass controls.
pub fn view_top_chrome(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let ms = app.studio_theme();

    let version_pill = container(
        text(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(10.0)
            .font(theme::mono_medium())
            .color(ms.accent_text),
    )
    .padding([2, 7])
    .style(theme::solar_version_badge(&ms));

    let brand = mouse_area(
        row![
            icons::brand_icon(20.0),
            text("MinImage")
                .size(13.5)
                .font(theme::display_semibold())
                .color(ms.text_primary),
            version_pill,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow)
    .on_double_click(Message::ToggleMaximizeWindow);

    let home_btn: Element<'_, Message> = if app.has_image() || app.right_panel_open {
        button(
            row![
                icons::icon(icons::HOME, 13.0, ms.text_primary),
                text(lang.t("Trang chủ", "Home"))
                    .size(11.0)
                    .font(theme::ui_semibold())
                    .color(ms.text_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 9])
        .style(theme::themed_chip_button(&ms, false))
        .on_press(Message::GoHome)
        .into()
    } else {
        Space::new().width(0).into()
    };

    let left_cluster = container(
        row![brand, home_btn]
            .spacing(9)
            .align_y(Alignment::Center),
    )
    .padding([5, 11])
    .style(theme::spatial_header_pill(&ms));

    // Subtle draggable strip across the upper empty space (strictly above Dynamic Island)
    let drag_fill = mouse_area(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(14.0)),
    )
    .on_press(Message::DragWindow)
    .on_double_click(Message::ToggleMaximizeWindow);

    let update_pill: Element<'_, Message> = match &app.update_status {
        UpdateStatus::Available(info) => button(
            row![
                icons::icon(icons::ARROW_UP_CIRCLE, 13.0, ms.ok_text),
                text(format!("v{}", info.version))
                    .size(11)
                    .font(theme::mono_medium())
                    .color(ms.ok_text),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::themed_emerald_pill(&ms))
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::Downloading { progress, .. } => button(
            row![
                icons::icon(icons::DOWNLOAD, 12.5, ms.accent_text),
                text(format!("{:.0}%", progress.percent))
                    .size(11)
                    .font(theme::mono_medium())
                    .color(ms.accent_text),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::themed_chip_button(&ms, true))
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::ReadyToInstall { info, .. } => button(
            row![
                icons::icon(icons::REFRESH, 12.5, ms.ok_text),
                text(format!(
                    "{} v{}",
                    lang.t("Cập nhật", "Update"),
                    info.version
                ))
                .size(11)
                .font(theme::ui_semibold())
                .color(ms.ok_text),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::themed_emerald_pill(&ms))
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        _ => Space::new().width(0).into(),
    };

    // ThemeMode & Glass Effects live exclusively inside Settings modal
    let win_controls = container(
        row![
            update_pill,
            button(icons::icon(icons::SEARCH, 13.5, ms.text_secondary))
                .padding([5, 6])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::OpenModal(ModalKind::CommandPalette)),
            button(
                text(lang.code())
                    .size(10.5)
                    .font(theme::mono_medium())
                    .color(ms.text_secondary)
            )
            .padding([4, 6])
            .style(theme::themed_ghost_button(&ms, false))
            .on_press(Message::ToggleLanguage),
            button(icons::icon(icons::SETTINGS, 14.0, ms.text_secondary))
                .padding([5, 6])
                .style(theme::themed_ghost_button(&ms, app.modal == Some(ModalKind::Settings)))
                .on_press(Message::OpenModal(ModalKind::Settings)),
            container(Space::new())
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(15.0))
                .style(theme::themed_divider(&ms)),
            button(icons::icon(icons::WIN_MIN, 12.5, ms.text_primary))
                .padding([5, 7])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::MinimizeWindow),
            button(icons::icon(icons::WIN_MAX, 12.0, ms.text_primary))
                .padding([5, 7])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::ToggleMaximizeWindow),
            button(icons::icon(icons::WIN_CLOSE, 12.5, ms.text_primary))
                .padding([5, 7])
                .style(theme::themed_window_close_button(&ms))
                .on_press(Message::CloseWindowRequested),
        ]
        .spacing(3)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(theme::spatial_header_pill(&ms));

    container(
        row![left_cluster, drag_fill, win_controls]
            .spacing(8)
            .align_y(Alignment::Start)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding {
        top: 10.0,
        right: 12.0,
        bottom: 0.0,
        left: 14.0,
    })
    .into()
}

/// Option 2 (Ultra-Minimal Focus) Top Centered Dynamic Island (`focus_dynamic_island` / `focus_island_style`):
/// Displays active image filename, resolution (`px`), zoom percentage (`JetBrains Mono`), decode telemetry,
/// and unobtrusive quick toggles for EXIF Info Card, Split Curtain, and ONNX AI Upscale.
pub fn view_dynamic_island(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if app.modal.is_some() {
        return None;
    }
    if !app.has_image() && !app.batch_busy && !app.ai_busy && !app.is_decoding {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let ms = app.studio_theme();
    let show_toggle_labels = m.win_w >= 1040.0;
    let show_perf_telemetry = m.win_w >= 1180.0;

    let content: Element<'_, Message> = if app.ai_busy {
        let pct = app
            .ai_progress
            .as_ref()
            .map(|p| format!("{:.0}%", p.percent))
            .unwrap_or_else(|| "...".to_string());
        let provider = if app.ai_provider_badge.is_empty() {
            "ONNX"
        } else {
            &app.ai_provider_badge
        };
        row![
            icons::icon(icons::SPARKLES, 14.0, ms.accent_text),
            text(format!(
                "{} · {} · {}",
                lang.t("AI Offline", "Offline AI"),
                pct,
                provider
            ))
            .size(11.5)
            .font(theme::mono_medium())
            .color(ms.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else if app.batch_busy {
        row![
            icons::icon(icons::LAYERS_BATCH, 14.0, ms.ok_text),
            text(format!(
                "{} {}/{} · Rayon",
                lang.t("Nén hàng loạt", "Batch"),
                app.batch_done_count,
                app.batch_total_count
            ))
            .size(11.5)
            .font(theme::mono_medium())
            .color(ms.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else if let Some((_, frame)) = &app.base_frame {
        let fname = frame
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| lang.t("ẢNH", "IMAGE"));
        let max_chars = if m.win_w >= 1180.0 { 20 } else { 14 };
        let short_name: String = if fname.chars().count() > max_chars {
            let s: String = fname.chars().take(max_chars - 1).collect();
            format!("{s}…")
        } else {
            fname.to_string()
        };

        let engine_badge = if let Some(gpu) = &app.gpu_info {
            if gpu.available {
                if app.ai_provider_badge.contains("DirectML") {
                    "DirectML"
                } else {
                    "DX12"
                }
            } else {
                "CPU"
            }
        } else {
            "DX12"
        };

        let zoom_pct = app.camera.zoom_percent();

        let mut parts = row![
            text(short_name)
                .size(11.5)
                .font(theme::mono_medium())
                .color(ms.text_primary),
            text("·").size(11.5).color(ms.text_muted),
            text(format!("{}×{} px", frame.width, frame.height))
                .size(11.5)
                .font(theme::mono_medium())
                .color(ms.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if show_perf_telemetry {
            parts = parts
                .push(text("·").size(11.5).color(ms.text_muted))
                .push(
                    text(format!("{:.1} ms · {}", frame.decode_ms, engine_badge))
                        .size(11.0)
                        .font(theme::mono_medium())
                        .color(ms.text_muted),
                );
        }

        parts = parts
            .push(text("·").size(11.5).color(ms.text_muted))
            .push(
                button(
                    text(format!("{zoom_pct}%"))
                        .size(11.5)
                        .font(theme::mono_medium())
                        .color(ms.accent_text),
                )
                .padding([2, 6])
                .style(theme::island_toggle_pill(&ms, false))
                .on_press(Message::CycleFitMode),
            );

        if app.is_decoding {
            parts = parts.push(
                container(
                    text(lang.t("Đang tải", "Loading"))
                        .size(9.5)
                        .font(theme::mono_medium()),
                )
                .padding([2, 6])
                .style(minstudio_ui::theme::badge_pill_style(
                    ms.accent_soft,
                    ms.accent_border,
                    ms.accent_text,
                )),
            );
        }

        if app.metadata.as_ref().is_some_and(|md| md.has_gps) {
            parts = parts.push(
                container(text("GPS").size(9.5).font(theme::mono_medium()))
                    .padding([2, 6])
                    .style(minstudio_ui::theme::badge_pill_style(
                        ms.warn_bg,
                        ms.warn,
                        ms.warn_text,
                    )),
            );
        }

        if app.is_raw_stage2_pending {
            parts = parts.push(
                container(text("RAW+").size(9.5).font(theme::mono_medium()))
                    .padding([2, 6])
                    .style(minstudio_ui::theme::badge_pill_style(
                        ms.accent_soft,
                        ms.accent_border,
                        ms.accent_text,
                    )),
            );
        }

        // Unobtrusive Option 2 Quick Toggles: EXIF Info Card · Split Curtain · ONNX AI Upscale
        let exif_active = app.right_panel_open && app.active_tool == DockTool::Viewer;
        let split_active = app.split_active;
        let upscale_active =
            (app.right_panel_open && app.active_tool == DockTool::AiSharpen) || app.ai_busy;

        let make_toggle = |svg: &'static str, label: &'static str, active: bool, msg: Message| {
            let fg = if active {
                ms.accent_text
            } else {
                ms.text_secondary
            };
            let inner: Element<'_, Message> = if show_toggle_labels {
                row![
                    icons::icon(svg, 12.5, fg),
                    text(label).size(10.5).font(theme::ui_semibold()).color(fg),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
            } else {
                icons::icon(svg, 13.0, fg).into()
            };
            button(inner)
                .padding([3, if show_toggle_labels { 7 } else { 5 }])
                .style(theme::island_toggle_pill(&ms, active))
                .on_press(msg)
        };

        parts = parts
            .push(
                container(Space::new())
                    .width(Length::Fixed(1.0))
                    .height(Length::Fixed(15.0))
                    .style(theme::themed_divider(&ms)),
            )
            .push(make_toggle(
                icons::INFO,
                "EXIF",
                exif_active,
                Message::SelectDockTool(DockTool::Viewer),
            ))
            .push(make_toggle(
                icons::SPLIT_COMPARE,
                lang.t("So sánh", "Split"),
                split_active,
                Message::ToggleSplitCompare,
            ))
            .push(make_toggle(
                icons::PRISM_SHARPEN,
                lang.t("AI Nét", "AI SR"),
                upscale_active,
                Message::SelectDockTool(DockTool::AiSharpen),
            ));

        parts.into()
    } else if app.is_decoding {
        row![
            icons::icon(icons::PHOTO_VIEWER, 14.0, ms.accent_text),
            text(lang.t("Đang giải mã ảnh...", "Decoding image..."))
                .size(11.5)
                .font(theme::mono_medium())
                .color(ms.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        Space::new().into()
    };

    let island = minstudio_ui::focus_dynamic_island(
        ms,
        mouse_area(content).on_press(Message::ClosePopovers),
    );

    Some(
        container(island)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .padding(Padding {
                top: m.island_y,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}

/// Option 2 (Ultra-Minimal Focus) Slim Left Hover-Expand Pill Dock powered by
/// `FloatingDockState::compact_minimal()` (`60px` collapsed -> `208px` dense high-frost on hover/pin)
/// with Solar Amber-Rose active orb matching `minimage_02_minimal.png`.
pub fn view_crystal_dock(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if app.modal.is_some() {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let ms = app.studio_theme();
    let expand_ratio = app.dock_state.expand_progress();
    let show_labels = app.dock_state.width >= 118.0;

    let items: &[(DockTool, &'static str, &'static str, &'static str)] = &[
        (
            DockTool::Viewer,
            icons::PHOTO_VIEWER,
            lang.t("Trình xem & EXIF", "Viewer & EXIF"),
            lang.t("Histogram · DX12", "Histogram · DX12"),
        ),
        (
            DockTool::AiCutout,
            icons::SPARKLES,
            lang.t("AI Tách nền", "AI Cutout"),
            lang.t("ONNX DirectML", "Offline ONNX Matte"),
        ),
        (
            DockTool::AiSharpen,
            icons::PRISM_SHARPEN,
            lang.t("AI Upscale", "AI Upscale"),
            lang.t("Siêu phân giải SR", "ONNX Super-Res"),
        ),
        (
            DockTool::BatchLab,
            icons::LAYERS_BATCH,
            lang.t("Nén hàng loạt", "Batch Lab"),
            lang.t("WebP · AVIF · Rayon", "Multi-core Encoder"),
        ),
        (
            DockTool::PrivacyShield,
            icons::SHIELD_PRIVACY,
            lang.t("Lá chắn EXIF", "Privacy Shield"),
            lang.t("Xóa GPS Lossless", "Lossless GPS Scrub"),
        ),
    ];

    let dock_box: Element<'_, Message> = if show_labels {
        let mut col = column![].spacing(6).align_x(Alignment::Start);
        for &(tool, svg_data, title, sub) in items {
            let active = if app.right_panel_open {
                app.active_tool == tool
            } else {
                tool == DockTool::Viewer
            };
            let icon_color = if active { Color::WHITE } else { ms.text_primary };
            let title_color = if active {
                ms.accent_text
            } else {
                ms.text_primary
            };

            let icon_circle = container(icons::icon(svg_data, 17.5, icon_color))
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_t: &iced::Theme| {
                    if active {
                        let grad = iced::gradient::Linear::new(iced::Radians(2.356))
                            .add_stop(0.0, theme::SOLAR_AMBER)
                            .add_stop(0.55, theme::SOLAR_ROSE)
                            .add_stop(1.0, theme::SOLAR_CORAL);
                        container::Style {
                            background: Some(iced::Background::Gradient(iced::Gradient::Linear(
                                grad,
                            ))),
                            border: iced::Border {
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.55),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            shadow: iced::Shadow {
                                color: Color::from_rgba(
                                    theme::SOLAR_ROSE.r,
                                    theme::SOLAR_ROSE.g,
                                    theme::SOLAR_ROSE.b,
                                    0.38,
                                ),
                                offset: iced::Vector::new(0.0, 3.0),
                                blur_radius: 12.0,
                            },
                            ..Default::default()
                        }
                    } else {
                        container::Style {
                            background: Some(iced::Background::Color(ms.surface_subtle)),
                            border: iced::Border {
                                color: ms.border_hairline,
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        }
                    }
                });

            let btn = button(
                row![
                    icon_circle,
                    column![
                        text(title)
                            .size(12.2)
                            .font(theme::ui_semibold())
                            .color(title_color),
                        text(sub).size(9.8).color(ms.text_secondary),
                    ]
                    .spacing(1),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 7])
            .style(minstudio_ui::theme::dock_item_style(ms, active))
            .on_press(Message::SelectDockTool(tool));

            col = col.push(btn);
        }

        // Pin / Unpin toggle footer inside expanded dock
        col = col.push(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(theme::themed_divider(&ms)),
        );
        col = col.push(
            button(
                row![
                    icons::icon(
                        icons::PIN,
                        12.5,
                        if app.dock_state.pinned {
                            ms.accent_text
                        } else {
                            ms.text_secondary
                        }
                    ),
                    text(if app.dock_state.pinned {
                        lang.t("Bỏ ghim thanh công cụ", "Unpin Dock")
                    } else {
                        lang.t("Ghim mở rộng Dock", "Pin Expanded Dock")
                    })
                    .size(10.8)
                    .font(theme::ui_semibold())
                    .color(if app.dock_state.pinned {
                        ms.accent_text
                    } else {
                        ms.text_secondary
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 10])
            .style(theme::themed_ghost_button(&ms, app.dock_state.pinned))
            .on_press(Message::ToggleDockPin),
        );

        container(col)
            .width(Length::Fixed(app.dock_state.width))
            .padding([12, 9])
            .style(theme::focus_left_dock_style(&ms, expand_ratio))
            .into()
    } else {
        let mut col = column![].spacing(8).align_x(Alignment::Center);
        for &(tool, svg_data, _title, _sub) in items {
            let active = if app.right_panel_open {
                app.active_tool == tool
            } else {
                tool == DockTool::Viewer
            };
            let icon_color = if active {
                Color::WHITE
            } else {
                ms.text_secondary
            };
            let btn = button(
                container(icons::icon(svg_data, 19.5, icon_color))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fixed(42.0))
            .height(Length::Fixed(42.0))
            .padding(0)
            .style(theme::solar_dock_orb_button(&ms, active))
            .on_press(Message::SelectDockTool(tool));

            col = col.push(btn);
        }

        container(col)
            .width(Length::Fixed(app.dock_state.width))
            .padding([12, 0])
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::focus_left_dock_style(&ms, expand_ratio))
            .into()
    };

    let interactive_dock = mouse_area(dock_box)
        .on_enter(Message::DockHover(true))
        .on_exit(Message::DockHover(false))
        .on_press(Message::ClosePopovers);

    Some(
        container(interactive_dock)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: m.dock_x,
            })
            .into(),
    )
}

/// Live VisionOS v3.2 Glass Settings Popover (5 ThemeModes, 3 presets, Backdrop Frost,
/// Expanded Menu Frost, Windows 11 Acrylic vs ClearGlass 0-Blur toggle).
#[allow(dead_code)]
pub fn view_glass_popover(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.show_glass_popover || app.modal.is_some() {
        return None;
    }

    let lang = app.prefs.lang;
    let ms = app.studio_theme();

    let mut mode_row = row![].spacing(4).align_y(Alignment::Center);
    for mode in minstudio_ui::ThemeMode::ALL {
        let active = app.theme_mode == mode;
        mode_row = mode_row.push(
            button(
                text(mode.short_label())
                    .size(10.5)
                    .font(theme::mono_medium())
                    .color(if active {
                        ms.accent_text
                    } else {
                        ms.text_secondary
                    }),
            )
            .padding([5, 7])
            .style(theme::themed_chip_button(&ms, active))
            .on_press(Message::SetThemeMode(mode)),
        );
    }

    let presets = [
        (
            minstudio_ui::GlassSettings::clear(),
            lang.t("Siêu trong", "Ultra Clear"),
        ),
        (
            minstudio_ui::GlassSettings::balanced(),
            lang.t("Cân bằng", "Balanced"),
        ),
        (
            minstudio_ui::GlassSettings::frosted(),
            lang.t("Mờ sâu", "Deep Frosted"),
        ),
    ];
    let mut preset_row = row![].spacing(6).align_y(Alignment::Center);
    for (preset, label) in presets {
        let active = app.glass.blur_mode == preset.blur_mode
            && (app.glass.backdrop_frost - preset.backdrop_frost).abs() < 0.03;
        preset_row = preset_row.push(
            button(
                container(
                    text(label)
                        .size(11.0)
                        .font(theme::ui_semibold())
                        .color(if active {
                            ms.accent_text
                        } else {
                            ms.text_secondary
                        }),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(theme::themed_chip_button(&ms, active))
            .on_press(Message::ApplyGlassSettings(preset)),
        );
    }

    let backdrop_pct = (app.glass.backdrop_frost * 100.0).round() as u32;
    let menu_pct = (app.glass.menu_expanded_frost * 100.0).round() as u32;
    let is_clear = matches!(app.glass.blur_mode, minstudio_ui::BackdropBlurMode::ClearGlass);

    let status_label = app.backdrop_status.label();

    let card = mouse_area(
        container(
            column![
                row![
                    text(lang.t("Chỉnh kính VisionOS", "VisionOS Glass Studio"))
                        .size(13.5)
                        .font(theme::ui_semibold())
                        .color(ms.text_primary),
                    Space::new().width(Length::Fill),
                    container(
                        text(status_label)
                            .size(10.0)
                            .font(theme::mono_medium())
                            .color(ms.ok_text),
                    )
                    .padding([2, 8])
                    .style(minstudio_ui::theme::badge_pill_style(
                        ms.ok_bg,
                        ms.ok,
                        ms.ok_text,
                    )),
                    button(icons::icon(icons::WIN_CLOSE, 11.5, ms.text_secondary))
                        .padding([4, 6])
                        .style(theme::themed_ghost_button(&ms, false))
                        .on_press(Message::ToggleGlassPopover),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(lang.t("CHẾ ĐỘ GIAO DIỆN (5 MODES)", "THEME MODE (5 MODES)"))
                    .size(9.5)
                    .font(theme::mono_medium())
                    .color(ms.text_muted),
                mode_row,
                text(lang.t("CẤU HÌNH KÍNH NHANH", "GLASS PRESETS"))
                    .size(9.5)
                    .font(theme::mono_medium())
                    .color(ms.text_muted),
                preset_row,
                row![
                    text(lang.t("Độ mờ nền xuyên thấu", "Backdrop Frost"))
                        .size(11.5)
                        .color(ms.text_primary),
                    Space::new().width(Length::Fill),
                    text(format!("{backdrop_pct}%"))
                        .size(11.0)
                        .font(theme::mono_medium())
                        .color(ms.accent_text),
                ]
                .align_y(Alignment::Center),
                slider(0.0_f32..=1.0_f32, app.glass.backdrop_frost, Message::SetBackdropFrost)
                    .step(0.01_f32)
                    .style(theme::themed_slider(&ms)),
                row![
                    text(lang.t("Độ mờ menu mở rộng", "Expanded Menu Frost"))
                        .size(11.5)
                        .color(ms.text_primary),
                    Space::new().width(Length::Fill),
                    text(format!("{menu_pct}%"))
                        .size(11.0)
                        .font(theme::mono_medium())
                        .color(ms.ok_text),
                ]
                .align_y(Alignment::Center),
                slider(0.65_f32..=0.98_f32, app.glass.menu_expanded_frost, Message::SetMenuFrost)
                    .step(0.01_f32)
                    .style(theme::themed_slider(&ms)),
                row![
                    button(
                        container(
                            text("Win11 Acrylic")
                                .size(11.0)
                                .font(theme::ui_semibold())
                                .color(if !is_clear {
                                    ms.accent_text
                                } else {
                                    ms.text_secondary
                                }),
                        )
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(theme::themed_chip_button(&ms, !is_clear))
                    .on_press(Message::SetBackdropBlurMode(
                        minstudio_ui::BackdropBlurMode::Win11Acrylic,
                    )),
                    button(
                        container(
                            text("ClearGlass (0-Blur)")
                                .size(11.0)
                                .font(theme::ui_semibold())
                                .color(if is_clear {
                                    ms.accent_text
                                } else {
                                    ms.text_secondary
                                }),
                        )
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(theme::themed_chip_button(&ms, is_clear))
                    .on_press(Message::SetBackdropBlurMode(
                        minstudio_ui::BackdropBlurMode::ClearGlass,
                    )),
                ]
                .spacing(6),
                text(lang.t(
                    "Ảnh đang xem luôn giữ 100% độ trung thực màu sắc (không bị xuyên nền).",
                    "Active photos always remain 100% opaque for darkroom color accuracy."
                ))
                .size(10.0)
                .color(ms.text_muted),
            ]
            .spacing(8),
        )
        .width(Length::Fixed(332.0))
        .padding(14)
        .style(theme::glass_popover_card(&ms)),
    );

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .padding(Padding {
                top: 54.0,
                right: 16.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}

/// Option 2 (Ultra-Minimal Focus) Featherlight Bottom Floating Action Dock (`bottom_action_dock`):
/// `Fit · 100%` | Split Curtain | Emerald `Copy Clean` | `AI` | `Filmstrip` | `•••`
pub fn view_bottom_capsule(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() || app.modal.is_some() {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let ms = app.studio_theme();
    let wide = m.win_w >= 860.0;

    let zoom_pct = app.camera.zoom_percent();
    let zoom_str = if !app.camera.is_at_fit_or_cover() {
        if zoom_pct == 100 {
            "1:1 · 100%".to_string()
        } else {
            format!("Zoom · {zoom_pct}%")
        }
    } else if app.camera.full_bleed_cover {
        format!("{} · {zoom_pct}%", lang.t("Phủ", "Fill"))
    } else {
        format!("{} · {zoom_pct}%", lang.t("Vừa", "Fit"))
    };

    let divider = || {
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(18.0))
            .style(theme::themed_divider(&ms))
    };

    let has_neighbors = app.folder_entries.len() > 1;
    let ai_panel_active = app.right_panel_open
        && matches!(app.active_tool, DockTool::AiCutout | DockTool::AiSharpen);

    let mut capsule_row = row![].spacing(6).align_y(Alignment::Center);

    if has_neighbors {
        capsule_row = capsule_row.push(
            button(icons::icon(icons::CHEVRON_LEFT, 15.0, ms.text_secondary))
                .padding([6, 6])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::StepPhoto(-1)),
        );
    }

    capsule_row = capsule_row
        .push(
            button(
                text(zoom_str)
                    .size(12.0)
                    .font(theme::mono_medium())
                    .color(ms.text_primary),
            )
            .padding([5, 10])
            .style(theme::themed_ghost_button(&ms, false))
            .on_press(Message::CycleFitMode),
        )
        .push(divider())
        .push(
            button(
                row![
                    icons::icon(
                        icons::SPLIT_COMPARE,
                        14.5,
                        if app.split_active {
                            ms.accent_text
                        } else {
                            ms.text_secondary
                        },
                    ),
                    text(lang.t("So sánh", "Split"))
                        .size(11.5)
                        .font(theme::ui_semibold())
                        .color(if app.split_active {
                            ms.accent_text
                        } else {
                            ms.text_primary
                        }),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .style(theme::themed_chip_button(&ms, app.split_active))
            .on_press(Message::ToggleSplitCompare),
        )
        .push(
            button(
                row![
                    icons::icon(
                        icons::COPY_CLEAN,
                        14.0,
                        if ms.is_dark {
                            Color::from_rgb(0.86, 1.0, 0.94)
                        } else {
                            ms.ok_text
                        }
                    ),
                    text(lang.t("Copy Sạch", "Copy Clean"))
                        .size(11.8)
                        .font(theme::ui_semibold())
                        .color(if ms.is_dark {
                            Color::from_rgb(0.92, 1.0, 0.96)
                        } else {
                            ms.ok_text
                        }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 12])
            .style(theme::themed_emerald_pill(&ms))
            .on_press(Message::CopyCleanToClipboard),
        )
        .push(
            button(
                row![
                    icons::icon(
                        icons::SPARKLES,
                        14.0,
                        if ai_panel_active {
                            ms.accent_text
                        } else {
                            ms.text_secondary
                        }
                    ),
                    text("AI")
                        .size(11.5)
                        .font(theme::ui_semibold())
                        .color(if ai_panel_active {
                            ms.accent_text
                        } else {
                            ms.text_primary
                        }),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([5, 9])
            .style(theme::themed_chip_button(&ms, ai_panel_active))
            .on_press(Message::SelectDockTool(DockTool::AiCutout)),
        );

    let filmstrip_inner: Element<'_, Message> = if wide {
        row![
            icons::icon(
                icons::FILMSTRIP,
                14.0,
                if app.show_filmstrip {
                    ms.accent_text
                } else {
                    ms.text_secondary
                },
            ),
            text(lang.t("Phim", "Filmstrip"))
                .size(11.5)
                .font(theme::ui_semibold())
                .color(if app.show_filmstrip {
                    ms.accent_text
                } else {
                    ms.text_primary
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        icons::icon(
            icons::FILMSTRIP,
            15.0,
            if app.show_filmstrip {
                ms.accent_text
            } else {
                ms.text_secondary
            },
        )
        .into()
    };

    capsule_row = capsule_row
        .push(
            button(filmstrip_inner)
                .padding([5, if wide { 10 } else { 8 }])
                .style(theme::themed_chip_button(&ms, app.show_filmstrip))
                .on_press(Message::ToggleFilmstrip),
        )
        .push(
            button(icons::icon(
                icons::MORE_DOTS,
                15.5,
                if app.show_more_popover {
                    ms.accent_text
                } else {
                    ms.text_secondary
                },
            ))
            .padding([6, 8])
            .style(theme::themed_ghost_button(&ms, app.show_more_popover))
            .on_press(Message::ToggleMorePopover),
        );

    if has_neighbors {
        capsule_row = capsule_row.push(
            button(icons::icon(icons::CHEVRON_RIGHT, 15.0, ms.text_secondary))
                .padding([6, 6])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::StepPhoto(1)),
        );
    }

    let dock = minstudio_ui::bottom_action_dock(
        ms,
        mouse_area(capsule_row).on_press(Message::ClosePopovers),
    );

    Some(
        container(dock)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: m.capsule_bottom,
                left: 0.0,
            })
            .into(),
    )
}

/// Floating Before / After badges shown while Split Compare curtain is active.
pub fn view_split_badges(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() || !app.split_active || app.modal.is_some() {
        return None;
    }

    let lang = app.prefs.lang;
    let m = app.layout_metrics();
    let before_label = lang.t("Trước (Gốc)", "Before");
    let after_label = app
        .after_label
        .as_deref()
        .unwrap_or_else(|| lang.t("Sau", "After"));

    let left_pad = m.dock_x + m.dock_w + 18.0;
    let right_pad = if app.right_panel_open {
        m.right_w + m.right_margin + 18.0
    } else {
        24.0
    };

    let make_pill = |label: &str, tint: Color| {
        container(
            text(label.to_string())
                .size(11)
                .font(theme::mono_medium())
                .color(Color::WHITE),
        )
        .padding([4, 10])
        .style(theme::badge_pill(
            tint,
            Color::from_rgba(1.0, 1.0, 1.0, 0.28),
            Color::WHITE,
        ))
    };

    let bar = row![
        make_pill(before_label, Color::from_rgba(0.06, 0.09, 0.14, 0.76)),
        Space::new().width(Length::Fill),
        make_pill(after_label, Color::from_rgba(0.14, 0.44, 0.36, 0.78)),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    Some(
        container(bar)
            .width(Length::Fill)
            .padding(Padding {
                top: m.island_y + m.island_h + 14.0,
                right: right_pad,
                bottom: 0.0,
                left: left_pad,
            })
            .into(),
    )
}

/// Compact quick-actions popover anchored directly above the bottom capsule `•••` button.
pub fn view_more_popover(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.show_more_popover || !app.has_image() || app.modal.is_some() {
        return None;
    }

    let lang = app.prefs.lang;
    let m = app.layout_metrics();
    let ms = app.studio_theme();

    let action_btn = |svg: &'static str, label: &'static str, msg: Message| {
        button(
            row![
                icons::icon(svg, 14.0, ms.text_secondary),
                text(label).size(12.2).color(ms.text_primary),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(theme::themed_ghost_button(&ms, false))
        .on_press(msg)
    };

    let card = mouse_area(
        container(
            column![
                action_btn(icons::PHOTO_VIEWER, lang.t("Mở ảnh khác (Ctrl+O)", "Open Photo (Ctrl+O)"), Message::PickImageDialog),
                action_btn(icons::FOLDER_OPEN, lang.t("Mở thư mục (Ctrl+Shift+O)", "Open Folder (Ctrl+Shift+O)"), Message::PickFolderDialog),
                action_btn(icons::DOWNLOAD, lang.t("Lưu PNG sạch (0 EXIF)", "Save Clean PNG (0 EXIF)"), Message::SaveCleanPngDialog),
                action_btn(icons::SEARCH, lang.t("Tỉ lệ thực 100% (Ctrl+1)", "Actual Pixels 100% (Ctrl+1)"), Message::ZoomActual100),
                action_btn(icons::ROTATE_CW, lang.t("Xoay 90° phải (R)", "Rotate 90° CW (R)"), Message::RotateCw),
                action_btn(icons::FLIP_H, lang.t("Lật ngang", "Flip Horizontal"), Message::FlipHorizontal),
                action_btn(icons::WIN_MAX, lang.t("Toàn màn hình (F)", "Fullscreen (F)"), Message::ToggleFullscreen),
                action_btn(icons::SLIDERS, lang.t("Ẩn / Hiện bảng bên (I)", "Toggle EXIF / Inspector (I)"), Message::ToggleRightPanel),
                action_btn(icons::EXTERNAL_LINK, lang.t("Mở vị trí trong Explorer", "Reveal in Explorer"), Message::RevealInExplorer),
                action_btn(icons::TRASH, lang.t("Đưa vào Thùng rác (Del)", "Move to Recycle Bin (Del)"), Message::RequestDeleteCurrent),
            ]
            .spacing(2),
        )
        .width(Length::Fixed(248.0))
        .padding(8)
        .style(theme::themed_popover(&ms)),
    );

    let bottom_pad = if app.show_filmstrip && !app.folder_entries.is_empty() {
        m.strip_bottom + m.strip_h + 10.0
    } else {
        m.capsule_bottom + m.capsule_h + 12.0
    };

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: bottom_pad,
                left: 190.0,
            })
            .into(),
    )
}

/// Collapsible SQLite-cached folder Filmstrip floating gracefully above the bottom capsule.
pub fn view_filmstrip(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() || !app.show_filmstrip || app.folder_entries.is_empty() || app.modal.is_some()
    {
        return None;
    }

    let m = app.layout_metrics();
    let total = app.folder_entries.len();
    let window_start = app.folder_index.saturating_sub(18);
    let window_end = (window_start + 36).min(total);

    let mut strip_row = row![].spacing(8).align_y(Alignment::Center);
    for (idx, entry) in app.folder_entries[window_start..window_end].iter().enumerate() {
        let abs_idx = window_start + idx;
        let is_active = abs_idx == app.folder_index;

        let inner: Element<'_, Message> = if let Some(handle) = app.thumb_handles.get(&entry.path) {
            iced_image::Image::new(handle.clone())
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            container(
                text(&entry.extension)
                    .size(10)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_MUTED),
            )
            .width(Length::Fixed(64.0))
            .height(Length::Fixed(52.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
        };

        let thumb_btn = button(
            container(inner)
                .padding(2)
                .style(theme::filmstrip_thumb_frame(is_active)),
        )
        .padding(0)
        .style(theme::ghost_button(false))
        .on_press(Message::OpenPath(entry.path.clone()));

        strip_row = strip_row.push(thumb_btn);
    }

    let strip = container(
        scrollable(strip_row)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .style(theme::glass_scrollable),
    )
    .width(Length::Fixed(m.strip_w))
    .height(Length::Fixed(m.strip_h))
    .padding([10, 14])
    .align_y(Alignment::Center)
    .style(theme::glass_overlay_slot);

    Some(
        container(strip)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: m.strip_bottom,
                left: 0.0,
            })
            .into(),
    )
}

/// Floating subtle toast banner in upper-center below Dynamic Island.
pub fn view_toast(app: &MinImageApp) -> Option<Element<'_, Message>> {
    let toast = app.toast.as_ref()?;
    let ms = app.studio_theme();
    let accent = if toast.is_error {
        ms.danger_text
    } else {
        ms.ok_text
    };

    let pill = button(
        container(
            row![
                icons::icon(
                    if toast.is_error {
                        icons::WIN_CLOSE
                    } else {
                        icons::CHECK
                    },
                    13.0,
                    accent
                ),
                text(&toast.message).size(12).color(ms.text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .style(theme::themed_popover(&ms)),
    )
    .padding(0)
    .style(theme::themed_ghost_button(&ms, false))
    .on_press(Message::DismissToast);

    Some(
        container(pill)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .padding(Padding {
                top: 64.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}
