use std::path::Path;

use iced::widget::{
    button, canvas, checkbox, column, container, row, scrollable, slider, text, text_input, Space,
};
use iced::{Alignment, Color, Element, Length, Padding};
use minimage_core::ai::models::AiTaskKind;
use minimage_core::ai::sharpen_sr::{validate_sr_target_dimensions, SharpenMode};
use minimage_core::batch::encoder::OutputFormat;

use crate::i18n::format_bytes;
use crate::icons;
use crate::state::{BatchPreset, CropAspectPreset, DockTool, Message, MinImageApp, ModalKind};
use crate::theme;
use crate::views::backdrop_thumbs::{BackdropThumbCanvas, BackdropVisual};
use crate::views::histogram::HistogramCanvas;

/// Detached Right Floating Studio Card (`glass_regions[2]`) switching cleanly between
/// Offline AI Studio, Inspector & DX12 Develop, Batch Lab, and Privacy Shield.
pub fn view_right_card(app: &MinImageApp) -> Option<Element<'_, Message>> {
    if !app.right_panel_open || app.modal.is_some() {
        return None;
    }

    let m = app.layout_metrics();
    let content: Element<'_, Message> = match app.active_tool {
        DockTool::AiCutout => view_ai_cutout_card(app),
        DockTool::AiSharpen => view_ai_sharpen_card(app),
        DockTool::Viewer => view_inspector_develop_card(app),
        DockTool::BatchLab => view_batch_lab_card(app),
        DockTool::PrivacyShield => view_privacy_shield_card(app),
    };

    let card = container(content)
        .width(Length::Fixed(m.right_w))
        .height(Length::Fixed(m.right_h))
        .padding(Padding {
            top: 18.0,
            right: 18.0,
            bottom: 18.0,
            left: 18.0,
        })
        .style(theme::glass_overlay_slot);

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 0.0,
                right: m.right_margin,
                bottom: 0.0,
                left: 0.0,
            })
            .into(),
    )
}

// ── 1. Demo 3 Flagship: Offline AI Studio (Remove BG & Backdrop) ────────────

