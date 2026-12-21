use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, slider, text, text_input, Id,
    Space,
};
use iced::{Alignment, Color, Element, Length, Padding};
use minimage_core::ai::models::AiTaskKind;
use minimage_core::platform::file_assoc::ALL_EXT_SPECS;

use crate::i18n::{format_bytes, Lang};
use crate::icons;
use crate::state::{DockTool, Message, MinImageApp, ModalKind, SettingsTab, UpdateStatus};
use crate::theme;

/// Centered VisionOS Frosted Glass Modals (`glass_regions[5]`):
/// - Settings & Windows 11 Default Apps Center (42 formats + 21 RAWs)
/// - Offline AI Model Manager (SHA-256 download + local `.onnx` import)
/// - Command Palette (`Ctrl+K`)
pub fn view_active_modal(app: &MinImageApp) -> Option<Element<'_, Message>> {
    let modal_kind = app.modal?;
    let m = app.layout_metrics();

    let inner: Element<'_, Message> = match modal_kind {
        ModalKind::Settings => view_settings_modal(app),
        ModalKind::AiModels => view_ai_models_modal(app),
        ModalKind::CommandPalette => view_command_palette(app),
        ModalKind::ConfirmDelete => view_confirm_delete_modal(app),
        ModalKind::Update => view_update_modal(app),
    };

    let card = container(inner)
        .width(Length::Fixed(m.center_w))
        .height(Length::Fixed(m.center_h))
        .padding(22)
        .style(theme::glass_overlay_slot);

    // Click-outside transparent hit target (WGSL already renders modal dimming cleanly behind glass_regions[5])
    let backdrop = mouse_area(
        container(
            mouse_area(card).on_press(Message::ClosePopovers), // absorbs clicks inside modal
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::glass_overlay_slot),
    )
    .on_press(Message::CloseModal);

    Some(backdrop.into())
}

// ── Settings & Windows 11 Default Apps Center ───────────────────────────────

fn view_settings_modal(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;

    let header = row![
        icons::icon(icons::SETTINGS, 18.0, Color::WHITE),
        text(lang.t("Cài đặt & Ứng dụng Mặc định", "Settings & Default Apps"))
            .size(16.5)
            .font(theme::ui_semibold())
            .color(Color::WHITE),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 13.0, theme::TEXT_SECONDARY))
            .padding([6, 8])
            .style(theme::ghost_button(false))
            .on_press(Message::CloseModal),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let tabs = row![
        tab_btn(
            lang.t("Mặc định Windows 11 (42 định dạng)", "Windows 11 Default Apps (42)"),
            app.settings_tab == SettingsTab::DefaultApps,
            Message::SelectSettingsTab(SettingsTab::DefaultApps)
        ),
        tab_btn(
            lang.t("Hiệu năng DX12 & RAM", "DX12 & Memory"),
            app.settings_tab == SettingsTab::Performance,
            Message::SelectSettingsTab(SettingsTab::Performance)
        ),
        tab_btn(
            lang.t("Chung & Khay hệ thống", "General & Instant Wake"),
            app.settings_tab == SettingsTab::General,
            Message::SelectSettingsTab(SettingsTab::General)
        ),
    ]
    .spacing(8);

    let body: Element<'_, Message> = match app.settings_tab {
        SettingsTab::DefaultApps => view_default_apps_tab(app),
        SettingsTab::Performance => view_performance_tab(app),
        SettingsTab::General => view_general_tab(app),
    };

    column![
        header,
        tabs,
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(theme::card_hairline),
        scrollable(body)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
    ]
    .spacing(12)
    .into()
}

