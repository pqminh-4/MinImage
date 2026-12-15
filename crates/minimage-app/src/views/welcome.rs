use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::icons;
use crate::state::{DockTool, Message, MinImageApp, SettingsTab};
use crate::theme;

/// Serene Aero Prism Welcome Floating Glass Card over the live blue-hour alpine shader backdrop.
pub fn view_welcome_card(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if app.has_image() || app.right_panel_open || app.modal.is_some() {
        return None;
    }

    let m = app.layout_metrics();
    let lang = app.prefs.lang;

    let gpu_badge = match &app.gpu_info {
        Some(g) if g.available => format!("{} · {}", g.backend, g.adapter_name),
        Some(_) => lang.t("CPU SIMD dự phòng", "CPU SIMD Fallback").to_string(),
        None => lang
            .t("DirectX 12 · GPU Rust gốc", "DirectX 12 · Native Rust GPU")
            .to_string(),
    };

    let header = row![
        icons::brand_icon(40.0),
        column![
            text("MinImage")
                .size(24)
                .font(theme::ui_semibold())
                .color(Color::WHITE),
            text(lang.t(
                "Trình xem RAW/HEIC/PSD <15 ms · Nén WebP/AVIF · AI Offline DX12",
                "Sub-15ms RAW/HEIC/PSD Viewer · Rayon WebP/AVIF · Offline DX12 AI"
            ))
            .size(12.5)
            .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2),
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let primary_actions = row![
        button(
            row![
                icons::icon(icons::PHOTO_VIEWER, 16.0, theme::TEXT_DARK),
                text(lang.t("Mở ảnh (Ctrl+O)", "Open Image (Ctrl+O)"))
                    .size(13)
                    .font(theme::ui_semibold())
                    .color(theme::TEXT_DARK),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding([10, 18])
        .style(theme::luminous_white_cta)
        .on_press(Message::PickImageDialog),
        button(
            row![
                icons::icon(icons::FOLDER_OPEN, 15.0, theme::TEXT_PRIMARY),
                text(lang.t("Mở thư mục", "Open Folder"))
                    .size(12.5)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
        )
        .padding([10, 14])
        .style(theme::glass_chip_button(false))
        .on_press(Message::PickFolderDialog),
        button(
            row![
                icons::icon(icons::LAYERS_BATCH, 15.0, theme::TEXT_PRIMARY),
                text(lang.t("Nén hàng loạt", "Batch Lab"))
                    .size(12.5)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(7)
            .align_y(Alignment::Center)
        )
        .padding([10, 14])
        .style(theme::glass_chip_button(false))
        .on_press(Message::SelectDockTool(DockTool::BatchLab)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut body = column![
        header,
        Space::new().height(6),
        primary_actions,
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(theme::card_hairline),
    ]
    .spacing(14);

    let existing_recents: Vec<PathBuf> = app
        .prefs
        .recent_files
        .iter()
        .map(PathBuf::from)
        .filter(|p| Path::new(p).exists())
        .take(6)
        .collect();

    if !existing_recents.is_empty() {
        body = body.push(
            text(lang.t("ẢNH MỞ GẦN ĐÂY", "RECENT PHOTOS"))
                .size(10.5)
                .font(theme::mono_medium())
                .color(theme::TEXT_MUTED),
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
                        icons::icon(icons::PHOTO_VIEWER, 13.0, theme::TEXT_MUTED),
                        text(name).size(12.5).color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::ghost_button(false))
                .on_press(Message::OpenPath(pb)),
            );
        }
        body = body.push(recent_col);
    } else {
        body = body.push(
            container(
                column![
                    text(lang.t(
                        "Kéo & thả ảnh RAW, HEIC, AVIF, WebP, PSD trực tiếp vào cửa sổ",
                        "Drag & drop RAW, HEIC, AVIF, WebP, or PSD images anywhere into this window"
                    ))
                    .size(12.5)
                    .color(theme::TEXT_PRIMARY),
                    text("ARW · CR3 · NEF · DNG · RAF · HEIC · AVIF · WEBP · PSD · JXL")
                        .size(10.5)
                        .font(theme::mono_medium())
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([16, 14])
            .align_x(Alignment::Center)
            .style(theme::inner_glass_card),
        );
    }

    let footer = row![
        text(gpu_badge)
            .size(11)
            .font(theme::mono_medium())
            .color(theme::TEXT_MUTED),
        Space::new().width(Length::Fill),
        button(
            row![
                icons::icon(icons::SHIELD_PRIVACY, 13.0, theme::EMERALD_BRIGHT),
                text(lang.t("Đặt làm app mặc định (42 định dạng)", "Set as Default App (42 Formats)"))
                    .size(11.5)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([6, 12])
        .style(theme::glass_chip_button(false))
        .on_press(Message::OpenSettingsOnTab(SettingsTab::DefaultApps)),
    ]
    .align_y(Alignment::Center);

    let card_content = column![
        scrollable(body)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
        footer,
    ]
    .spacing(12);

    let card = container(card_content)
        .width(Length::Fixed(m.center_w))
        .height(Length::Fixed(m.center_h))
        .padding(24)
        .style(theme::glass_overlay_slot);

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
    )
}
