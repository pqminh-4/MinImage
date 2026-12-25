use iced::widget::{
    button, column, container, image as iced_image, mouse_area, row, scrollable, text, Space,
};
use iced::{Alignment, Color, ContentFit, Element, Length, Padding};

use crate::icons;
use crate::state::{DockTool, Message, MinImageApp, ModalKind, UpdateStatus};
use crate::theme;

/// Minimal floating top-left MinLogo v2.0 mark, draggable top chrome, and top-right window controls.
pub fn view_top_chrome(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let brand = mouse_area(
        row![
            icons::brand_icon(20.0),
            text("MinImage")
                .size(13.5)
                .font(theme::display_semibold())
                .color(p.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragWindow)
    .on_double_click(Message::ToggleMaximizeWindow);

    let home_btn: Element<'_, Message> = if app.has_image() || app.right_panel_open {
        button(
            row![
                icons::icon(icons::HOME, 13.0, p.text_primary),
                text(lang.t("Trang chủ", "Home"))
                    .size(11.5)
                    .font(theme::ui_semibold())
                    .color(p.text_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::glass_chip_button(false))
        .on_press(Message::GoHome)
        .into()
    } else {
        Space::new().width(0).into()
    };

    let left_cluster = row![brand, home_btn]
        .spacing(10)
        .align_y(Alignment::Center);

    let drag_fill = mouse_area(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(14.0)),
    )
    .on_press(Message::DragWindow)
    .on_double_click(Message::ToggleMaximizeWindow);

    let update_fg = if p.is_light {
        Color::WHITE
    } else {
        Color::from_rgb8(0xEC, 0xFD, 0xF5)
    };

    let update_pill: Element<'_, Message> = match &app.update_status {
        UpdateStatus::Available(info) => button(
            row![
                icons::icon(icons::ARROW_UP_CIRCLE, 13.0, update_fg),
                text(format!("v{}", info.version))
                    .size(11)
                    .font(theme::mono_medium())
                    .color(update_fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::emerald_glass_pill)
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::Downloading { progress, .. } => button(
            row![
                icons::icon(icons::DOWNLOAD, 12.5, p.sapphire),
                text(format!("{:.0}%", progress.percent))
                    .size(11)
                    .font(theme::mono_medium())
                    .color(p.text_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::glass_chip_button(true))
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::ReadyToInstall { info, .. } => button(
            row![
                icons::icon(icons::REFRESH, 12.5, update_fg),
                text(format!(
                    "{} v{}",
                    lang.t("Cập nhật", "Update"),
                    info.version
                ))
                .size(11)
                .font(theme::ui_semibold())
                .color(update_fg),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::emerald_glass_pill)
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        _ => Space::new().width(0).into(),
    };

    let theme_icon = if p.is_light { icons::MOON } else { icons::SUN };

    let win_controls = row![
        update_pill,
        button(icons::icon(icons::SEARCH, 14.0, p.text_secondary))
            .padding([5, 7])
            .style(theme::ghost_button(false))
            .on_press(Message::OpenModal(ModalKind::CommandPalette)),
        button(icons::icon(theme_icon, 14.0, p.amber))
            .padding([5, 7])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleThemeMode),
        button(
            text(lang.code())
                .size(11)
                .font(theme::mono_medium())
                .color(p.text_secondary)
        )
        .padding([4, 7])
        .style(theme::ghost_button(false))
        .on_press(Message::ToggleLanguage),
        button(icons::icon(icons::SETTINGS, 14.5, p.text_secondary))
            .padding([5, 7])
            .style(theme::ghost_button(app.modal == Some(ModalKind::Settings)))
            .on_press(Message::OpenModal(ModalKind::Settings)),
        Space::new().width(6),
        button(icons::icon(icons::WIN_MIN, 13.0, p.text_primary))
            .padding([6, 9])
            .style(theme::ghost_button(false))
            .on_press(Message::MinimizeWindow),
        button(icons::icon(icons::WIN_MAX, 12.5, p.text_primary))
            .padding([6, 9])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleMaximizeWindow),
        button(icons::icon(icons::WIN_CLOSE, 13.0, p.text_primary))
            .padding([6, 9])
            .style(theme::window_close_button)
            .on_press(Message::CloseWindowRequested),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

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
        left: 16.0,
    })
    .into()
}

/// Top-Center Telemetry Pill (`FILENAME · 4.8 ms · 120 FPS · DX12`) aligned pixel-for-pixel
/// over `glass_regions[0]`.
pub fn view_dynamic_island(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() && !app.batch_busy && !app.ai_busy && !app.is_decoding {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let content: Element<'_, Message> = if app.ai_busy {
        let pct = app
            .ai_progress
            .as_ref()
            .map(|pr| format!("{:.0}%", pr.percent))
            .unwrap_or_else(|| "...".to_string());
        let provider = if app.ai_provider_badge.is_empty() {
            "ONNX"
        } else {
            &app.ai_provider_badge
        };
        row![
            icons::icon(icons::SPARKLES, 14.0, p.plum),
            text(format!(
                "{} · {} · {}",
                lang.t("Đang xử lý AI Offline", "Running Offline AI"),
                pct,
                provider
            ))
            .size(12)
            .font(theme::mono_medium())
            .color(p.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else if app.batch_busy {
        row![
            icons::icon(icons::LAYERS_BATCH, 14.0, p.teal),
            text(format!(
                "{} {}/{} · Rayon",
                lang.t("Đang nén hàng loạt", "Batch Compressing"),
                app.batch_done_count,
                app.batch_total_count
            ))
            .size(12)
            .font(theme::mono_medium())
            .color(p.text_primary),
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
        let short_name: String = if fname.chars().count() > 22 {
            let s: String = fname.chars().take(19).collect();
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

        let mut parts = row![
            text(short_name)
                .size(12)
                .font(theme::mono_medium())
                .color(p.text_primary),
            text("·").size(12).color(p.text_muted),
            text(format!("{:.1} ms", frame.decode_ms))
                .size(12)
                .font(theme::mono_medium())
                .color(p.text_secondary),
            text("·").size(12).color(p.text_muted),
            text(format!("{} FPS", app.estimated_fps))
                .size(12)
                .font(theme::mono_medium())
                .color(p.text_secondary),
            text("·").size(12).color(p.text_muted),
            text(engine_badge)
                .size(12)
                .font(theme::mono_medium())
                .color(p.amber),
        ]
        .spacing(7)
        .align_y(Alignment::Center);

        if app.is_decoding {
            parts = parts.push(
                container(
                    text(lang.t("Đang tải...", "Loading..."))
                        .size(9.5)
                        .font(theme::mono_medium()),
                )
                .padding([2, 6])
                .style(theme::badge_pill(
                    p.sapphire.scale_alpha(0.16),
                    p.sapphire.scale_alpha(0.40),
                    p.sapphire,
                )),
            );
        }

        if app.metadata.as_ref().is_some_and(|md| md.has_gps) {
            parts = parts.push(
                container(text("GPS").size(9.5).font(theme::mono_medium()))
                    .padding([2, 6])
                    .style(theme::badge_pill(
                        p.amber.scale_alpha(0.18),
                        p.amber.scale_alpha(0.42),
                        p.amber,
                    )),
            );
        }

        if app.is_raw_stage2_pending {
            parts = parts.push(
                container(text("RAW+").size(9.5).font(theme::mono_medium()))
                    .padding([2, 6])
                    .style(theme::badge_pill(
                        p.plum.scale_alpha(0.18),
                        p.plum.scale_alpha(0.42),
                        p.plum,
                    )),
            );
        }

        parts.into()
    } else if app.is_decoding {
        row![
            icons::icon(icons::PHOTO_VIEWER, 14.0, p.amber),
            text(lang.t("Đang giải mã ảnh...", "Decoding image..."))
                .size(12)
                .font(theme::mono_medium())
                .color(p.text_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        Space::new().into()
    };

    let pill = container(content)
        .width(Length::Fixed(m.island_w))
        .height(Length::Fixed(m.island_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::glass_overlay_slot);

    Some(
        container(pill)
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

/// Left Detached Vertical 5-Icon Studio Tool Rail with macOS Settings semantic muted hues.
pub fn view_crystal_dock(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() && !app.right_panel_open {
        return None;
    }

    let m = app.layout_metrics();
    let p = theme::palette(app.is_light_mode());

    let items: &[(DockTool, &'static str, Color)] = &[
        (DockTool::Viewer, icons::PHOTO_VIEWER, p.amber),
        (DockTool::AiCutout, icons::SPARKLES, p.plum),
        (DockTool::AiSharpen, icons::PRISM_SHARPEN, p.sapphire),
        (DockTool::BatchLab, icons::LAYERS_BATCH, p.teal),
        (DockTool::PrivacyShield, icons::SHIELD_PRIVACY, p.emerald),
    ];

    let mut col = column![].spacing(8).align_x(Alignment::Center);
    for &(tool, svg_data, accent) in items {
        let active = if app.right_panel_open {
            app.active_tool == tool
        } else {
            tool == DockTool::Viewer
        };
        let icon_color = if active { accent } else { accent.scale_alpha(0.74) };
        let btn = button(
            container(icons::icon(svg_data, 19.0, icon_color))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(38.0))
        .padding(0)
        .style(theme::dock_icon_button(active, accent))
        .on_press(Message::SelectDockTool(tool));

        col = col.push(btn);
    }

    let dock_box = container(col)
        .width(Length::Fixed(m.dock_w))
        .height(Length::Fixed(m.dock_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::glass_overlay_slot);

    Some(
        container(dock_box)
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

/// Bottom Detached Studio Control Bar:
/// `Fit · 100%` | Split Compare | Emerald `Copy Clean` | Filmstrip | `•••`
pub fn view_bottom_capsule(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.has_image() {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let zoom_pct = app.camera.zoom_percent();
    let zoom_str = if !app.camera.is_at_fit_or_cover() {
        if zoom_pct == 100 {
            "1:1 · 100%".to_string()
        } else {
            format!("{} · {zoom_pct}%", lang.t("Zoom", "Zoom"))
        }
    } else if app.camera.full_bleed_cover {
        format!("{} · {zoom_pct}%", lang.t("Phủ", "Fill"))
    } else {
        format!("{} · {zoom_pct}%", lang.t("Vừa", "Fit"))
    };

    let divider = || {
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(20.0))
            .style(theme::capsule_divider)
    };

    let has_neighbors = app.folder_entries.len() > 1;
    let copy_fg = if p.is_light {
        Color::WHITE
    } else {
        Color::from_rgb8(0xEC, 0xFD, 0xF5)
    };

    let mut capsule_row = row![].spacing(6).align_y(Alignment::Center);

    if has_neighbors {
        capsule_row = capsule_row.push(
            button(icons::icon(icons::CHEVRON_LEFT, 15.0, p.text_secondary))
                .padding([6, 6])
                .style(theme::ghost_button(false))
                .on_press(Message::StepPhoto(-1)),
        );
    }

    capsule_row = capsule_row
        .push(
            button(
                text(zoom_str)
                    .size(12.5)
                    .font(theme::ui_semibold())
                    .color(p.text_primary),
            )
            .padding([6, 10])
            .style(theme::ghost_button(false))
            .on_press(Message::CycleFitMode),
        )
        .push(divider())
        .push(
            button(icons::icon(
                icons::SPLIT_COMPARE,
                16.0,
                if app.split_active {
                    p.amber
                } else {
                    p.text_secondary
                },
            ))
            .padding([7, 9])
            .style(theme::ghost_button(app.split_active))
            .on_press(Message::ToggleSplitCompare),
        )
        .push(
            button(
                row![
                    icons::icon(icons::COPY_CLEAN, 14.5, copy_fg),
                    text(lang.t("Copy Sạch", "Copy Clean"))
                        .size(12.5)
                        .font(theme::ui_semibold())
                        .color(copy_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 13])
            .style(theme::emerald_glass_pill)
            .on_press(Message::CopyCleanToClipboard),
        )
        .push(
            button(icons::icon(
                icons::FILMSTRIP,
                15.0,
                if app.show_filmstrip {
                    p.amber
                } else {
                    p.text_secondary
                },
            ))
            .padding([7, 8])
            .style(theme::ghost_button(app.show_filmstrip))
            .on_press(Message::ToggleFilmstrip),
        )
        .push(
            button(icons::icon(
                icons::MORE_DOTS,
                16.0,
                if app.show_more_popover {
                    p.text_primary
                } else {
                    p.text_secondary
                },
            ))
            .padding([7, 8])
            .style(theme::ghost_button(app.show_more_popover))
            .on_press(Message::ToggleMorePopover),
        );

    if has_neighbors {
        capsule_row = capsule_row.push(
            button(icons::icon(icons::CHEVRON_RIGHT, 15.0, p.text_secondary))
                .padding([6, 6])
                .style(theme::ghost_button(false))
                .on_press(Message::StepPhoto(1)),
        );
    }

    let capsule = container(capsule_row)
        .width(Length::Fixed(m.capsule_w))
        .height(Length::Fixed(m.capsule_h))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::glass_overlay_slot);

    Some(
        container(capsule)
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
            Color::from_rgba(1.0, 1.0, 1.0, 0.24),
            Color::WHITE,
        ))
    };

    let bar = row![
        make_pill(before_label, Color::from_rgba(0.10, 0.10, 0.13, 0.84)),
        Space::new().width(Length::Fill),
        make_pill(after_label, Color::from_rgba(0.12, 0.44, 0.34, 0.86)),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    Some(
        container(bar)
            .width(Length::Fill)
            .padding(Padding {
                top: m.island_y + m.island_h + 10.0,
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
    let p = theme::palette(app.is_light_mode());

    let action_btn = |svg: &'static str, label: &'static str, msg: Message| {
        button(
            row![
                icons::icon(svg, 14.0, p.text_secondary),
                text(label).size(12.5).color(p.text_primary),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(theme::ghost_button(false))
        .on_press(msg)
    };

    let card = container(
        column![
            action_btn(icons::PHOTO_VIEWER, lang.t("Mở ảnh khác (Ctrl+O)", "Open Photo (Ctrl+O)"), Message::PickImageDialog),
            action_btn(icons::FOLDER_OPEN, lang.t("Mở thư mục (Ctrl+Shift+O)", "Open Folder (Ctrl+Shift+O)"), Message::PickFolderDialog),
            action_btn(icons::DOWNLOAD, lang.t("Lưu PNG sạch (0 EXIF)", "Save Clean PNG (0 EXIF)"), Message::SaveCleanPngDialog),
            action_btn(icons::SEARCH, lang.t("Tỉ lệ thực 100% (Ctrl+1)", "Actual Pixels 100% (Ctrl+1)"), Message::ZoomActual100),
            action_btn(icons::ROTATE_CW, lang.t("Xoay 90° phải (R)", "Rotate 90° CW (R)"), Message::RotateCw),
            action_btn(icons::FLIP_H, lang.t("Lật ngang", "Flip Horizontal"), Message::FlipHorizontal),
            action_btn(icons::WIN_MAX, lang.t("Toàn màn hình (F)", "Fullscreen (F)"), Message::ToggleFullscreen),
            action_btn(icons::SLIDERS, lang.t("Ẩn / Hiện bảng bên (I)", "Toggle Side Card (I)"), Message::ToggleRightPanel),
            action_btn(icons::EXTERNAL_LINK, lang.t("Mở vị trí trong Explorer", "Reveal in Explorer"), Message::RevealInExplorer),
            action_btn(icons::TRASH, lang.t("Đưa vào Thùng rác (Del)", "Move to Recycle Bin (Del)"), Message::RequestDeleteCurrent),
        ]
        .spacing(2),
    )
    .width(Length::Fixed(242.0))
    .padding(8)
    .style(theme::floating_popover);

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
                left: 160.0,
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
    let p = theme::palette(app.is_light_mode());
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
                    .color(p.text_muted),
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

/// Floating subtle toast banner in upper-center below Telemetry Pill.
pub fn view_toast(app: &MinImageApp) -> Option<Element<'_, Message>> {
    let toast = app.toast.as_ref()?;
    let p = theme::palette(app.is_light_mode());
    let accent = if toast.is_error { p.rose } else { p.emerald };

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
                text(&toast.message).size(12).color(p.text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .style(theme::floating_popover),
    )
    .padding(0)
    .style(theme::ghost_button(false))
    .on_press(Message::DismissToast);

    Some(
        container(pill)
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .padding(Padding {
                top: 66.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}
