use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length, Padding};

use crate::i18n::Lang;
use crate::icons;
use crate::state::{DockTool, Message, MinImageApp, SettingsTab};
use crate::theme;

/// Option 2 (Ultra-Minimal Focus) Welcome Screen:
/// Composes MinDesign v3.2 `focus_column_stage` (top centered Dynamic Island) +
/// `focus_stage_frame` (`focus_hero_stage_style`) focal hero glass slab surrounded by
/// maximum open see-through VisionOS acrylic canvas.
pub fn view_welcome_card(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if app.has_image() || app.right_panel_open || app.modal.is_some() {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;
    let ms = app.studio_theme();

    let gpu_short = match &app.gpu_info {
        Some(g) if g.available => g.backend.clone(),
        Some(_) => "CPU SIMD".to_string(),
        None => "DX12".to_string(),
    };

    let gpu_badge = match &app.gpu_info {
        Some(g) if g.available => format!("{} · {}", g.backend, g.adapter_name),
        Some(_) => lang.t("CPU SIMD dự phòng", "CPU SIMD Fallback").to_string(),
        None => lang
            .t("DirectX 12 · GPU Rust gốc", "DirectX 12 · Native Rust GPU")
            .to_string(),
    };

    // Top Centered Dynamic Island for Welcome stage (`focus_dynamic_island` via `focus_column_stage`)
    let preset_label = match lang {
        Lang::Vi => app.layout_preset.label_vi(),
        Lang::En => app.layout_preset.label_en(),
    };
    let island_content = row![
        icons::icon(icons::PHOTO_VIEWER, 13.0, ms.accent_text),
        text(preset_label)
            .size(11.5)
            .font(theme::ui_semibold())
            .color(ms.text_primary),
        text("·").size(11.5).color(ms.text_muted),
        text(format!(
            "<15 ms · {gpu_short} · {}",
            lang.t("42 định dạng", "42 Formats")
        ))
        .size(11.0)
        .font(theme::mono_medium())
        .color(ms.text_secondary),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    // Focal Hero Glass Slab Header (Solar Amber-Rose identity)
    let version_pill = container(
        text(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(10.5)
            .font(theme::mono_medium())
            .color(ms.accent_text),
    )
    .padding([3, 9])
    .style(theme::solar_version_badge(&ms));

    let header = row![
        icons::brand_icon(44.0),
        column![
            row![
                text("MinImage")
                    .size(25)
                    .font(theme::display_semibold())
                    .color(ms.text_primary),
                version_pill,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            text(lang.t(
                "Trình xem RAW/HEIC/PSD <15 ms · Nén WebP/AVIF · AI Offline DirectML",
                "Sub-15ms RAW/HEIC/PSD Viewer · Rayon WebP/AVIF · Offline DirectML AI"
            ))
            .size(12.2)
            .color(ms.text_secondary),
        ]
        .spacing(3),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    // Large centered drop target + primary Solar Amber-Rose Open CTA
    let primary_actions = row![
        button(
            row![
                icons::icon(icons::PHOTO_VIEWER, 16.0, Color::WHITE),
                text(lang.t("Mở ảnh (Ctrl+O)", "Open Image (Ctrl+O)"))
                    .size(13)
                    .font(theme::ui_semibold())
                    .color(Color::WHITE),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding([10, 20])
        .style(theme::solar_primary_cta(&ms))
        .on_press(Message::PickImageDialog),
        button(
            row![
                icons::icon(icons::FOLDER_OPEN, 15.0, ms.text_primary),
                text(lang.t("Mở thư mục", "Open Folder"))
                    .size(12.2)
                    .font(theme::ui_semibold())
                    .color(ms.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
        )
        .padding([10, 14])
        .style(theme::themed_chip_button(&ms, false))
        .on_press(Message::PickFolderDialog),
        button(
            row![
                icons::icon(icons::LAYERS_BATCH, 15.0, ms.text_primary),
                text(lang.t("Nén hàng loạt", "Batch Lab"))
                    .size(12.2)
                    .font(theme::ui_semibold())
                    .color(ms.text_primary),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
        )
        .padding([10, 14])
        .style(theme::themed_chip_button(&ms, false))
        .on_press(Message::SelectDockTool(DockTool::BatchLab)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let drop_target = container(
        column![
            container(icons::icon(icons::PHOTO_VIEWER, 22.0, ms.accent_text))
                .width(Length::Fixed(44.0))
                .height(Length::Fixed(44.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(minstudio_ui::theme::badge_pill_style(
                    ms.accent_soft,
                    ms.accent_border,
                    ms.accent_text,
                )),
            text(lang.t(
                "Kéo & thả ảnh RAW, HEIC, AVIF, WebP, PSD trực tiếp vào cửa sổ",
                "Drag & drop RAW, HEIC, AVIF, WebP, or PSD photos anywhere in this window"
            ))
            .size(13.0)
            .font(theme::ui_semibold())
            .color(ms.text_primary),
            text("ARW · CR3 · NEF · DNG · RAF · HEIC · AVIF · WEBP · PSD · JXL")
                .size(10.5)
                .font(theme::mono_medium())
                .color(ms.text_muted),
            Space::new().height(4),
            primary_actions,
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([20, 18])
    .align_x(Alignment::Center)
    .style(theme::focus_drop_zone_style(&ms));

    let mut body = column![header, drop_target].spacing(14);

    let existing_recents: Vec<PathBuf> = app
        .prefs
        .recent_files
        .iter()
        .map(PathBuf::from)
        .filter(|p| Path::new(p).exists())
        .take(5)
        .collect();

    if !existing_recents.is_empty() {
        body = body.push(
            text(lang.t("ẢNH MỞ GẦN ĐÂY", "RECENT PHOTOS"))
                .size(10.0)
                .font(theme::mono_medium())
                .color(ms.text_muted),
        );
        let mut recent_col = column![].spacing(4);
        for pb in existing_recents {
            let name = pb
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| pb.to_string_lossy().to_string());
            recent_col = recent_col.push(
                button(
                    row![
                        icons::icon(icons::PHOTO_VIEWER, 13.0, ms.accent_text),
                        text(name).size(12.2).color(ms.text_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::themed_ghost_button(&ms, false))
                .on_press(Message::OpenPath(pb)),
            );
        }
        body = body.push(recent_col);
    }

    let footer = row![
        text(gpu_badge)
            .size(10.5)
            .font(theme::mono_medium())
            .color(ms.text_muted),
        Space::new().width(Length::Fill),
        button(
            row![
                icons::icon(icons::SHIELD_PRIVACY, 13.0, ms.ok_text),
                text(lang.t(
                    "Đặt làm app mặc định (42 định dạng)",
                    "Set as Default App (42 Formats)"
                ))
                .size(11.2)
                .font(theme::ui_semibold())
                .color(ms.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([6, 12])
        .style(theme::themed_chip_button(&ms, false))
        .on_press(Message::OpenSettingsOnTab(SettingsTab::DefaultApps)),
    ]
    .align_y(Alignment::Center);

    let max_body_h = (m.win_h - 210.0).clamp(240.0, 440.0);
    let hero_content = column![
        scrollable(body)
            .height(Length::Shrink)
            .style(theme::themed_scrollable(&ms)),
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(theme::themed_divider(&ms)),
        footer,
    ]
    .spacing(12)
    .max_width(552.0);

    let hero_stage = minstudio_ui::focus_stage_frame(
        ms,
        596.0,
        24,
        container(hero_content).max_height(max_body_h),
    );

    let stage = minstudio_ui::focus_column_stage(ms, island_content, hero_stage);

    Some(
        container(stage)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: m.island_y,
                right: 32.0,
                bottom: 24.0,
                left: 88.0, // Respect slim left pill dock without cluttering open canvas
            })
            .into(),
    )
}