fn view_ai_cutout_card(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());
    let has_img = app.has_image();

    let installed_bg: Vec<_> = app
        .ai_models
        .iter()
        .filter(|m| m.task == AiTaskKind::RemoveBg && m.installed)
        .collect();

    let header = row![
        icons::icon(icons::SPARKLES, 18.0, p.plum),
        text(lang.t("Studio AI Offline", "Offline AI Studio"))
            .size(16)
            .font(theme::ui_semibold())
            .color(p.text_primary),
        Space::new().width(Length::Fill),
        button(
            text(lang.t("Mô hình", "Models"))
                .size(11)
                .color(p.text_secondary)
        )
        .padding([4, 9])
        .style(theme::glass_chip_button(false))
        .on_press(Message::OpenModal(ModalKind::AiModels)),
        button(icons::icon(icons::WIN_CLOSE, 12.0, p.text_secondary))
            .padding([5, 6])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleRightPanel),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // 4 custom-painted visual backdrop selector chips (Transparent / Solid / Studio / AI Bokeh)
    let backdrop_chip = |visual: BackdropVisual, label: &'static str, mode: u32| {
        let active = app.matte_opts.backdrop_mode == mode;
        column![
            button(
                container(
                    canvas(BackdropThumbCanvas { kind: visual })
                        .width(Length::Fixed(54.0))
                        .height(Length::Fixed(38.0))
                )
                .clip(true)
            )
            .padding(2)
            .style(theme::backdrop_card_button(active))
            .on_press(Message::SetBackdropMode(mode)),
            text(label)
                .size(10)
                .color(if active { p.text_primary } else { p.text_secondary }),
        ]
        .spacing(4)
        .align_x(Alignment::Center)
    };

    let backdrop_row = row![
        backdrop_chip(
            BackdropVisual::Transparent,
            lang.t("Trong suốt", "Transp."),
            0
        ),
        backdrop_chip(BackdropVisual::Solid, lang.t("Màu đơn", "Solid"), 1),
        backdrop_chip(BackdropVisual::Studio, lang.t("Studio", "Studio"), 2),
        backdrop_chip(BackdropVisual::AiBokeh, lang.t("AI Bokeh", "AI Bokeh"), 3),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // Optical sliders matching Demo 3 ("Hair Edge", "Edge Shift", "Bokeh Depth", "Color Decontam")
    let hair_slider = labeled_slider(p, 
        lang.t("Mịn viền tóc", "Hair Edge"),
        format!("{:.0}%", app.matte_opts.edge_feather * 100.0),
        0.0..=1.0,
        app.matte_opts.edge_feather,
        0.02,
        Message::SetMatteFeather,
    );

    let shift_slider = labeled_slider(p, 
        lang.t("Dịch biên viền", "Edge Shift"),
        format!("{:+.0}%", app.matte_opts.edge_shift * 100.0),
        -0.4..=0.4,
        app.matte_opts.edge_shift,
        0.02,
        Message::SetMatteEdgeShift,
    );

    let bokeh_slider = labeled_slider(p, 
        lang.t("Độ mờ Bokeh", "Bokeh Depth"),
        format!("{:.0} px", app.matte_opts.bokeh_radius),
        2.0..=24.0,
        app.matte_opts.bokeh_radius,
        0.5,
        Message::SetMatteBokeh,
    );

    let decontam_slider = labeled_slider(p, 
        lang.t("Khử viền màu", "Color Decontam"),
        format!("{:.0}%", app.matte_opts.decontaminate * 100.0),
        0.0..=1.0,
        app.matte_opts.decontaminate,
        0.05,
        Message::SetMatteDecontam,
    );

    // Compact model pills showing installed indicator
    let mut model_row = row![].spacing(6).align_y(Alignment::Center);
    for (id, short_label) in [
        ("bg_u2netp", "U²-Net"),
        ("bg_silueta", "Silueta"),
        ("bg_isnet", "ISNet Pro"),
    ] {
        let selected = app.cutout_model_id == id;
        let is_installed = app.ai_models.iter().any(|m| m.id == id && m.installed);
        let pill_label = if is_installed {
            format!("{short_label} ✓")
        } else {
            short_label.to_string()
        };
        model_row = model_row.push(
            button(text(pill_label).size(10.5))
                .padding([4, 8])
                .style(theme::glass_chip_button(selected))
                .on_press(Message::SelectCutoutModel(id.to_string())),
        );
    }

    let run_row = if app.ai_busy {
        row![
            text(lang.t("Đang tách nền bằng ONNX...", "Running ONNX cutout..."))
                .size(11.5)
                .color(p.sapphire),
            Space::new().width(Length::Fill),
            button(text(lang.t("Hủy", "Cancel")).size(11))
                .padding([5, 10])
                .style(theme::danger_glass_button)
                .on_press(Message::CancelAiJob),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
    } else if installed_bg.is_empty() {
        row![button(
            row![
                icons::icon(icons::DOWNLOAD, 13.5, p.text_primary),
                text(lang.t("Tải Model Tách Nền (4.6 MB)", "Download Cutout Model (4.6 MB)"))
                    .size(11.5)
                    .color(p.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::glass_chip_button(false))
        .on_press(Message::OpenModal(ModalKind::AiModels))]
    } else {
        let mut r = row![button(
            row![
                icons::icon(icons::SPARKLES, 14.0, p.plum),
                text(lang.t("Tách nền AI Offline", "Run Offline Cutout"))
                    .size(12)
                    .font(theme::ui_semibold())
                    .color(p.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::glass_chip_button(true))
        .on_press_maybe(has_img.then_some(Message::RunAiRemoveBg))]
        .spacing(6);

        if app.after_frame.is_some() {
            r = r.push(
                button(text(lang.t("Gốc", "Reset")).size(11.5))
                    .padding([8, 10])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::ClearAiPreview),
            );
        }
        r
    };

    let status_line: Element<'_, Message> = if let Some(ms) = app.ai_last_ms {
        text(format!(
            "{} · {:.0} ms",
            app.ai_provider_badge, ms
        ))
        .size(10.5)
        .font(theme::mono_medium())
        .color(p.text_muted)
        .into()
    } else {
        Space::new().height(0).into()
    };

    let mut scroll_col = column![
        text(lang.t("Phông nền", "Backdrop"))
            .size(12)
            .font(theme::ui_semibold())
            .color(p.text_secondary),
        backdrop_row,
    ]
    .spacing(9)
    .padding(Padding {
        top: 0.0,
        right: 6.0,
        bottom: 4.0,
        left: 0.0,
    });

    if app.matte_opts.backdrop_mode == 1 {
        let cur = app.matte_opts.backdrop_a;
        let swatches: [([f32; 4], Color); 4] = [
            ([1.0, 1.0, 1.0, 1.0], Color::WHITE),
            ([0.88, 0.90, 0.93, 1.0], Color::from_rgb(0.88, 0.90, 0.93)),
            ([0.10, 0.13, 0.18, 1.0], Color::from_rgb(0.10, 0.13, 0.18)),
            ([0.14, 0.36, 0.68, 1.0], Color::from_rgb(0.14, 0.36, 0.68)),
        ];
        let mut sw_row = row![
            text(lang.t("Màu nền:", "Color:"))
                .size(11)
                .color(p.text_muted),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        for (rgba, c) in swatches {
            let active = (cur[0] - rgba[0]).abs() < 0.03
                && (cur[1] - rgba[1]).abs() < 0.03
                && (cur[2] - rgba[2]).abs() < 0.03;
            sw_row = sw_row.push(
                button(Space::new().width(18).height(18))
                    .padding(0)
                    .style(theme::solid_swatch_button(c, active))
                    .on_press(Message::SetBackdropSolidColor(rgba)),
            );
        }
        scroll_col = scroll_col.push(sw_row);
    }

    scroll_col = scroll_col
        .push(hair_slider)
        .push(shift_slider)
        .push(bokeh_slider)
        .push(decontam_slider)
        .push(model_row)
        .push(run_row)
        .push(status_line);

    let save_label = if app.after_frame.is_some() {
        lang.t("Lưu kết quả PNG sạch (0 EXIF)", "Save Result PNG (0 EXIF)")
    } else {
        lang.t("Lưu PNG sạch (0 EXIF)", "Save Clean PNG (0 EXIF)")
    };

    // Demo 3 Signature Luminous Solid White Pill CTA (pinned cleanly below scroll region!)
    let save_cta = button(
        container(
            text(save_label)
                .size(13)
                .font(theme::ui_semibold())
                .color(p.text_on_cta),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([11, 16])
    .style(theme::luminous_white_cta)
    .on_press_maybe(has_img.then_some(Message::SaveCleanPngDialog));

    column![
        header,
        scrollable(scroll_col)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
        save_cta,
    ]
    .spacing(10)
    .into()
}

// ── 2. Offline AI Studio — Neural Sharpen & 2x/4x Super-Resolution ──────────

fn view_ai_sharpen_card(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());
    let has_img = app.has_image();

    let sr_installed = app
        .ai_models
        .iter()
        .any(|m| m.task == AiTaskKind::SharpenSr && m.installed);

    let header = row![
        icons::icon(icons::PRISM_SHARPEN, 18.0, p.sapphire),
        text(lang.t("AI Làm Nét & Upscale", "AI Sharpen & Upscale"))
            .size(15.5)
            .font(theme::ui_semibold())
            .color(p.text_primary),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 12.0, p.text_secondary))
            .padding([5, 6])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleRightPanel),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mode_row = row![
        mode_pill(
            lang.t("1× Nét", "1× Sharpen"),
            app.sharpen_mode == SharpenMode::Sharpen1x,
            Message::SetSharpenMode(SharpenMode::Sharpen1x)
        ),
        mode_pill("2× SR", app.sharpen_mode == SharpenMode::Upscale2x, Message::SetSharpenMode(SharpenMode::Upscale2x)),
        mode_pill("4× SR", app.sharpen_mode == SharpenMode::Upscale4x, Message::SetSharpenMode(SharpenMode::Upscale4x)),
    ]
    .spacing(8);

    let strength_slider = labeled_slider(p, 
        lang.t("Cường độ nét", "Sharpen Strength"),
        format!("{:.0}%", app.sharpen_strength.clamp(0.1, 1.0) * 100.0),
        0.1..=1.0,
        app.sharpen_strength.clamp(0.1, 1.0),
        0.05,
        Message::SetSharpenStrength,
    );

    let sr_limit_err: Option<String> = app.base_frame.as_ref().and_then(|(_, f)| {
        validate_sr_target_dimensions(f.width, f.height, app.sharpen_mode).err()
    });

    let progress_block: Element<'_, Message> = if app.ai_busy {
        let label = match &app.ai_progress {
            Some(p) => format!(
                "{} {}/{} ({:.0}%)",
                lang.t("Đang xử lý tile", "Processing tile"),
                p.tile_done,
                p.tile_total,
                p.percent
            ),
            None => lang.t("Đang khởi chạy ONNX DirectML...", "Starting ONNX DirectML...").to_string(),
        };
        container(
            column![
                text(label).size(11.5).font(theme::mono_medium()).color(p.sapphire),
                button(text(lang.t("Hủy tác vụ", "Cancel Job")).size(11.5))
                    .padding([6, 12])
                    .style(theme::danger_glass_button)
                    .on_press(Message::CancelAiJob),
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .padding(12)
        .style(theme::inner_glass_card)
        .into()
    } else {
        let mut col = column![].spacing(8);
        if let Some(err) = &sr_limit_err {
            col = col.push(
                container(
                    text(err.clone())
                        .size(10.5)
                        .color(p.amber),
                )
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::inner_glass_card),
            );
        }
        if sr_installed {
            col = col.push(
                button(
                    container(
                        row![
                            icons::icon(icons::SPARKLES, 14.0, p.plum),
                            text(lang.t("Chạy Real-ESRGAN AI Offline", "Run Real-ESRGAN Offline AI"))
                                .size(12.5)
                                .font(theme::ui_semibold())
                                .color(p.text_primary),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(theme::glass_chip_button(true))
                .on_press_maybe((has_img && sr_limit_err.is_none()).then_some(Message::RunAiSharpen)),
            );
        } else {
            col = col.push(
                button(
                    container(
                        row![
                            icons::icon(icons::DOWNLOAD, 14.0, p.text_primary),
                            text(lang.t("Tải Real-ESRGAN x4v3 (4.8 MB)", "Download Real-ESRGAN (4.8 MB)"))
                                .size(12)
                                .color(p.text_primary),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(theme::glass_chip_button(false))
                .on_press(Message::OpenModal(ModalKind::AiModels)),
            );
        }

        col = col.push(
            row![
                button(
                    text(lang.t("Làm nét quang học tức thì", "Quick Optical Sharpen"))
                        .size(11.5)
                )
                .width(Length::Fill)
                .padding([8, 10])
                .style(theme::glass_chip_button(false))
                .on_press_maybe(has_img.then_some(Message::RunOpticalSharpen)),
                if app.after_frame.is_some() {
                    Element::from(
                        button(text(lang.t("Gốc", "Reset")).size(11.5))
                            .padding([8, 10])
                            .style(theme::glass_chip_button(false))
                            .on_press(Message::ClearAiPreview),
                    )
                } else {
                    Space::new().width(0).into()
                }
            ]
            .spacing(6),
        );
        col.into()
    };

    let save_label = if app.after_frame.is_some() {
        lang.t("Lưu kết quả PNG sạch (0 EXIF)", "Save Result PNG (0 EXIF)")
    } else {
        lang.t("Lưu PNG sạch (0 EXIF)", "Save Clean PNG (0 EXIF)")
    };

    let save_cta = button(
        container(
            text(save_label)
                .size(13)
                .font(theme::ui_semibold())
                .color(p.text_on_cta),
        )
        .width(Length::Fill)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([11, 16])
    .style(theme::luminous_white_cta)
    .on_press_maybe(has_img.then_some(Message::SaveCleanPngDialog));

    let scroll_body = column![
        text(lang.t(
            "Chia ô thông minh (256px + overlap) tránh tràn VRAM trên ảnh độ phân giải cao.",
            "Overlap-tiled neural inference preventing VRAM OOM on high-resolution photos."
        ))
        .size(11.5)
        .color(p.text_secondary),
        mode_row,
        strength_slider,
        progress_block,
    ]
    .spacing(12)
    .padding(Padding {
        top: 0.0,
        right: 6.0,
        bottom: 4.0,
        left: 0.0,
    });

    column![
        header,
        scrollable(scroll_body)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
        save_cta,
    ]
    .spacing(10)
    .into()
}

// ── 3. Inspector, Vector Histogram, 9-Param DX12 Develop & PSD Layers ───────

fn view_inspector_develop_card(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let header = row![
        icons::icon(icons::SLIDERS, 16.0, p.amber),
        text(lang.t("Thông số & Chỉnh sáng DX12", "Inspector & DX12 Develop"))
            .size(14.5)
            .font(theme::ui_semibold())
            .color(p.text_primary),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 12.0, p.text_secondary))
            .padding([5, 6])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleRightPanel),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut scroll_col = column![].spacing(12).padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 6.0,
        left: 0.0,
    });

    if !app.has_image() {
        scroll_col = scroll_col.push(
            container(
                text(lang.t(
                    "Mở một ảnh bất kỳ để xem Histogram, EXIF và chỉnh sáng GPU 120 FPS.",
                    "Open any image to inspect Histogram, EXIF metadata, and real-time DX12 Develop."
                ))
                .size(12)
                .color(p.text_secondary),
            )
            .width(Length::Fill)
            .padding(14)
            .style(theme::inner_glass_card),
        );
    }

    // Vector RGB + Luma Histogram
    if let Some(hist) = &app.histogram {
        scroll_col = scroll_col.push(
            container(
                column![
                    row![
                        text(lang.t("BIỂU ĐỒ SÁNG", "HISTOGRAM"))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(p.text_muted),
                        Space::new().width(Length::Fill),
                        button(
                            text(if app.clipping_warn {
                                lang.t("Cháy: BẬT", "Clip: ON")
                            } else {
                                lang.t("Cháy (J)", "Clip (J)")
                            })
                            .size(10)
                            .font(theme::mono_medium())
                        )
                        .padding([2, 7])
                        .style(theme::glass_chip_button(app.clipping_warn))
                        .on_press(Message::ToggleClippingWarn),
                    ]
                    .align_y(Alignment::Center),
                    container(
                        canvas(HistogramCanvas {
                            data: hist,
                            cache: &app.histogram_cache,
                        })
                        .width(Length::Fill)
                        .height(Length::Fixed(64.0))
                    )
                    .clip(true),
                    row![
                        text(format!("{} {:.1}%", lang.t("Tối", "Shd"), hist.shadow_clip_pct))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(p.sapphire),
                        Space::new().width(Length::Fill),
                        text(format!("{} · {:.1} ms", hist.backend, hist.compute_ms))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(p.text_muted),
                        Space::new().width(Length::Fill),
                        text(format!("{} {:.1}%", lang.t("Sáng", "Hi"), hist.highlight_clip_pct))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(p.rose),
                    ]
                ]
                .spacing(6),
            )
            .padding(10)
            .style(theme::inner_glass_card),
        );
    }

    // Optical & File Telemetry
    if let Some((_, frame)) = &app.base_frame {
        let mut meta_col = column![
            kv_row(p, 
                lang.t("Kích thước", "Resolution"),
                format!("{} × {}", frame.width, frame.height)
            ),
            kv_row(p, 
                lang.t("Định dạng", "Format"),
                format!("{} · {} bit", frame.format.display_label(), frame.bit_depth)
            ),
            kv_row(p, 
                lang.t("Dung lượng", "File Size"),
                format_bytes(frame.file_size)
            ),
            kv_row(p, 
                lang.t("Giải mã", "Decoder"),
                format!("{} ({:.1} ms)", frame.decoder_name, frame.decode_ms)
            ),
        ]
        .spacing(5);

        if let Some(md) = &app.metadata {
            if let Some(cam) = &md.camera_model {
                meta_col = meta_col.push(kv_row(p, lang.t("Máy ảnh", "Camera"), cam.clone()));
            }
            if let Some(lens) = &md.lens_model {
                meta_col = meta_col.push(kv_row(p, lang.t("Ống kính", "Lens"), lens.clone()));
            }
            let exp_parts: Vec<String> = [
                md.focal_length.clone(),
                md.aperture.clone(),
                md.shutter_speed.clone(),
                md.iso.as_ref().map(|i| {
                    if i.to_ascii_uppercase().starts_with("ISO") {
                        i.clone()
                    } else {
                        format!("ISO {i}")
                    }
                }),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !exp_parts.is_empty() {
                meta_col = meta_col.push(kv_row(p, 
                    lang.t("Thông số", "Exposure"),
                    exp_parts.join(" · "),
                ));
            }
        }

        scroll_col = scroll_col.push(
            container(meta_col)
                .width(Length::Fill)
                .padding(10)
                .style(theme::inner_glass_card),
        );

        // Non-Destructive Crop & Fine Horizon Straighten (GPU 120 FPS + Exact Export)
        let (out_w, out_h) = app.crop.output_dimensions(frame.width, frame.height);
        let crop_ratio_row1 = row![
            mode_pill(
                lang.t("Tự do", "Free"),
                app.crop_aspect == CropAspectPreset::Free,
                Message::SetCropAspect(CropAspectPreset::Free)
            ),
            mode_pill(
                "1:1",
                app.crop_aspect == CropAspectPreset::Square1x1,
                Message::SetCropAspect(CropAspectPreset::Square1x1)
            ),
            mode_pill(
                "4:3",
                app.crop_aspect == CropAspectPreset::Ratio4x3,
                Message::SetCropAspect(CropAspectPreset::Ratio4x3)
            ),
        ]
        .spacing(5);
        let crop_ratio_row2 = row![
            mode_pill(
                "3:2",
                app.crop_aspect == CropAspectPreset::Ratio3x2,
                Message::SetCropAspect(CropAspectPreset::Ratio3x2)
            ),
            mode_pill(
                "16:9",
                app.crop_aspect == CropAspectPreset::Ratio16x9,
                Message::SetCropAspect(CropAspectPreset::Ratio16x9)
            ),
            mode_pill(
                "4:5",
                app.crop_aspect == CropAspectPreset::Ratio4x5,
                Message::SetCropAspect(CropAspectPreset::Ratio4x5)
            ),
        ]
        .spacing(5);

        let mut crop_col = column![
            row![
                icons::icon(icons::CROP, 13.5, p.amber),
                text(lang.t("CẮT & CÂN CHÂN TRỜI", "CROP & STRAIGHTEN"))
                    .size(10)
                    .font(theme::mono_medium())
                    .color(p.text_muted),
                Space::new().width(Length::Fill),
                if app.is_crop_modified() || app.crop_editing {
                    Element::from(
                        button(text(lang.t("Đặt lại", "Reset")).size(10.5))
                            .padding([2, 8])
                            .style(theme::glass_chip_button(false))
                            .on_press(Message::ResetCrop),
                    )
                } else {
                    Space::new().width(0).into()
                }
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                button(
                    row![
                        icons::icon(icons::CROP, 13.0, p.text_primary),
                        text(if app.crop_editing {
                            lang.t("Xong khung cắt (C)", "Done Cropping (C)")
                        } else {
                            lang.t("Chỉnh khung cắt (C)", "Edit Crop Frame (C)")
                        })
                        .size(11.5)
                        .color(p.text_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::glass_chip_button(app.crop_editing))
                .on_press(Message::ToggleCropMode),
            ],
            labeled_slider(
                p,
                lang.t("Cân chân trời", "Straighten"),
                format!("{:+.1}°", app.crop.straighten_deg),
                -45.0..=45.0,
                app.crop.straighten_deg,
                0.2,
                Message::SetStraightenDeg,
            ),
            crop_ratio_row1,
            crop_ratio_row2,
            text(format!(
                "{}: {} × {} px",
                lang.t("Kích thước xuất", "Output size"),
                out_w,
                out_h
            ))
            .size(10.5)
            .font(theme::mono_medium())
            .color(if app.is_crop_modified() {
                p.amber
            } else {
                p.text_muted
            }),
        ]
        .spacing(7);

        if app.crop_editing {
            crop_col = crop_col.push(
                text(lang.t(
                    "Kéo góc/cạnh khung trực tiếp trên ảnh để cắt chính xác.",
                    "Drag crop corners or edges directly on the canvas."
                ))
                .size(10.5)
                .color(p.text_secondary),
            );
        }

        scroll_col = scroll_col.push(
            container(crop_col)
                .width(Length::Fill)
                .padding(10)
                .style(theme::inner_glass_card),
        );
    }

    // Live DX12 Non-Destructive Develop Sliders
    let mut dev_col = column![
        row![
            text(lang.t("CHỈNH SÁNG GPU (120 FPS)", "REAL-TIME DX12 DEVELOP"))
                .size(10)
                .font(theme::mono_medium())
                .color(p.text_muted),
            Space::new().width(Length::Fill),
            if app.is_develop_modified() {
                Element::from(
                    button(text(lang.t("Đặt lại", "Reset")).size(10.5))
                        .padding([2, 8])
                        .style(theme::glass_chip_button(false))
                        .on_press(Message::ResetDevelop),
                )
            } else {
                Space::new().width(0).into()
            }
        ]
        .align_y(Alignment::Center),
        labeled_slider(p, lang.t("Phơi sáng", "Exposure"), format!("{:+.2} EV", app.develop.exposure), -2.5..=2.5, app.develop.exposure, 0.05, Message::SetExposure),
        labeled_slider(p, lang.t("Tương phản", "Contrast"), format!("{:+.0}", app.develop.contrast * 100.0), -1.0..=1.0, app.develop.contrast, 0.02, Message::SetContrast),
        labeled_slider(p, lang.t("Vùng sáng", "Highlights"), format!("{:+.0}", app.develop.highlights * 100.0), -1.0..=1.0, app.develop.highlights, 0.02, Message::SetHighlights),
        labeled_slider(p, lang.t("Vùng tối", "Shadows"), format!("{:+.0}", app.develop.shadows * 100.0), -1.0..=1.0, app.develop.shadows, 0.02, Message::SetShadows),
        labeled_slider(p, lang.t("Nhiệt độ màu", "Temperature"), format!("{:+.0}", app.develop.temperature * 100.0), -1.0..=1.0, app.develop.temperature, 0.02, Message::SetTemperature),
        labeled_slider(p, lang.t("Sắc thái", "Tint"), format!("{:+.0}", app.develop.tint * 100.0), -1.0..=1.0, app.develop.tint, 0.02, Message::SetTint),
        labeled_slider(p, lang.t("Độ bão hòa", "Saturation"), format!("{:+.0}", app.develop.saturation * 100.0), -1.0..=1.0, app.develop.saturation, 0.02, Message::SetSaturation),
        labeled_slider(p, lang.t("Độ tươi", "Vibrance"), format!("{:+.0}", app.develop.vibrance * 100.0), -1.0..=1.0, app.develop.vibrance, 0.02, Message::SetVibrance),
        labeled_slider(p, lang.t("Tối góc", "Vignette"), format!("{:.0}%", app.develop.vignette * 100.0), 0.0..=1.0, app.develop.vignette, 0.02, Message::SetVignette),
    ]
    .spacing(8);

    // Optional PSD Layers Inspector when viewing a Photoshop file
    if !app.psd_layers.is_empty() {
        dev_col = dev_col.push(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(theme::card_hairline),
        );
        dev_col = dev_col.push(
            text(format!("{} ({})", lang.t("LỚP PSD", "PSD LAYERS"), app.psd_layers.len()))
                .size(10)
                .font(theme::mono_medium())
                .color(p.text_muted),
        );
        for layer in &app.psd_layers {
            let eye = if layer.visible {
                icons::EYE_ON
            } else {
                icons::EYE_OFF
            };
            dev_col = dev_col.push(
                button(
                    row![
                        icons::icon(
                            eye,
                            13.5,
                            if layer.visible {
                                p.text_primary
                            } else {
                                p.text_muted
                            }
                        ),
                        text(&layer.name).size(11.5).color(if layer.visible {
                            p.text_primary
                        } else {
                            p.text_muted
                        }),
                        Space::new().width(Length::Fill),
                        text(format!("{}%", (layer.opacity as u32 * 100) / 255))
                            .size(10)
                            .font(theme::mono_medium())
                            .color(p.text_muted),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .style(theme::ghost_button(false))
                .on_press(Message::TogglePsdLayer(layer.index)),
            );
        }
    }

    scroll_col = scroll_col.push(dev_col);

    column![
        header,
        scrollable(scroll_col)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .height(Length::Fill)
            .style(theme::glass_scrollable),
    ]
    .spacing(10)
    .into()
}

// ── 4. Batch Lab (Rayon Parallel WebP / AVIF / JPEG / PNG) ──────────────────

fn view_batch_lab_card(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let header = row![
        icons::icon(icons::LAYERS_BATCH, 17.0, p.teal),
        text(lang.t("Batch Lab · Rayon", "Batch Lab · Rayon"))
            .size(15)
            .font(theme::ui_semibold())
            .color(p.text_primary),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 12.0, p.text_secondary))
            .padding([5, 6])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleRightPanel),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let queue_controls = row![
        button(text(lang.t("+ Ảnh", "+ Files")).size(11))
            .padding([5, 9])
            .style(theme::glass_chip_button(false))
            .on_press(Message::BatchAddFilesDialog),
        button(text(lang.t("+ Thư mục", "+ Folder")).size(11))
            .padding([5, 9])
            .style(theme::glass_chip_button(false))
            .on_press(Message::BatchAddFolderDialog),
        if !app.folder_entries.is_empty() {
            Element::from(
                button(text(lang.t("Thư mục này", "This Folder")).size(11))
                    .padding([5, 9])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::BatchUseCurrentFolder),
            )
        } else {
            Space::new().width(0).into()
        },
        if !app.batch_files.is_empty() {
            Element::from(
                button(text("×").size(11))
                    .padding([5, 8])
                    .style(theme::danger_glass_button)
                    .on_press(Message::BatchClearFiles),
            )
        } else {
            Space::new().width(0).into()
        },
    ]
    .spacing(6);

    let presets_row = row![
        mode_pill(
            "WebP 82",
            app.batch_encode.format == OutputFormat::Webp
                && !app.batch_encode.lossless
                && app.batch_encode.max_dimension.is_none()
                && (app.batch_encode.quality - 82.0).abs() < 0.5,
            Message::BatchApplyPreset(BatchPreset::WebBalanced)
        ),
        mode_pill(
            "AVIF",
            app.batch_encode.format == OutputFormat::Avif
                && !app.batch_encode.lossless
                && app.batch_encode.max_dimension.is_none(),
            Message::BatchApplyPreset(BatchPreset::AvifMaxSave)
        ),
        mode_pill(
            "2K",
            app.batch_encode.max_dimension == Some(2048),
            Message::BatchApplyPreset(BatchPreset::Social2k)
        ),
        mode_pill(
            "PNG",
            app.batch_encode.format == OutputFormat::Png && app.batch_encode.lossless,
            Message::BatchApplyPreset(BatchPreset::LosslessPng)
        ),
    ]
    .spacing(5);

    let format_row = row![
        mode_pill("WebP", app.batch_encode.format == OutputFormat::Webp, Message::BatchSetFormat(OutputFormat::Webp)),
        mode_pill("AVIF", app.batch_encode.format == OutputFormat::Avif, Message::BatchSetFormat(OutputFormat::Avif)),
        mode_pill("JPG", app.batch_encode.format == OutputFormat::Jpeg, Message::BatchSetFormat(OutputFormat::Jpeg)),
        mode_pill("PNG", app.batch_encode.format == OutputFormat::Png, Message::BatchSetFormat(OutputFormat::Png)),
    ]
    .spacing(5);

    let resize_row = row![
        mode_pill(lang.t("Gốc", "Orig"), app.batch_encode.max_dimension.is_none(), Message::BatchSetMaxDim(None)),
        mode_pill("4K", app.batch_encode.max_dimension == Some(3840), Message::BatchSetMaxDim(Some(3840))),
        mode_pill("2K", app.batch_encode.max_dimension == Some(2048), Message::BatchSetMaxDim(Some(2048))),
        mode_pill("1080p", app.batch_encode.max_dimension == Some(1920), Message::BatchSetMaxDim(Some(1920))),
    ]
    .spacing(5);

    let mut queue_card = column![
        row![
            text(format!(
                "{} {}",
                app.batch_files.len(),
                lang.t("ảnh trong hàng đợi", "images queued")
            ))
            .size(12.5)
            .font(theme::ui_semibold())
            .color(p.text_primary),
            Space::new().width(Length::Fill),
        ],
        queue_controls,
    ]
    .spacing(8);

    if !app.batch_files.is_empty() {
        let mut items_col = column![].spacing(3).padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 0.0,
        });
        for (i, fp) in app.batch_files.iter().enumerate() {
            let fname = fp
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string();
            items_col = items_col.push(
                row![
                    text(fname)
                        .size(11)
                        .font(theme::mono_medium())
                        .color(p.text_secondary)
                        .width(Length::Fill),
                    button(text("×").size(10.5).color(p.text_muted))
                        .padding([1, 5])
                        .style(theme::ghost_button(false))
                        .on_press(Message::BatchRemoveFile(i)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
        if app.batch_files.len() > 5 {
            queue_card = queue_card.push(
                scrollable(items_col)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new().width(4).scroller_width(4),
                    ))
                    .height(Length::Fixed(132.0))
                    .style(theme::glass_scrollable),
            );
        } else {
            queue_card = queue_card.push(items_col);
        }
    }

    let mut scroll_col = column![
        container(queue_card)
            .width(Length::Fill)
            .padding(10)
            .style(theme::inner_glass_card),
        text(lang.t("PRESET NHANH", "QUICK PRESETS"))
            .size(10)
            .font(theme::mono_medium())
            .color(p.text_muted),
        presets_row,
        text(lang.t("ĐỊNH DẠNG ĐẦU RA", "OUTPUT FORMAT"))
            .size(10)
            .font(theme::mono_medium())
            .color(p.text_muted),
        format_row,
        labeled_slider(p, 
            lang.t("Chất lượng", "Quality"),
            format!("{:.0}%", app.batch_encode.quality),
            30.0..=100.0,
            app.batch_encode.quality,
            1.0,
            Message::BatchSetQuality,
        ),
    ]
    .spacing(9)
    .padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 4.0,
        left: 0.0,
    });

    if app.batch_encode.format != OutputFormat::Jpeg {
        scroll_col = scroll_col.push(
            checkbox(app.batch_encode.lossless)
                .label(lang.t("Nén không mất dữ liệu (Lossless)", "Lossless compression"))
                .on_toggle(Message::BatchToggleLossless)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        );
    }

    if app.batch_encode.format == OutputFormat::Avif {
        scroll_col = scroll_col.push(labeled_slider(p, 
            lang.t("Tốc độ AVIF", "AVIF Speed"),
            format!("{}", app.batch_encode.avif_speed),
            2.0..=10.0,
            app.batch_encode.avif_speed as f32,
            1.0,
            |v| Message::BatchSetAvifSpeed(v.round() as u8),
        ));
    }

    scroll_col = scroll_col
        .push(
            text(lang.t("GIỚI HẠN CẠNH DÀI", "MAX DIMENSION"))
                .size(10)
                .font(theme::mono_medium())
                .color(p.text_muted),
        )
        .push(resize_row)
        .push(
            row![
                text(lang.t("Hậu tố tên file", "Filename Suffix"))
                    .size(11.5)
                    .color(p.text_secondary),
                text_input("_min", &app.batch_suffix)
                    .on_input(Message::BatchSetSuffix)
                    .padding([5, 8])
                    .size(11.5)
                    .width(Length::Fixed(110.0))
                    .style(theme::glass_text_input),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .push(
            checkbox(app.batch_apply_develop)
                .label(if app.is_develop_modified() {
                    lang.t(
                        "Áp dụng chỉnh sáng Develop hiện tại (Đang bật)",
                        "Apply active Develop preset (Modified)"
                    )
                } else {
                    lang.t(
                        "Áp dụng chỉnh sáng Develop hiện tại",
                        "Apply active Develop preset"
                    )
                })
                .on_toggle(Message::BatchToggleApplyDevelop)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        )
        .push(
            checkbox(app.batch_encode.strip_metadata)
                .label(lang.t("Xóa sạch EXIF & GPS khi nén", "Strip all EXIF & GPS metadata"))
                .on_toggle(Message::BatchToggleStripMetadata)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        )
        .push(
            checkbox(app.batch_full_raw)
                .label(lang.t("Giải mã RAW đầy đủ Stage-2", "Full RAW Stage-2 demosaic"))
                .on_toggle(Message::BatchToggleFullRaw)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        )
        .push(
            checkbox(app.batch_recursive)
                .label(lang.t("Quét cả thư mục con khi + Thư mục", "Scan subfolders on + Folder"))
                .on_toggle(Message::BatchToggleRecursive)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        )
        .push(
            checkbox(app.batch_overwrite)
                .label(lang.t("Cho phép ghi đè file trùng tên", "Overwrite existing output files"))
                .on_toggle(Message::BatchToggleOverwrite)
                .text_size(11.5)
                .size(15)
                .style(theme::studio_checkbox),
        )
        .push(
            row![
                button(
                    text(match &app.batch_output_dir {
                        Some(d) => format!(
                            "→ {}",
                            d.file_name().and_then(|s| s.to_str()).unwrap_or("Output")
                        ),
                        None => lang.t("Thư mục lưu: Cùng thư mục gốc", "Output: Same as source").to_string(),
                    })
                    .size(11)
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::glass_chip_button(false))
                .on_press(Message::BatchPickOutputDirDialog),
            ]
        );

    if app.has_image() {
        scroll_col = scroll_col.push(
            button(
                row![
                    icons::icon(icons::SPLIT_COMPARE, 13.5, p.text_primary),
                    text(if app.batch_preview_busy {
                        lang.t("Đang nén thử Split...", "Encoding Split Preview...")
                    } else {
                        lang.t("Xem thử nén Split (Ảnh hiện tại)", "Live Split Compression Preview")
                    })
                    .size(11.5)
                    .color(p.text_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(theme::glass_chip_button(false))
            .on_press_maybe((!app.batch_preview_busy).then_some(Message::BatchRunPreview)),
        );
    }

    if let Some((orig, comp, fmt)) = &app.batch_preview_stats {
        let save = if *orig > 0 {
            (1.0 - (*comp as f64 / *orig as f64)) * 100.0
        } else {
            0.0
        };
        scroll_col = scroll_col.push(
            container(
                text(format!(
                    "{fmt}: {} → {} ({:+.1}%)",
                    format_bytes(*orig),
                    format_bytes(*comp),
                    -save
                ))
                .size(11)
                .font(theme::mono_medium())
                .color(p.emerald),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .style(theme::inner_glass_card),
        );
    }

    if let Some(summary) = &app.batch_summary {
        let mut sum_col = column![
            text(format!(
                "{}/{} OK · -{:.1}% ({:.1}s · {}T)",
                summary.succeeded,
                summary.total,
                summary.total_savings_pct,
                summary.total_duration_ms / 1000.0,
                summary.threads_used
            ))
            .size(11.5)
            .font(theme::mono_medium())
            .color(if summary.failed > 0 {
                p.amber
            } else {
                p.emerald
            }),
            text(format!(
                "{} → {}",
                format_bytes(summary.total_original_bytes),
                format_bytes(summary.total_output_bytes)
            ))
            .size(11)
            .color(p.text_secondary),
        ]
        .spacing(3);

        if summary.failed > 0 || summary.cancelled {
            let mut status_parts = Vec::new();
            if summary.failed > 0 {
                status_parts.push(format!("{}: {}", lang.t("Lỗi", "Failed"), summary.failed));
            }
            if summary.cancelled {
                status_parts.push(lang.t("Đã hủy giữa chừng", "Cancelled early").to_string());
            }
            sum_col = sum_col.push(
                text(status_parts.join(" · "))
                    .size(10.5)
                    .font(theme::mono_medium())
                    .color(p.rose),
            );
        }
        for err_line in summary.errors.iter().take(3) {
            sum_col = sum_col.push(
                text(err_line.clone())
                    .size(10)
                    .color(p.rose),
            );
        }

        scroll_col = scroll_col.push(
            container(sum_col)
                .width(Length::Fill)
                .padding(10)
                .style(theme::inner_glass_card),
        );
    }

    let bottom_cta: Element<'_, Message> = if app.batch_busy {
        button(
            container(
                text(format!(
                    "{} ({}/{})",
                    lang.t("Hủy nén", "Cancel"),
                    app.batch_done_count,
                    app.batch_total_count
                ))
                .size(12.5)
                .font(theme::ui_semibold()),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::danger_glass_button)
        .on_press(Message::BatchCancel)
        .into()
    } else {
        button(
            container(
                text(lang.t("Nén hàng loạt (Rayon)", "Run Batch Compress (Rayon)"))
                    .size(13)
                    .font(theme::ui_semibold())
                    .color(p.text_on_cta),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::luminous_white_cta)
        .on_press_maybe((!app.batch_files.is_empty()).then_some(Message::BatchStart))
        .into()
    };

    column![
        header,
        scrollable(scroll_col)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
        bottom_cta,
    ]
    .spacing(10)
    .into()
}

// ── 5. Privacy Shield (Lossless EXIF / GPS Scrubber & Verification Audit) ───

fn view_privacy_shield_card(app: &MinImageApp) -> Element<'_, Message> {
    let lang = app.prefs.lang;
    let p = theme::palette(app.is_light_mode());

    let header = row![
        icons::icon(icons::SHIELD_PRIVACY, 18.0, p.emerald),
        text(lang.t("Privacy Shield · 0 EXIF", "Privacy Shield · 0 EXIF"))
            .size(15)
            .font(theme::ui_semibold())
            .color(p.text_primary),
        Space::new().width(Length::Fill),
        button(icons::icon(icons::WIN_CLOSE, 12.0, p.text_secondary))
            .padding([5, 6])
            .style(theme::ghost_button(false))
            .on_press(Message::ToggleRightPanel),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut col = column![].spacing(10).padding(Padding {
        top: 0.0,
        right: 12.0,
        bottom: 4.0,
        left: 0.0,
    });

    if !app.has_image() {
        col = col.push(
            container(
                text(lang.t(
                    "Mở một ảnh để kiểm tra EXIF/GPS chi tiết, hoặc dùng công cụ Xóa hàng loạt bên dưới.",
                    "Open a photo to inspect EXIF/GPS details, or use the Bulk Privacy Scrubber below."
                ))
                .size(11.5)
                .color(p.text_secondary),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::inner_glass_card),
        );
    }

    if let Some(md) = &app.metadata {
        let (badge_txt, badge_col, badge_bg) = if md.has_gps {
            (
                lang.t("PHÁT HIỆN TỌA ĐỘ GPS", "GPS LOCATION DETECTED"),
                p.amber,
                Color::from_rgba(0.98, 0.72, 0.22, 0.22),
            )
        } else if md.exif_tag_count > 0 || md.has_exif || md.has_xmp || md.has_iptc || md.has_comments {
            (
                lang.t("CÓ METADATA THIẾT BỊ", "DEVICE METADATA PRESENT"),
                p.sapphire,
                Color::from_rgba(0.42, 0.72, 1.0, 0.20),
            )
        } else {
            (
                lang.t("AN TOÀN · 0 EXIF / 0 GPS", "VERIFIED CLEAN · 0 EXIF"),
                p.emerald,
                Color::from_rgba(0.24, 0.78, 0.56, 0.22),
            )
        };

        let mut audit_col = column![
            container(
                text(badge_txt)
                    .size(10.5)
                    .font(theme::mono_medium())
                    .color(badge_col)
            )
            .padding([4, 10])
            .style(theme::badge_pill(badge_bg, badge_col, badge_col)),
            kv_row(p, lang.t("Thẻ EXIF", "EXIF Tags"), format!("{}", md.exif_tag_count)),
            kv_row(p, 
                lang.t("Dung lượng Metadata", "Metadata Size"),
                format_bytes(md.metadata_bytes as u64)
            ),
            kv_row(p, 
                "GPS",
                md.gps_display
                    .clone()
                    .unwrap_or_else(|| lang.t("Không có", "None").to_string())
            ),
            kv_row(p, 
                "XMP / IPTC / COM",
                format!(
                    "{} / {} / {}",
                    if md.has_xmp { lang.t("Có", "Yes") } else { lang.t("Không", "No") },
                    if md.has_iptc { lang.t("Có", "Yes") } else { lang.t("Không", "No") },
                    if md.has_comments { lang.t("Có", "Yes") } else { lang.t("Không", "No") }
                )
            ),
            kv_row(p, 
                lang.t("Hồ sơ màu ICC", "ICC Color Profile"),
                if md.has_icc {
                    format!(
                        "{} ({})",
                        if app.privacy_preserve_icc {
                            lang.t("Giữ nguyên", "Preserved")
                        } else {
                            lang.t("Sẽ xóa", "Will strip")
                        },
                        format_bytes(md.icc_bytes as u64)
                    )
                } else {
                    "sRGB".to_string()
                }
            ),
        ]
        .spacing(6);

        if !md.all_tags.is_empty() {
            let tag_count = md.all_tags.len();
            audit_col = audit_col.push(
                button(
                    text(if app.privacy_show_tags {
                        format!("{} ({tag_count})", lang.t("Ẩn danh sách thẻ EXIF", "Hide EXIF Tag List"))
                    } else {
                        format!("{} ({tag_count})", lang.t("Xem chi tiết thẻ EXIF", "Inspect EXIF Tags"))
                    })
                    .size(11),
                )
                .padding([4, 9])
                .style(theme::glass_chip_button(app.privacy_show_tags))
                .on_press(Message::PrivacyToggleShowTags),
            );
            if app.privacy_show_tags {
                let mut tags_col = column![].spacing(5).padding(Padding {
                    top: 2.0,
                    right: 8.0,
                    bottom: 2.0,
                    left: 0.0,
                });
                for entry in &md.all_tags {
                    tags_col = tags_col.push(
                        column![
                            text(entry.tag.clone())
                                .size(9.5)
                                .font(theme::mono_medium())
                                .color(if entry.is_sensitive {
                                    p.amber
                                } else {
                                    p.text_muted
                                }),
                            text(entry.value.clone())
                                .size(10.5)
                                .font(theme::mono_medium())
                                .color(if entry.is_sensitive {
                                    p.amber
                                } else {
                                    p.text_primary
                                }),
                        ]
                        .spacing(1),
                    );
                }
                if tag_count > 6 {
                    audit_col = audit_col.push(
                        scrollable(tags_col)
                            .direction(scrollable::Direction::Vertical(
                                scrollable::Scrollbar::new().width(4).scroller_width(4),
                            ))
                            .height(Length::Fixed(190.0))
                            .style(theme::glass_scrollable),
                    );
                } else {
                    audit_col = audit_col.push(tags_col);
                }
            }
        }

        if let Some(res) = &app.privacy_last_scrub {
            let out_name = Path::new(&res.output_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&res.output_path);
            audit_col = audit_col.push(
                text(format!(
                    "✓ {} → {} ({}, -{}, {:.1} ms)",
                    if res.verified_clean {
                        lang.t("Đã xác minh 0 EXIF", "Verified 0 EXIF")
                    } else {
                        lang.t("Đã làm sạch", "Cleaned")
                    },
                    out_name,
                    res.mode,
                    format_bytes(res.metadata_removed_bytes.max(0) as u64),
                    res.duration_ms
                ))
                .size(10.5)
                .font(theme::mono_medium())
                .color(p.emerald),
            );
        }

        col = col.push(
            container(audit_col)
                .width(Length::Fill)
                .padding(12)
                .style(theme::inner_glass_card),
        );

        col = col.push(
            button(
                container(
                    text(lang.t("Xuất bản sạch Lossless (_clean)", "Save Lossless Clean Copy"))
                        .size(12.5)
                        .font(theme::ui_semibold())
                        .color(p.text_on_cta),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(theme::luminous_white_cta)
            .on_press_maybe((!app.privacy_busy).then_some(Message::ScrubCurrentFile(false))),
        );

        col = col.push(
            button(
                container(
                    text(lang.t("Xóa EXIF trực tiếp trên file gốc", "Scrub Original File In-Place"))
                        .size(11.5)
                        .color(p.text_primary),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::glass_chip_button(false))
            .on_press_maybe((!app.privacy_busy).then_some(Message::ScrubCurrentFile(true))),
        );
    }

    // Shared ICC profile option — ALWAYS available (both when viewing a photo AND from Home for Bulk Scrubber)
    col = col.push(
        checkbox(app.privacy_preserve_icc)
            .label(lang.t("Giữ nguyên hồ sơ màu ICC", "Preserve ICC color profile"))
            .on_toggle(Message::PrivacyTogglePreserveIcc)
            .text_size(11.5)
            .size(15)
            .style(theme::studio_checkbox),
    );

    // Bulk multi-file lossless EXIF/GPS scrubber
    let ok_count = app
        .privacy_bulk_results
        .iter()
        .filter(|r| r.as_ref().is_ok_and(|s| s.verified_clean))
        .count();
    let err_count = app
        .privacy_bulk_results
        .iter()
        .filter(|r| r.is_err())
        .count();

    let mut bulk_header = row![
        text(lang.t("XÓA EXIF HÀNG LOẠT (RAYON)", "BULK PRIVACY SCRUBBER"))
            .size(10)
            .font(theme::mono_medium())
            .color(p.text_muted),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if !app.privacy_bulk_files.is_empty() {
        bulk_header = bulk_header.push(
            button(text("×").size(11))
                .padding([2, 7])
                .style(theme::danger_glass_button)
                .on_press(Message::PrivacyClearFiles),
        );
    }

    let mut bulk_card = column![
        bulk_header,
        text(format!(
            "{} {}",
            app.privacy_bulk_files.len(),
            lang.t("ảnh đã chọn", "files selected")
        ))
        .size(12)
        .color(p.text_primary),
    ]
    .spacing(8);

    if !app.privacy_bulk_files.is_empty() {
        let mut bulk_items = column![].spacing(3).padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 0.0,
        });
        for (i, fp) in app.privacy_bulk_files.iter().enumerate() {
            let fname = fp
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string();
            bulk_items = bulk_items.push(
                row![
                    text(fname)
                        .size(11)
                        .font(theme::mono_medium())
                        .color(p.text_secondary)
                        .width(Length::Fill),
                    button(text("×").size(10.5).color(p.text_muted))
                        .padding([1, 5])
                        .style(theme::ghost_button(false))
                        .on_press(Message::PrivacyRemoveFile(i)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
        if app.privacy_bulk_files.len() > 5 {
            bulk_card = bulk_card.push(
                scrollable(bulk_items)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new().width(4).scroller_width(4),
                    ))
                    .height(Length::Fixed(124.0))
                    .style(theme::glass_scrollable),
            );
        } else {
            bulk_card = bulk_card.push(bulk_items);
        }
    }

    bulk_card = bulk_card
        .push(
            checkbox(app.privacy_bulk_overwrite)
                .label(lang.t("Ghi đè trực tiếp trên file gốc", "Overwrite original files in-place"))
                .on_toggle(Message::PrivacyToggleBulkOverwrite)
                .text_size(11)
                .size(14)
                .style(theme::studio_checkbox),
        )
        .push(
            row![
                button(text(lang.t("Chọn ảnh...", "Pick Files...")).size(11.5))
                    .padding([7, 11])
                    .style(theme::glass_chip_button(false))
                    .on_press(Message::PrivacyPickFilesDialog),
                button(text(lang.t("Xóa sạch tất cả", "Scrub All")).size(11.5))
                    .width(Length::Fill)
                    .padding([7, 11])
                    .style(theme::emerald_glass_pill)
                    .on_press_maybe(
                        (!app.privacy_bulk_files.is_empty() && !app.privacy_busy)
                            .then_some(Message::PrivacyRunBulk)
                    ),
            ]
            .spacing(6),
        );

    if !app.privacy_bulk_results.is_empty() {
        bulk_card = bulk_card.push(
            text(format!(
                "✓ {ok_count}/{} {}",
                app.privacy_bulk_results.len(),
                lang.t("ảnh đã sạch 0 EXIF / 0 GPS", "verified 0 EXIF / 0 GPS")
            ))
            .size(11)
            .font(theme::mono_medium())
            .color(p.emerald),
        );
        if err_count > 0 {
            bulk_card = bulk_card.push(
                text(format!(
                    "⚠ {err_count} {}",
                    lang.t("file gặp lỗi khi xóa metadata", "files failed to scrub")
                ))
                .size(10.5)
                .color(p.rose),
            );
        }
    }

    col = col.push(
        container(bulk_card)
            .width(Length::Fill)
            .padding(12)
            .style(theme::inner_glass_card),
    );

    column![
        header,
        scrollable(col)
            .height(Length::Fill)
            .style(theme::glass_scrollable),
    ]
    .spacing(10)
    .into()
}

// ── Shared Clean Primitives ─────────────────────────────────────────────────

fn labeled_slider<'a>(
    p: theme::StudioPalette,
    label: &'a str,
    val_text: String,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        row![
            text(label).size(12).color(p.text_primary),
            Space::new().width(Length::Fill),
            text(val_text)
                .size(11)
                .font(theme::mono_medium())
                .color(p.text_secondary),
        ]
        .align_y(Alignment::Center),
        slider(range, value, on_change)
            .step(step)
            .width(Length::Fill)
            .style(theme::aero_slider),
    ]
    .spacing(4)
    .into()
}

fn mode_pill<'a>(label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
    button(
        container(text(label).size(11.5))
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 8])
    .style(theme::glass_chip_button(active))
    .on_press(msg)
    .into()
}

fn kv_row<'a>(p: theme::StudioPalette, k: &'a str, v: String) -> Element<'a, Message> {
    row![
        text(k).size(11.5).color(p.text_muted),
        Space::new().width(Length::Fill),
        text(v)
            .size(11.5)
            .font(theme::mono_medium())
            .color(p.text_primary),
    ]
    .align_y(Alignment::Center)
    .into()
}