fn view_default_apps_tab(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;

    let summary_text = match &app.assoc_report {
        Some(r) => format!(
            "{} · {}/{} {} ({} RAW)",
            if r.registered {
                lang.t("Đã đăng ký Windows 11 Capabilities", "Registered in Windows 11 Capabilities")
            } else {
                lang.t("Chưa đăng ký", "Not registered")
            },
            r.dashboard_owned_count,
            r.dashboard_total_count,
            lang.t("định dạng đang là mặc định", "formats currently default"),
            r.raw_supported
        ),
        None => lang
            .t("Đang kiểm tra trạng thái đăng ký Windows 11...", "Inspecting Windows 11 associations...")
            .to_string(),
    };

    let mut col = column![
        container(
            column![
                text(summary_text)
                    .size(12.5)
                    .font(theme::ui_semibold())
                    .color(Color::WHITE),
                text(lang.t(
                    "Windows 11 bảo vệ UserChoice nên ứng dụng không được ghi đè lén. Bấm nút bên dưới để mở thẳng trang MinImage hoặc bấm từng đuôi ảnh (kể cả 21 định dạng RAW) để chọn 'Always'.",
                    "Windows 11 protects UserChoice against silent overwrites. Open MinImage's dedicated Default Apps page or click any format chip (including all 21 Camera RAWs) to set 'Always'."
                ))
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
                row![
                    button(
                        row![
                            icons::icon(icons::EXTERNAL_LINK, 14.0, theme::TEXT_DARK),
                            text(lang.t("Mở trang MinImage trong Default Apps", "Open MinImage Default Apps Page"))
                                .size(12)
                                .font(theme::ui_semibold())
                                .color(theme::TEXT_DARK),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center)
                    )
                    .padding([8, 14])
                    .style(theme::luminous_white_cta)
                    .on_press(Message::RegisterAndOpenDefaultApps),
                    button(
                        row![
                            icons::icon(icons::REFRESH, 13.5, theme::TEXT_PRIMARY),
                            text(lang.t("Quét lại", "Refresh")).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                    )
                    .padding([8, 12])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::RefreshAssocStatus),
                    button(
                        text(if app.show_all_42_formats {
                            lang.t("Chỉ 24 định dạng chính", "Top 24 Formats")
                        } else {
                            lang.t("Hiện đủ 42 định dạng", "Show All 42 Formats")
                        })
                        .size(11.5)
                    )
                    .padding([8, 11])
                    .style(theme::glass_chip_button(app.show_all_42_formats))
                    .on_press(Message::ToggleShowAllFormats),
                    button(
                        text(lang.t("Gỡ đăng ký", "Unregister")).size(11.5)
                    )
                    .padding([8, 11])
                    .style(theme::danger_glass_button)
                    .on_press(Message::UnregisterFileAssociations),
                ]
                .spacing(8),
            ]
            .spacing(8)
        )
        .width(Length::Fill)
        .padding(14)
        .style(theme::inner_glass_card),
    ]
    .spacing(12)
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 6.0,
        left: 0.0,
    });

    if let Some(report) = &app.assoc_report {
        for (cat_key, title_vi, title_en) in [
            ("standard", "ẢNH PHỔ BIẾN & NEXT-GEN (JPG, PNG, HEIC, AVIF, WEBP...)", "STANDARD & NEXT-GEN IMAGES"),
            ("raw", "CAMERA RAW (SONY ARW, CANON CR2/CR3, NIKON NEF, DNG, FUJI RAF...)", "CAMERA RAW FORMATS (21 SUPPORTED)"),
            ("psd", "PHOTOSHOP (PSD / PSB)", "PHOTOSHOP DOCUMENTS"),
        ] {
            let group: Vec<_> = report
                .items
                .iter()
                .filter(|it| {
                    it.category == cat_key
                        && (app.show_all_42_formats
                            || ALL_EXT_SPECS
                                .iter()
                                .find(|s| s.ext.eq_ignore_ascii_case(&it.ext))
                                .is_none_or(|s| s.show_in_dashboard))
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            col = col.push(
                text(lang.t(title_vi, title_en))
                    .size(10)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_MUTED),
            );

            // Render clean 4-column grid of clickable format chips invoking native SHOpenWithDialog!
            let mut grid = column![].spacing(6);
            for chunk in group.chunks(4) {
                let mut r = row![].spacing(6);
                for item in chunk {
                    let badge = if item.is_default {
                        format!("{} ✓", item.ext.to_uppercase())
                    } else {
                        item.ext.to_uppercase()
                    };
                    let btn = button(
                        column![
                            text(badge)
                                .size(11.5)
                                .font(theme::mono_medium())
                                .color(if item.is_default {
                                    theme::EMERALD_BRIGHT
                                } else {
                                    Color::WHITE
                                }),
                            text(if item.current_app.is_empty() {
                                lang.t("Chưa đặt", "Unset")
                            } else {
                                &item.current_app
                            })
                            .size(9.5)
                            .color(theme::TEXT_MUTED),
                        ]
                        .spacing(2),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(theme::assoc_tile_button(item.is_default))
                    .on_press(Message::PromptNativeExtPicker(item.ext.clone()));
                    r = r.push(btn);
                }
                for _ in chunk.len()..4 {
                    r = r.push(Space::new().width(Length::Fill));
                }
                grid = grid.push(r);
            }
            col = col.push(grid);
        }
    }

    col.into()
}

fn view_performance_tab(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let (cached_count, cached_bytes, max_bytes) = app.services.frame_cache.lock().stats();
    let active_ai_providers = app.services.ai_sessions.lock().active_providers();

    let gpu_card = match &app.gpu_info {
        Some(g) => {
            let mut c = column![
                text(lang.t("BỘ XỬ LÝ GPU DIRECTX 12 / WGPU", "DIRECTX 12 / WGPU ENGINE"))
                    .size(10)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_MUTED),
                text(format!("{} ({})", g.adapter_name, g.backend))
                    .size(14)
                    .font(theme::ui_semibold())
                    .color(Color::WHITE),
                text(format!(
                    "{} · {} {}px · {}",
                    g.device_type,
                    lang.t("Texture tối đa", "Max Texture"),
                    g.max_texture_dim,
                    g.driver_info
                ))
                .size(11.5)
                .color(theme::TEXT_SECONDARY),
                text(lang.t(
                    "Không WebView2 · Không Node.js · 100% Giao diện GPU Rust gốc",
                    "Zero WebView2 · Zero Node.js · 100% Native Rust GPU UI"
                ))
                .size(11)
                .font(theme::mono_medium())
                .color(theme::EMERALD_BRIGHT),
            ]
            .spacing(5);

            if !g.available {
                if let Some(err) = &g.error {
                    c = c.push(
                        text(format!("{}: {err}", lang.t("Lỗi GPU", "GPU Error")))
                            .size(11)
                            .color(theme::ROSE_DANGER),
                    );
                }
            }
            container(c)
        }
        None => container(
            text(lang.t("Đang khởi tạo DX12 GPU...", "Initializing DX12 GPU..."))
                .size(12.5)
                .color(theme::TEXT_SECONDARY),
        ),
    }
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let ai_sessions_summary = if active_ai_providers.is_empty() {
        lang.t(
            "Chưa nạp phiên ONNX nào trong VRAM/RAM",
            "No ONNX sessions currently loaded in VRAM/RAM",
        )
        .to_string()
    } else {
        let mut pairs: Vec<String> = active_ai_providers
            .iter()
            .map(|(k, v)| format!("{k} ({v})"))
            .collect();
        pairs.sort();
        format!(
            "{}: {}",
            lang.t("Phiên AI đang nạp", "Active AI sessions"),
            pairs.join(", ")
        )
    };

    let ai_card = container(
        column![
            text(lang.t("AI OFFLINE RUNTIME (ONNX / DIRECTML)", "OFFLINE AI RUNTIME (ONNX / DIRECTML)"))
                .size(10)
                .font(theme::mono_medium())
                .color(theme::TEXT_MUTED),
            checkbox(app.ai_prefer_directml)
                .label(lang.t(
                    "Ưu tiên tăng tốc GPU DirectML (tắt để chạy hoàn toàn trên CPU)",
                    "Prefer DirectML GPU acceleration (uncheck to force CPU inference)"
                ))
                .on_toggle(Message::ToggleAiPreferDirectml)
                .text_size(12)
                .size(15),
            text(ai_sessions_summary)
                .size(11)
                .font(theme::mono_medium())
                .color(theme::TEXT_MUTED),
            button(
                text(lang.t("Giải phóng VRAM/RAM phiên AI", "Unload Cached AI Sessions")).size(12)
            )
            .padding([7, 12])
            .style(theme::glass_chip_button(false))
            .on_press_maybe(
                (!active_ai_providers.is_empty() && !app.ai_busy).then_some(Message::UnloadAiSessions)
            ),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let cache_card = container(
        column![
            row![
                text(lang.t("Giới hạn RAM LRU Cache", "RAM LRU Frame Cache Budget"))
                    .size(12.5)
                    .color(Color::WHITE),
                Space::new().width(Length::Fill),
                text(format!("{} MB", app.prefs.cache_budget_mb))
                    .size(12)
                    .font(theme::mono_medium())
                    .color(theme::SKY_ACCENT),
            ],
            slider(
                256.0_f32..=2048.0_f32,
                app.prefs.cache_budget_mb as f32,
                |v| Message::SetCacheBudgetMb((v / 64.0).round() as usize * 64)
            )
            .step(64.0_f32)
            .style(theme::aero_slider),
            text(format!(
                "{}: {} ({} / {})",
                lang.t("Đang giữ trong RAM", "Cached frames"),
                cached_count,
                format_bytes(cached_bytes as u64),
                format_bytes(max_bytes as u64)
            ))
            .size(11)
            .font(theme::mono_medium())
            .color(theme::TEXT_MUTED),
            button(text(lang.t("Xóa bộ nhớ đệm Thumbnail SQLite", "Clear SQLite Thumbnail Cache")).size(12))
                .padding([7, 12])
                .style(theme::glass_chip_button(false))
                .on_press(Message::ClearThumbCache),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    column![gpu_card, ai_card, cache_card].spacing(12).into()
}

fn view_general_tab(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;

    let mut inner_col = column![
        checkbox(app.prefs.keep_in_tray)
            .label(lang.t(
                "Instant-Wake: Ẩn xuống khay hệ thống khi bấm × (tự về Màn hình chính & giải phóng RAM ảnh)",
                "Instant-Wake: Hide to System Tray on × close (resets to Home & frees photo RAM)"
            ))
            .on_toggle(Message::ToggleKeepInTray)
            .text_size(12.5)
            .size(16),
    ]
    .spacing(14);

    if !app.tray_available {
        inner_col = inner_col.push(
            text(lang.t(
                "Lưu ý: Biểu tượng Khay hệ thống không khả dụng trong phiên này, nên bấm × sẽ thoát ứng dụng trực tiếp.",
                "Note: System Tray icon is unavailable in this session, so × will exit the app directly."
            ))
            .size(11)
            .color(theme::AMBER_WARN),
        );
    }

    inner_col = inner_col
        .push(
            checkbox(app.prefs.full_bleed_cover)
                .label(lang.t(
                    "Mặc định tràn viền Full-Bleed Cover khi mở ảnh mới",
                    "Default to Full-Bleed Cover mode when opening new photos"
                ))
                .on_toggle(Message::ToggleFullBleedDefault)
                .text_size(12.5)
                .size(16),
        )
        .push(
            row![
                text(lang.t("Ngôn ngữ giao diện", "Interface Language"))
                    .size(12.5)
                    .color(Color::WHITE),
                Space::new().width(Length::Fill),
                button(
                    text(if lang == Lang::Vi {
                        "Tiếng Việt (Chuyển sang English)"
                    } else {
                        "English (Switch to Tiếng Việt)"
                    })
                    .size(12)
                )
                .padding([7, 14])
                .style(theme::glass_chip_button(false))
                .on_press(Message::ToggleLanguage),
            ]
            .align_y(Alignment::Center),
        )
        .push(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(theme::card_hairline),
        )
        .push(
            row![
                text(format!(
                    "MinImage v{} · Crafted by MinStudio · VisionOS DX12",
                    env!("CARGO_PKG_VERSION")
                ))
                .size(11.5)
                .font(theme::mono_medium())
                .color(theme::TEXT_MUTED),
                Space::new().width(Length::Fill),
                button(text(lang.t("Thoát ứng dụng hoàn toàn", "Quit Application")).size(11.5))
                    .padding([6, 12])
                    .style(theme::danger_glass_button)
                    .on_press(Message::ForceQuit),
            ]
            .align_y(Alignment::Center),
        );

    let update_status_label = match &app.update_status {
        UpdateStatus::Idle => lang
            .t("Tự động kiểm tra mỗi 12 giờ từ GitHub Releases", "Checks GitHub Releases every 12h")
            .to_string(),
        UpdateStatus::Checking => lang
            .t("Đang kiểm tra bản cập nhật mới...", "Checking for updates...")
            .to_string(),
        UpdateStatus::UpToDate(_) => lang
            .t("Bạn đang dùng phiên bản mới nhất ✓", "You are on the latest version ✓")
            .to_string(),
        UpdateStatus::Available(info) => format!(
            "{} v{} ({})",
            lang.t("Có phiên bản mới", "New version available"),
            info.version,
            format_bytes(info.windows_x64.size_bytes)
        ),
        UpdateStatus::Downloading { info, progress } => format!(
            "{} v{} · {:.0}%",
            lang.t("Đang tải", "Downloading"),
            info.version,
            progress.percent
        ),
        UpdateStatus::ReadyToInstall { info, .. } => format!(
            "{} v{} (SHA-256 ✓)",
            lang.t("Sẵn sàng cài đặt", "Ready to install"),
            info.version
        ),
        UpdateStatus::Installing => lang
            .t("Đang khởi chạy trình cài đặt im lặng...", "Launching silent updater...")
            .to_string(),
        UpdateStatus::Error(e) => format!("{}: {e}", lang.t("Lỗi kiểm tra", "Check error")),
    };

    let update_action_btn: Element<'_, Message> = match &app.update_status {
        UpdateStatus::Available(info) => button(
            text(format!("{} v{}", lang.t("Xem bản", "View"), info.version))
                .size(12)
                .font(theme::ui_semibold())
                .color(theme::TEXT_DARK),
        )
        .padding([7, 14])
        .style(theme::luminous_white_cta)
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::Downloading { .. } | UpdateStatus::ReadyToInstall { .. } => button(
            text(lang.t("Mở cửa sổ cập nhật", "Open Update Window"))
                .size(12)
                .font(theme::ui_semibold()),
        )
        .padding([7, 14])
        .style(theme::emerald_glass_pill)
        .on_press(Message::OpenModal(ModalKind::Update))
        .into(),
        UpdateStatus::Checking => button(
            text(lang.t("Đang kiểm tra...", "Checking...")).size(12),
        )
        .padding([7, 14])
        .style(theme::glass_chip_button(false))
        .into(),
        _ => button(
            row![
                icons::icon(icons::REFRESH, 13.0, theme::TEXT_PRIMARY),
                text(lang.t("Kiểm tra bản cập nhật ngay", "Check for Updates Now")).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(theme::glass_chip_button(false))
        .on_press(Message::CheckForUpdatesManual)
        .into(),
    };

    let update_card = container(
        column![
            row![
                icons::icon(icons::ARROW_UP_CIRCLE, 15.0, theme::EMERALD_BRIGHT),
                text(lang.t("CẬP NHẬT TỰ ĐỘNG (GITHUB RELEASES)", "AUTO-UPDATE (GITHUB RELEASES)"))
                    .size(10)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            checkbox(app.prefs.auto_check_updates)
                .label(lang.t(
                    "Tự động kiểm tra phiên bản mới ở nền (mỗi 12 giờ, không làm chậm khởi động)",
                    "Automatically check for updates in background (every 12h, zero startup impact)"
                ))
                .on_toggle(Message::ToggleAutoCheckUpdates)
                .text_size(12.5)
                .size(16),
            row![
                text(update_status_label)
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
                Space::new().width(Length::Fill),
                update_action_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let mut mode_row = row![].spacing(6).align_y(Alignment::Center);
    for mode in minstudio_ui::ThemeMode::ALL {
        let active = app.theme_mode == mode;
        mode_row = mode_row.push(
            button(
                text(mode.short_label())
                    .size(11.5)
                    .font(theme::mono_medium())
                    .color(if active { Color::WHITE } else { theme::TEXT_SECONDARY }),
            )
            .padding([6, 10])
            .style(theme::glass_chip_button(active))
            .on_press(Message::SetThemeMode(mode)),
        );
    }

    let mut preset_row = row![].spacing(8).align_y(Alignment::Center);
    for (preset, label) in [
        (
            minstudio_ui::GlassSettings::clear(),
            lang.t("Siêu trong (Ultra Clear)", "Ultra Clear"),
        ),
        (
            minstudio_ui::GlassSettings::balanced(),
            lang.t("Cân bằng (Balanced)", "Balanced"),
        ),
        (
            minstudio_ui::GlassSettings::frosted(),
            lang.t("Kính mờ sâu (Deep Frosted)", "Deep Frosted"),
        ),
    ] {
        let active = app.glass.blur_mode == preset.blur_mode
            && (app.glass.backdrop_frost - preset.backdrop_frost).abs() < 0.03;
        preset_row = preset_row.push(
            button(
                text(label)
                    .size(11.5)
                    .font(theme::ui_semibold())
                    .color(if active { Color::WHITE } else { theme::TEXT_SECONDARY }),
            )
            .padding([6, 11])
            .style(theme::glass_chip_button(active))
            .on_press(Message::ApplyGlassSettings(preset)),
        );
    }

    let is_clear = matches!(app.glass.blur_mode, minstudio_ui::BackdropBlurMode::ClearGlass);
    let glass_card = container(
        column![
            text(lang.t(
                "GIAO DIỆN VISIONOS & KÍNH MỜ XUYÊN THẤU",
                "VISIONOS FLOATING DOCK & SEE-THROUGH GLASS"
            ))
            .size(10.0)
            .font(theme::mono_medium())
            .color(theme::TEXT_MUTED),
            mode_row,
            preset_row,
            row![
                text(lang.t("Độ mờ nền xuyên thấu", "Backdrop Frost"))
                    .size(12.0)
                    .color(Color::WHITE),
                Space::new().width(Length::Fill),
                text(format!("{}%", (app.glass.backdrop_frost * 100.0).round() as u32))
                    .size(11.5)
                    .font(theme::mono_medium())
                    .color(theme::SKY_ACCENT),
            ]
            .align_y(Alignment::Center),
            slider(0.0_f32..=1.0_f32, app.glass.backdrop_frost, Message::SetBackdropFrost)
                .step(0.01_f32)
                .style(theme::aero_slider),
            row![
                text(lang.t("Độ mờ menu mở rộng", "Expanded Menu Frost"))
                    .size(12.0)
                    .color(Color::WHITE),
                Space::new().width(Length::Fill),
                text(format!(
                    "{}%",
                    (app.glass.menu_expanded_frost * 100.0).round() as u32
                ))
                .size(11.5)
                .font(theme::mono_medium())
                .color(theme::EMERALD_BRIGHT),
            ]
            .align_y(Alignment::Center),
            slider(0.65_f32..=0.98_f32, app.glass.menu_expanded_frost, Message::SetMenuFrost)
                .step(0.01_f32)
                .style(theme::aero_slider),
            row![
                button(
                    text("Win11 Acrylic Blur")
                        .size(11.5)
                        .font(theme::ui_semibold())
                        .color(if !is_clear { Color::WHITE } else { theme::TEXT_SECONDARY }),
                )
                .padding([6, 12])
                .style(theme::glass_chip_button(!is_clear))
                .on_press(Message::SetBackdropBlurMode(
                    minstudio_ui::BackdropBlurMode::Win11Acrylic,
                )),
                button(
                    text("ClearGlass (0-Blur)")
                        .size(11.5)
                        .font(theme::ui_semibold())
                        .color(if is_clear { Color::WHITE } else { theme::TEXT_SECONDARY }),
                )
                .padding([6, 12])
                .style(theme::glass_chip_button(is_clear))
                .on_press(Message::SetBackdropBlurMode(
                    minstudio_ui::BackdropBlurMode::ClearGlass,
                )),
            ]
            .spacing(8),
        ]
        .spacing(9),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::inner_glass_card);

    let card = container(inner_col)
        .width(Length::Fill)
        .padding(16)
        .style(theme::inner_glass_card);

    column![glass_card, update_card, card].spacing(12).into()
}

// ── Offline AI Model Manager Modal ──────────────────────────────────────────

fn view_ai_models_modal(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;

    let header = row![
        icons::icon(icons::SPARKLES, 18.0, theme::SKY_ACCENT),
        text(lang.t("Quản lý Model AI Offline (ONNX DirectML)", "Offline AI Model Manager (ONNX DirectML)"))
            .size(16)
            .font(theme::ui_semibold())
            .color(Color::WHITE),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 13.0, theme::TEXT_SECONDARY))
            .padding([6, 8])
            .style(theme::ghost_button(false))
            .on_press(Message::CloseModal),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(10).padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 6.0,
        left: 0.0,
    });

    for m in &app.ai_models {
        let task_tag = match m.task {
            AiTaskKind::RemoveBg => lang.t("Tách nền", "Remove BG"),
            AiTaskKind::SharpenSr => lang.t("Làm nét / 4× SR", "Sharpen / 4× SR"),
        };
        let desc = match lang {
            Lang::Vi => &m.description_vi,
            Lang::En => &m.description_en,
        };
        let dl_state = app.ai_downloading.get(&m.id);

        let actions: Element<'_, Message> = if let Some(prog) = dl_state {
            let status_label = match prog.status.as_str() {
                "downloading" => lang.t("Đang tải", "Downloading"),
                "verifying" => lang.t("Đang kiểm tra SHA-256", "Verifying SHA-256"),
                "cancelled" => lang.t("Đã hủy", "Cancelled"),
                "error" => lang.t("Lỗi", "Error"),
                _ => lang.t("Hoàn tất", "Done"),
            };
            row![
                text(format!("{status_label} {:.0}%", prog.percent))
                    .size(11.5)
                    .font(theme::mono_medium())
                    .color(theme::SKY_ACCENT),
                button(text(lang.t("Hủy", "Cancel")).size(11))
                    .padding([4, 9])
                    .style(theme::danger_glass_button)
                    .on_press(Message::CancelAiModelDownload(m.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else if m.installed {
            let (badge_label, badge_bg, badge_border, badge_fg) = if m.verified_against_catalog {
                (
                    format!("SHA-256 ✓ · {}", format_bytes(m.file_size_bytes)),
                    Color::from_rgba(0.20, 0.72, 0.50, 0.22),
                    Color::from_rgba(0.42, 0.92, 0.72, 0.45),
                    theme::EMERALD_BRIGHT,
                )
            } else {
                (
                    format!(
                        "{} · {}",
                        lang.t("ONNX cục bộ", "Local ONNX"),
                        format_bytes(m.file_size_bytes)
                    ),
                    Color::from_rgba(0.96, 0.68, 0.18, 0.22),
                    Color::from_rgba(0.98, 0.78, 0.34, 0.45),
                    theme::AMBER_WARN,
                )
            };
            row![
                container(
                    text(badge_label)
                        .size(10.5)
                        .font(theme::mono_medium())
                        .color(badge_fg)
                )
                .padding([4, 9])
                .style(theme::badge_pill(badge_bg, badge_border, badge_fg)),
                button(icons::icon(icons::TRASH, 13.5, theme::ROSE_DANGER))
                    .padding([6, 8])
                    .style(theme::danger_glass_button)
                    .on_press(Message::DeleteAiModel(m.id.clone())),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                button(
                    row![
                        icons::icon(icons::DOWNLOAD, 13.0, theme::TEXT_DARK),
                        text(format!("{} ({:.1} MB)", lang.t("Tải 1 lần", "Download"), m.approx_size_mb))
                            .size(11.5)
                            .font(theme::ui_semibold())
                            .color(theme::TEXT_DARK),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([6, 12])
                .style(theme::luminous_white_cta)
                .on_press(Message::DownloadAiModel(m.id.clone())),
                button(text(lang.t("Nhập .onnx", "Import .onnx")).size(11))
                    .padding([6, 10])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::ImportLocalOnnxDialog(m.id.clone())),
            ]
            .spacing(6)
            .into()
        };

        list = list.push(
            container(
                column![
                    row![
                        text(&m.name)
                            .size(13.5)
                            .font(theme::ui_semibold())
                            .color(Color::WHITE),
                        container(text(task_tag).size(10).color(theme::SKY_ACCENT))
                            .padding([2, 8])
                            .style(theme::badge_pill(
                                Color::from_rgba(0.36, 0.66, 1.0, 0.18),
                                Color::from_rgba(0.46, 0.76, 1.0, 0.40),
                                theme::SKY_ACCENT
                            )),
                        Space::new().width(Length::Fill),
                        text(&m.license)
                            .size(10)
                            .font(theme::mono_medium())
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(desc).size(11.5).color(theme::TEXT_SECONDARY),
                    row![
                        text(&m.file_name)
                            .size(10.5)
                            .font(theme::mono_medium())
                            .color(theme::TEXT_MUTED),
                        Space::new().width(Length::Fill),
                        actions,
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::inner_glass_card),
        );
    }

    column![
        header,
        text(lang.t(
            "Tải một lần với kiểm tra SHA-256 hoặc import file .onnx cục bộ — mọi xử lý AI chạy 100% offline trên GPU DirectML.",
            "One-time SHA-256 verified download or air-gapped local .onnx import — inference runs 100% offline on DirectML GPU."
        ))
        .size(11.5)
        .color(theme::TEXT_SECONDARY),
        scrollable(list)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
    ]
    .spacing(10)
    .into()
}

// ── Command Palette (Ctrl+K) ────────────────────────────────────────────────

pub struct CommandEntry {
    pub label: String,
    pub shortcut: &'static str,
    pub message: Message,
}

pub fn build_command_entries(lang: Lang) -> Vec<CommandEntry> {
    vec![
        CommandEntry {
            label: lang.t("Mở ảnh mới...", "Open Image...").to_string(),
            shortcut: "Ctrl+O",
            message: Message::PickImageDialog,
        },
        CommandEntry {
            label: lang.t("Mở thư mục ảnh...", "Open Folder...").to_string(),
            shortcut: "Ctrl+Shift+O",
            message: Message::PickFolderDialog,
        },
        CommandEntry {
            label: lang.t("Về màn hình chính (Đóng ảnh hiện tại)", "Go to Home Screen (Close Current Photo)").to_string(),
            shortcut: "Ctrl+W",
            message: Message::GoHome,
        },
        CommandEntry {
            label: lang.t("Copy ảnh sạch (0 EXIF) vào Clipboard", "Copy Clean Image (0 EXIF)").to_string(),
            shortcut: "Ctrl+Shift+C",
            message: Message::CopyCleanToClipboard,
        },
        CommandEntry {
            label: lang.t("Lưu PNG sạch (0 EXIF)...", "Save Clean PNG (0 EXIF)...").to_string(),
            shortcut: "",
            message: Message::SaveCleanPngDialog,
        },
        CommandEntry {
            label: lang.t("Mở Offline AI Studio — Tách nền", "Open Offline AI Studio — Remove BG").to_string(),
            shortcut: "",
            message: Message::SelectDockTool(DockTool::AiCutout),
        },
        CommandEntry {
            label: lang.t("Mở AI Làm nét & 2x/4x Upscale", "Open AI Sharpen & Upscale").to_string(),
            shortcut: "",
            message: Message::SelectDockTool(DockTool::AiSharpen),
        },
        CommandEntry {
            label: lang.t("Mở Batch Lab — Nén hàng loạt WebP / AVIF", "Open Batch Lab — WebP / AVIF").to_string(),
            shortcut: "",
            message: Message::SelectDockTool(DockTool::BatchLab),
        },
        CommandEntry {
            label: lang.t("Mở Privacy Shield — Xóa sạch EXIF / GPS", "Open Privacy Shield — Scrub EXIF / GPS").to_string(),
            shortcut: "",
            message: Message::SelectDockTool(DockTool::PrivacyShield),
        },
        CommandEntry {
            label: lang.t("Bật / Tắt So sánh Trước & Sau (Split)", "Toggle Before / After Split Compare").to_string(),
            shortcut: "\\",
            message: Message::ToggleSplitCompare,
        },
        CommandEntry {
            label: lang.t("Chuyển chế độ Fit / Fill Full-Bleed", "Cycle Fit / Full-Bleed Cover").to_string(),
            shortcut: "Ctrl+0",
            message: Message::CycleFitMode,
        },
        CommandEntry {
            label: lang.t("Tỉ lệ thực 100% (1:1 Pixel)", "Actual Pixels 100%").to_string(),
            shortcut: "Ctrl+1",
            message: Message::ZoomActual100,
        },
        CommandEntry {
            label: lang.t("Xoay ảnh 90° theo chiều kim đồng hồ", "Rotate 90° Clockwise").to_string(),
            shortcut: "R",
            message: Message::RotateCw,
        },
        CommandEntry {
            label: lang.t("Lật ảnh theo chiều ngang", "Flip Image Horizontal").to_string(),
            shortcut: "",
            message: Message::FlipHorizontal,
        },
        CommandEntry {
            label: lang.t("Ẩn / Hiện dải ảnh Filmstrip", "Toggle Filmstrip").to_string(),
            shortcut: "B",
            message: Message::ToggleFilmstrip,
        },
        CommandEntry {
            label: lang.t("Bật / Tắt cảnh báo cháy sáng & mất tối (Clipping)", "Toggle Highlight/Shadow Clipping Warning").to_string(),
            shortcut: "J",
            message: Message::ToggleClippingWarn,
        },
        CommandEntry {
            label: lang.t("Chế độ Toàn màn hình", "Toggle Fullscreen").to_string(),
            shortcut: "F",
            message: Message::ToggleFullscreen,
        },
        CommandEntry {
            label: lang.t("Mở thư mục chứa ảnh trong Explorer", "Reveal Photo in Explorer").to_string(),
            shortcut: "",
            message: Message::RevealInExplorer,
        },
        CommandEntry {
            label: lang.t("Chuyển ảnh hiện tại vào Thùng rác", "Move Photo to Recycle Bin").to_string(),
            shortcut: "Del",
            message: Message::RequestDeleteCurrent,
        },
        CommandEntry {
            label: lang.t("Đặt MinImage làm App Mặc định Windows 11 (42 định dạng)", "Windows 11 Default Apps (42 Formats)").to_string(),
            shortcut: "Ctrl+,",
            message: Message::OpenSettingsOnTab(SettingsTab::DefaultApps),
        },
        CommandEntry {
            label: lang.t("Quản lý Model AI Offline (ONNX)", "AI Model Manager (ONNX)").to_string(),
            shortcut: "",
            message: Message::OpenModal(ModalKind::AiModels),
        },
        CommandEntry {
            label: lang.t("Kiểm tra bản cập nhật MinImage mới", "Check for MinImage Updates").to_string(),
            shortcut: "",
            message: Message::CheckForUpdatesManual,
        },
    ]
}

fn view_command_palette(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let q = app.command_query.trim().to_ascii_lowercase();
    let entries = build_command_entries(lang);

    let search = text_input(
        lang.t("Gõ lệnh nhanh (vd: RAW, AVIF, EXIF, AI, Default)...", "Type a command (e.g. AI, AVIF, EXIF, Default)..."),
        &app.command_query,
    )
    .id(Id::new("cmd_palette_input"))
    .on_input(Message::CommandPaletteQueryChanged)
    .on_submit(Message::ExecuteCommandIndex(app.command_selected_idx))
    .padding([10, 14])
    .size(13.5)
    .style(theme::glass_text_input);

    let mut list = column![].spacing(4);
    let mut visible_idx = 0usize;
    for entry in entries {
        if !q.is_empty() && !entry.label.to_ascii_lowercase().contains(&q) {
            continue;
        }
        let idx = visible_idx;
        visible_idx += 1;
        list = list.push(
            button(
                row![
                    text(entry.label).size(12.5).color(theme::TEXT_PRIMARY),
                    Space::new().width(Length::Fill),
                    text(entry.shortcut)
                        .size(10.5)
                        .font(theme::mono_medium())
                        .color(theme::TEXT_MUTED),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::ghost_button(idx == app.command_selected_idx))
            .on_press(Message::ExecuteCommandIndex(idx)),
        );
    }

    column![
        search,
        scrollable(list)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
    ]
    .spacing(10)
    .into()
}

fn view_confirm_delete_modal(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let file_name = app
        .pending_delete
        .as_ref()
        .or(app.current_path.as_ref())
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("image");

    column![
        row![
            icons::icon(icons::TRASH, 18.0, theme::ROSE_DANGER),
            text(lang.t("Chuyển ảnh vào Thùng rác?", "Move photo to Recycle Bin?"))
                .size(16.0)
                .font(theme::ui_semibold())
                .color(Color::WHITE),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(format!(
            "{}: {}",
            lang.t("Tệp sẽ được chuyển an toàn vào Thùng rác Windows", "This file will be safely moved to Windows Recycle Bin"),
            file_name
        ))
        .size(12.5)
        .color(theme::TEXT_SECONDARY),
        text(lang.t(
            "Mẹo: Dùng Shift+Delete để chuyển nhanh không cần hỏi lại.",
            "Tip: Use Shift+Delete to move directly without confirmation."
        ))
        .size(11.0)
        .color(theme::TEXT_MUTED),
        Space::new().height(Length::Fill),
        row![
            Space::new().width(Length::Fill),
            button(text(lang.t("Hủy (Esc)", "Cancel (Esc)")).size(12.5))
                .padding([8, 16])
                .style(theme::glass_chip_button(false))
                .on_press(Message::CloseModal),
            button(
                text(lang.t("Chuyển vào Thùng rác (Enter)", "Move to Recycle Bin (Enter)"))
                    .size(12.5)
                    .font(theme::ui_semibold())
            )
            .padding([8, 16])
            .style(theme::danger_glass_button)
            .on_press(Message::ConfirmDeleteCurrent),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .into()
}

fn view_update_modal(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let current_ver = env!("CARGO_PKG_VERSION");

    let header = row![
        icons::icon(icons::ARROW_UP_CIRCLE, 19.0, theme::EMERALD_BRIGHT),
        text(lang.t("Cập nhật MinImage", "MinImage Update"))
            .size(16.5)
            .font(theme::ui_semibold())
            .color(Color::WHITE),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 13.0, theme::TEXT_SECONDARY))
            .padding([6, 8])
            .style(theme::ghost_button(false))
            .on_press(Message::CloseModal),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let body: Element<'_, Message> = match &app.update_status {
        UpdateStatus::Checking => container(
            column![
                text(lang.t(
                    "Đang kết nối GitHub Releases (latest.json)...",
                    "Checking GitHub Releases (latest.json)..."
                ))
                .size(13)
                .color(theme::TEXT_PRIMARY),
                text(format!("v{current_ver}"))
                    .size(11.5)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into(),

        UpdateStatus::UpToDate(latest) => column![
            container(
                column![
                    text(lang.t("Bạn đang dùng phiên bản mới nhất!", "MinImage is up to date!"))
                        .size(14.5)
                        .font(theme::ui_semibold())
                        .color(theme::EMERALD_BRIGHT),
                    text(format!("v{current_ver} (Latest: v{latest})"))
                        .size(12)
                        .font(theme::mono_medium())
                        .color(theme::TEXT_SECONDARY),
                ]
                .spacing(6)
            )
            .width(Length::Fill)
            .padding(16)
            .style(theme::inner_glass_card),
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                button(text(lang.t("Kiểm tra lại", "Check Again")).size(12))
                    .padding([8, 14])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::CheckForUpdatesManual),
                button(
                    text(lang.t("Đóng", "Close"))
                        .size(12.5)
                        .font(theme::ui_semibold())
                        .color(theme::TEXT_DARK)
                )
                .padding([8, 18])
                .style(theme::luminous_white_cta)
                .on_press(Message::CloseModal),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .into(),

        UpdateStatus::Error(err) => column![
            container(
                column![
                    text(lang.t("Không thể hoàn tất cập nhật", "Update Error"))
                        .size(13.5)
                        .font(theme::ui_semibold())
                        .color(theme::ROSE_DANGER),
                    text(err).size(12).color(theme::TEXT_SECONDARY),
                ]
                .spacing(6)
            )
            .width(Length::Fill)
            .padding(14)
            .style(theme::inner_glass_card),
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                button(text(lang.t("Đóng", "Close")).size(12))
                    .padding([8, 14])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::CloseModal),
                button(
                    text(lang.t("Thử kiểm tra lại", "Retry Check"))
                        .size(12.5)
                        .font(theme::ui_semibold())
                        .color(theme::TEXT_DARK)
                )
                .padding([8, 16])
                .style(theme::luminous_white_cta)
                .on_press(Message::CheckForUpdatesManual),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .into(),

        UpdateStatus::Available(info)
        | UpdateStatus::Downloading { info, .. }
        | UpdateStatus::ReadyToInstall { info, .. } => {
            let notes = match lang {
                Lang::Vi if !info.notes_vi.trim().is_empty() => info.notes_vi.as_str(),
                Lang::En if !info.notes_en.trim().is_empty() => info.notes_en.as_str(),
                _ if !info.notes_en.trim().is_empty() => info.notes_en.as_str(),
                _ if !info.notes_vi.trim().is_empty() => info.notes_vi.as_str(),
                _ => lang.t(
                    "Bản phát hành cải thiện hiệu năng, độ ổn định và tính năng mới.",
                    "Performance improvements, stability fixes, and new features.",
                ),
            };

            let date_short = info
                .published_at
                .split('T')
                .next()
                .unwrap_or("")
                .to_string();

            let mut meta_row = row![
                container(
                    text(format!("v{current_ver}  →  v{}", info.version))
                        .size(12)
                        .font(theme::mono_medium())
                        .color(theme::EMERALD_BRIGHT)
                )
                .padding([4, 10])
                .style(theme::badge_pill(
                    Color::from_rgba(0.18, 0.68, 0.48, 0.24),
                    Color::from_rgba(0.42, 0.92, 0.72, 0.50),
                    theme::EMERALD_BRIGHT
                )),
                text(format_bytes(info.windows_x64.size_bytes))
                    .size(11.5)
                    .font(theme::mono_medium())
                    .color(theme::TEXT_SECONDARY),
                container(
                    text("SHA-256")
                        .size(10)
                        .font(theme::mono_medium())
                        .color(theme::SKY_ACCENT)
                )
                .padding([3, 8])
                .style(theme::badge_pill(
                    Color::from_rgba(0.36, 0.66, 1.0, 0.18),
                    Color::from_rgba(0.46, 0.76, 1.0, 0.40),
                    theme::SKY_ACCENT
                )),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if !date_short.is_empty() {
                meta_row = meta_row.push(Space::new().width(Length::Fill)).push(
                    text(date_short)
                        .size(11)
                        .font(theme::mono_medium())
                        .color(theme::TEXT_MUTED),
                );
            }

            let notes_card = container(
                scrollable(
                    column![
                        text(lang.t("CÓ GÌ MỚI TRONG PHIÊN BẢN NÀY", "WHAT'S NEW"))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(theme::TEXT_MUTED),
                        text(notes).size(12.5).color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(7)
                    .padding(Padding {
                        top: 0.0,
                        right: 6.0,
                        bottom: 2.0,
                        left: 0.0,
                    }),
                )
                .height(Length::Fill)
                .style(theme::glass_scrollable),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(14)
            .style(theme::inner_glass_card);

            let progress_area: Element<'_, Message> = match &app.update_status {
                UpdateStatus::Downloading { progress, .. } => {
                    let pct_u16 = (progress.percent.clamp(0.0, 100.0) * 10.0).round() as u16;
                    let fill_part = pct_u16.max(8);
                    let rem_part = 1000u16.saturating_sub(fill_part);

                    let bar = container(
                        row![
                            container(Space::new())
                                .width(Length::FillPortion(fill_part))
                                .height(Length::Fixed(6.0))
                                .style(|_t| container::Style {
                                    background: Some(iced::Background::Color(theme::EMERALD_BRIGHT)),
                                    border: iced::Border {
                                        radius: 999.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                            Space::new().width(Length::FillPortion(rem_part.max(1))),
                        ]
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(6.0))
                    .style(|_t| container::Style {
                        background: Some(iced::Background::Color(Color::from_rgba(
                            1.0, 1.0, 1.0, 0.14,
                        ))),
                        border: iced::Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });

                    let speed_mb = progress.speed_bps / (1024.0 * 1024.0);
                    let stage_txt = if progress.status == "verifying" {
                        lang.t("Đang xác thực toàn vẹn SHA-256...", "Verifying SHA-256 checksum...")
                            .to_string()
                    } else {
                        format!(
                            "{} / {} · {:.1} MB/s ({:.0}%)",
                            format_bytes(progress.downloaded_bytes),
                            format_bytes(progress.total_bytes.max(progress.downloaded_bytes)),
                            speed_mb,
                            progress.percent
                        )
                    };

                    column![
                        bar,
                        text(stage_txt)
                            .size(11)
                            .font(theme::mono_medium())
                            .color(theme::SKY_ACCENT),
                    ]
                    .spacing(6)
                    .into()
                }
                UpdateStatus::ReadyToInstall { .. } => text(lang.t(
                    "✓ Đã xác thực SHA-256 khớp 100%. Bấm bên dưới để nâng cấp im lặng (không hiện UAC) và tự mở lại đúng ảnh hiện tại.",
                    "✓ SHA-256 verified 100%. Click below for silent zero-UAC upgrade and automatic relaunch to your current photo."
                ))
                .size(11.5)
                .color(theme::EMERALD_BRIGHT)
                .into(),
                _ => Space::new().height(0).into(),
            };

            let mut footer = row![].spacing(8).align_y(Alignment::Center);

            if !info.release_page_url.is_empty() {
                footer = footer.push(
                    button(
                        row![
                            icons::icon(icons::EXTERNAL_LINK, 12.5, theme::TEXT_SECONDARY),
                            text("GitHub").size(11.5).color(theme::TEXT_SECONDARY),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([7, 10])
                    .style(theme::ghost_button(false))
                    .on_press(Message::OpenReleasePage(info.release_page_url.clone())),
                );
            }

            if matches!(app.update_status, UpdateStatus::Available(_)) {
                footer = footer.push(
                    button(
                        text(lang.t("Bỏ qua bản này", "Skip Version"))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .padding([7, 10])
                    .style(theme::ghost_button(false))
                    .on_press(Message::SkipUpdateVersion(info.version.clone())),
                );
            }

            footer = footer.push(Space::new().width(Length::Fill));

            match &app.update_status {
                UpdateStatus::Available(_) => {
                    footer = footer
                        .push(
                            button(text(lang.t("Để sau", "Later")).size(12))
                                .padding([8, 13])
                                .style(theme::glass_chip_button(false))
                                .on_press(Message::CloseModal),
                        )
                        .push(
                            button(
                                row![
                                    icons::icon(icons::DOWNLOAD, 14.0, theme::TEXT_DARK),
                                    text(lang.t("Tải bản cập nhật", "Download Update"))
                                        .size(12.5)
                                        .font(theme::ui_semibold())
                                        .color(theme::TEXT_DARK),
                                ]
                                .spacing(7)
                                .align_y(Alignment::Center),
                            )
                            .padding([8, 16])
                            .style(theme::luminous_white_cta)
                            .on_press(Message::StartUpdateDownload),
                        );
                }
                UpdateStatus::Downloading { .. } => {
                    footer = footer
                        .push(
                            button(text(lang.t("Tải ngầm", "Background")).size(12))
                                .padding([8, 13])
                                .style(theme::glass_chip_button(false))
                                .on_press(Message::CloseModal),
                        )
                        .push(
                            button(text(lang.t("Hủy tải", "Cancel")).size(12))
                                .padding([8, 14])
                                .style(theme::danger_glass_button)
                                .on_press(Message::CancelUpdateDownload),
                        );
                }
                UpdateStatus::ReadyToInstall { .. } => {
                    footer = footer
                        .push(
                            button(text(lang.t("Để sau", "Later")).size(12))
                                .padding([8, 13])
                                .style(theme::glass_chip_button(false))
                                .on_press(Message::CloseModal),
                        )
                        .push(
                            button(
                                row![
                                    icons::icon(icons::REFRESH, 14.0, theme::TEXT_DARK),
                                    text(lang.t("Cập nhật & Khởi động lại", "Update & Restart"))
                                        .size(12.5)
                                        .font(theme::ui_semibold())
                                        .color(theme::TEXT_DARK),
                                ]
                                .spacing(7)
                                .align_y(Alignment::Center),
                            )
                            .padding([8, 16])
                            .style(theme::luminous_white_cta)
                            .on_press(Message::InstallDownloadedUpdate),
                        );
                }
                _ => {}
            }

            column![meta_row, notes_card, progress_area, footer]
                .spacing(12)
                .into()
        }

        UpdateStatus::Idle | UpdateStatus::Installing => column![
            container(
                text(lang.t(
                    "Nhấn nút bên dưới để kiểm tra phiên bản mới nhất từ GitHub Releases.",
                    "Click below to check GitHub Releases for the latest version."
                ))
                .size(12.5)
                .color(theme::TEXT_SECONDARY)
            )
            .width(Length::Fill)
            .padding(16)
            .style(theme::inner_glass_card),
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                button(
                    text(lang.t("Kiểm tra ngay", "Check Now"))
                        .size(12.5)
                        .font(theme::ui_semibold())
                        .color(theme::TEXT_DARK)
                )
                .padding([8, 16])
                .style(theme::luminous_white_cta)
                .on_press(Message::CheckForUpdatesManual),
            ],
        ]
        .spacing(12)
        .into(),
    };

    column![
        header,
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(theme::card_hairline),
        body,
    ]
    .spacing(12)
    .into()
}

fn tab_btn<'a>(label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([6, 12])
        .style(theme::glass_chip_button(active))
        .on_press(msg)
        .into()
}
