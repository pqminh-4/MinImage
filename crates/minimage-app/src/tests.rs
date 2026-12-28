use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::canvas;
use minimage_core::ai::session::AiSessionManager;
use minimage_core::ai::sharpen_sr::SharpenMode;
use minimage_core::batch::encoder::{EncodeOptions, OutputFormat};
use minimage_core::cache::frame_cache::FrameCache;
use minimage_core::cache::prefetch::PrefetchManager;
use minimage_core::decoder::types::{DecodeStage, DecodedFrame, ImageFormatKind};
use minimage_core::folder::FolderItemEntry;
use minimage_core::gpu::engine::{CropStraightenParams, DevelopParams, MatteCompositeOptions};
use parking_lot::Mutex;

use crate::app::{camera_transform_orientation, update};
use crate::i18n::{AppPrefs, Lang, ThemeMode};
use crate::state::{
    BackendServices, BatchPreset, CropAspectPreset, DockTool, Message, MinImageApp, ModalKind,
    OpenImageResult, SettingsTab, UpdateStatus,
};
use crate::viewport::camera::SpringCamera;

fn make_test_frame(path: &str, w: u32, h: u32) -> Arc<DecodedFrame> {
    Arc::new(DecodedFrame {
        image_id: format!("test_{path}"),
        path: PathBuf::from(path),
        format: ImageFormatKind::Png,
        width: w,
        height: h,
        original_width: w,
        original_height: h,
        bit_depth: 8,
        color_space: "sRGB".to_string(),
        has_alpha: true,
        stage: DecodeStage::Stage2Full,
        decoder_name: "test".to_string(),
        decode_ms: 1.0,
        file_size: (w as u64) * (h as u64) * 4,
        rgba: Arc::new(vec![200u8; (w as usize) * (h as usize) * 4]),
        raw_bayer: None,
        icc_profile: None,
    })
}

fn make_test_app() -> MinImageApp {
    let services = Arc::new(BackendServices {
        frame_cache: Arc::new(Mutex::new(FrameCache::new(128))),
        thumb_cache: None,
        prefetch: Arc::new(PrefetchManager::new()),
        gpu_engine: Arc::new(Mutex::new(None)),
        ai_sessions: Arc::new(Mutex::new(AiSessionManager::new())),
        models_dir: std::env::temp_dir().join("minimage_test_models"),
    });

    MinImageApp {
        services,
        window_id: None,
        win_size: (1280.0, 800.0),
        is_fullscreen: false,
        tray_available: true,
        recent_verified: Vec::new(),
        prefs: AppPrefs {
            lang: Lang::En,
            theme_mode: ThemeMode::Dark,
            keep_in_tray: true,
            full_bleed_cover: false,
            cache_budget_mb: 256,
            recent_files: Vec::new(),
            auto_check_updates: true,
            last_update_check_unix: 0,
            skipped_update_version: None,
        },
        started_at: Instant::now(),
        last_tick_at: None,
        estimated_fps: 60,

        current_path: None,
        base_frame: None,
        after_frame: None,
        after_label: None,
        frame_seq: 0,
        open_seq: 0,
        folder_seq: 0,
        psd_seq: 0,
        matte_seq: 0,
        matte_inflight: false,
        matte_dirty: false,
        ai_seq: 0,
        batch_preview_seq: 0,
        batch_preview_busy: false,
        scrub_seq: 0,
        histogram_seq: 0,
        is_decoding: false,
        is_raw_stage2_pending: false,
        metadata: None,
        histogram: None,
        histogram_cache: canvas::Cache::new(),
        psd_layers: Vec::new(),
        folder_dir: None,
        folder_entries: Vec::new(),
        folder_index: 0,
        thumb_handles: HashMap::new(),
        thumb_inflight: HashSet::new(),
        thumb_failed: HashSet::new(),

        camera: SpringCamera::default(),
        develop: DevelopParams::default(),
        crop: CropStraightenParams::default(),
        crop_editing: false,
        crop_aspect: CropAspectPreset::Free,
        split_active: false,
        split_x: 0.5,
        clipping_warn: false,

        active_tool: DockTool::Viewer,
        right_panel_open: false,
        show_filmstrip: false,
        show_more_popover: false,
        modal: None,
        pending_delete: None,
        settings_tab: SettingsTab::DefaultApps,
        show_all_42_formats: false,
        command_query: String::new(),
        command_selected_idx: 0,
        toast: None,
        toast_seq: 0,

        gpu_info: None,
        assoc_report: None,

        ai_models: Vec::new(),
        ai_downloading: HashMap::new(),
        ai_download_cancels: HashMap::new(),
        cutout_model_id: "bg_u2netp".to_string(),
        matte_opts: MatteCompositeOptions::default(),
        last_cutout_mask: None,
        sharpen_mode: SharpenMode::Sharpen1x,
        sharpen_strength: 0.85,
        ai_busy: false,
        pending_ai_unload: false,
        ai_progress: None,
        ai_cancel: None,
        ai_provider_badge: String::new(),
        ai_prefer_directml: true,
        ai_last_ms: None,

        batch_files: Vec::new(),
        batch_encode: EncodeOptions::default(),
        batch_output_dir: None,
        batch_suffix: String::new(),
        batch_overwrite: false,
        batch_recursive: false,
        batch_full_raw: true,
        batch_apply_develop: false,
        batch_busy: false,
        batch_done_count: 0,
        batch_total_count: 0,
        batch_summary: None,
        batch_cancel: None,
        batch_preview_stats: None,

        privacy_bulk_files: Vec::new(),
        privacy_preserve_icc: true,
        privacy_bulk_overwrite: false,
        privacy_show_tags: false,
        privacy_busy: false,
        privacy_last_scrub: None,
        privacy_bulk_results: Vec::new(),

        update_status: UpdateStatus::Idle,
        update_cancel: None,

        qa_capture_path: None,
    }
}

#[test]
fn test_spring_camera_cover_clamp_and_hidpi_100_percent() {
    let mut cam = SpringCamera::default();
    cam.set_viewport_size(1920.0, 1080.0);
    cam.set_image_size(16, 16); // Tiny 16x16 icon -> unclamped cover would be 120x!
    assert!(
        cam.compute_cover_scale() <= SpringCamera::MAX_SCALE,
        "Cover scale must never exceed MAX_SCALE"
    );

    // HiDPI 2.0 scale factor -> 1:1 physical pixel zoom reports exact 100%
    cam.dpr = 2.0;
    cam.set_image_size(1000, 800);
    cam.actual_pixels_smooth();
    cam.scale = cam.target_scale;
    assert_eq!(cam.zoom_percent(), 100);
    assert!((cam.scale - 0.5).abs() < 1e-4);

    // refit_current_mode_smooth preserves full_bleed_cover flag
    cam.full_bleed_cover = true;
    cam.refit_current_mode_smooth();
    assert!(cam.full_bleed_cover);
    assert!((cam.target_scale - cam.compute_cover_scale()).abs() < 1e-4);
}

#[test]
fn test_camera_transform_orientation_matches_wgsl_shader_for_all_8_states() {
    use minimage_core::decoder::orientation::apply_exif_orientation;

    // 3x2 asymmetric test image with distinct RGBA values at every pixel (x, y)
    let w = 3u32;
    let h = 2u32;
    let mut src = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            src.extend_from_slice(&[(x * 70 + 10) as u8, (y * 100 + 20) as u8, (x + y * 3) as u8, 255]);
        }
    }

    // Verify ALL 8 (rotation_deg, flip_h) pairs match aero_viewport.wgsl::screen_px_to_img_uv pixel-for-pixel!
    let mut seen_orientations = HashSet::new();
    for &deg in &[0.0f32, 90.0, 180.0, 270.0] {
        for &flip_h in &[false, true] {
            let orient = camera_transform_orientation(deg, flip_h);
            seen_orientations.insert(orient);

            let (out_w, out_h, baked) = apply_exif_orientation(src.clone(), w, h, orient);
            let rad = deg.to_radians();
            let cs = (-rad).cos();
            let sn = (-rad).sin();
            let flip_sign = if flip_h { -1.0f32 } else { 1.0f32 };

            for sy in 0..out_h {
                for sx in 0..out_w {
                    // Exact mirror of aero_viewport.wgsl::screen_px_to_img_uv
                    let rel_x = ((sx as f32 + 0.5) - out_w as f32 * 0.5) * flip_sign;
                    let rel_y = (sy as f32 + 0.5) - out_h as f32 * 0.5;
                    let rot_x = rel_x * cs - rel_y * sn;
                    let rot_y = rel_x * sn + rel_y * cs;
                    let u = rot_x / w as f32 + 0.5;
                    let v = rot_y / h as f32 + 0.5;
                    let ix = (u * w as f32).floor().clamp(0.0, (w - 1) as f32) as u32;
                    let iy = (v * h as f32).floor().clamp(0.0, (h - 1) as f32) as u32;

                    let s_idx = ((iy * w + ix) * 4) as usize;
                    let d_idx = ((sy * out_w + sx) * 4) as usize;
                    assert_eq!(
                        &baked[d_idx..d_idx + 4],
                        &src[s_idx..s_idx + 4],
                        "Mismatch at deg={deg}, flip_h={flip_h}, orient={orient}, screen=({sx},{sy})"
                    );
                }
            }
        }
    }
    assert_eq!(seen_orientations.len(), 8, "Must cover all 8 unique EXIF orientations 1..=8");
}

#[test]
fn test_export_target_frame_prefers_after_frame_even_during_split() {
    let mut app = make_test_app();
    let base = make_test_frame("base.png", 64, 64);
    let after = make_test_frame("cutout.png", 64, 64);
    app.base_frame = Some((1, Arc::clone(&base)));
    app.after_frame = Some((2, Arc::clone(&after)));
    app.split_active = true;

    let exported = app.export_target_frame().expect("export target");
    assert_eq!(exported.image_id, after.image_id);
}

#[test]
fn test_modal_locks_all_viewer_shortcuts_and_confirm_delete_flow() {
    let mut app = make_test_app();
    let p = PathBuf::from("photo1.png");
    app.current_path = Some(p.clone());
    app.base_frame = Some((1, make_test_frame("photo1.png", 100, 100)));
    app.folder_entries = vec![
        FolderItemEntry {
            path: PathBuf::from("photo1.png"),
            file_name: "photo1.png".to_string(),
            extension: "PNG".to_string(),
            file_size: 100,
        },
        FolderItemEntry {
            path: PathBuf::from("photo2.png"),
            file_name: "photo2.png".to_string(),
            extension: "PNG".to_string(),
            file_size: 100,
        },
    ];
    app.folder_index = 0;

    // Open Settings modal -> Delete and ArrowRight MUST be ignored
    app.modal = Some(ModalKind::Settings);
    let del_ev = keyboard::Event::KeyPressed {
        key: Key::Named(Named::Delete),
        modified_key: Key::Named(Named::Delete),
        physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let _ = update(&mut app, Message::KeyEvent(del_ev.clone()));
    assert_eq!(app.modal, Some(ModalKind::Settings));
    assert!(app.pending_delete.is_none());

    let right_ev = keyboard::Event::KeyPressed {
        key: Key::Named(Named::ArrowRight),
        modified_key: Key::Named(Named::ArrowRight),
        physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let _ = update(&mut app, Message::KeyEvent(right_ev));
    assert_eq!(app.folder_index, 0);

    // Close modal -> plain Delete opens ConfirmDelete modal (never deletes blindly)
    app.modal = None;
    let _ = update(&mut app, Message::KeyEvent(del_ev));
    assert_eq!(app.modal, Some(ModalKind::ConfirmDelete));
    assert_eq!(app.pending_delete, Some(p));
}

#[test]
fn test_optimistic_step_photo_and_stale_decode_rejection() {
    let mut app = make_test_app();
    app.folder_entries = vec![
        FolderItemEntry {
            path: PathBuf::from("a.png"),
            file_name: "a.png".to_string(),
            extension: "PNG".to_string(),
            file_size: 10,
        },
        FolderItemEntry {
            path: PathBuf::from("b.png"),
            file_name: "b.png".to_string(),
            extension: "PNG".to_string(),
            file_size: 10,
        },
        FolderItemEntry {
            path: PathBuf::from("c.png"),
            file_name: "c.png".to_string(),
            extension: "PNG".to_string(),
            file_size: 10,
        },
    ];
    app.folder_index = 0;

    // Two consecutive StepPhoto(+1) calls before decode completes must advance 0 -> 1 -> 2
    let _ = update(&mut app, Message::StepPhoto(1));
    assert_eq!(app.folder_index, 1);
    let seq_b = app.open_seq;

    let _ = update(&mut app, Message::StepPhoto(1));
    assert_eq!(app.folder_index, 2);
    let seq_c = app.open_seq;
    assert!(seq_c > seq_b);

    // Stale decode completion for b.png (old open_seq) must be ignored!
    let _ = update(
        &mut app,
        Message::ImageDecoded(
            seq_b,
            Ok(OpenImageResult {
                path: PathBuf::from("b.png"),
                frame: make_test_frame("b.png", 64, 64),
                has_stage2_raw: false,
                psd_layers: None,
            }),
        ),
    );
    assert!(
        app.base_frame.is_none(),
        "Stale ImageDecoded with outdated open_seq must be dropped"
    );
}

#[test]
fn test_batch_presets_and_format_reset_lossless_cleanly() {
    let mut app = make_test_app();
    let _ = update(&mut app, Message::BatchApplyPreset(BatchPreset::LosslessPng));
    assert_eq!(app.batch_encode.format, OutputFormat::Png);
    assert!(app.batch_encode.lossless);

    // Switching to Social2k must clear lossless flag!
    let _ = update(&mut app, Message::BatchApplyPreset(BatchPreset::Social2k));
    assert_eq!(app.batch_encode.format, OutputFormat::Webp);
    assert!(!app.batch_encode.lossless);
    assert_eq!(app.batch_encode.max_dimension, Some(2048));

    // Selecting PNG -> lossless true, then switching format to WebP -> lossless false!
    let _ = update(&mut app, Message::BatchSetFormat(OutputFormat::Png));
    assert!(app.batch_encode.lossless);
    let _ = update(&mut app, Message::BatchSetFormat(OutputFormat::Webp));
    assert!(!app.batch_encode.lossless);
}

#[test]
fn test_updater_skip_version_and_manual_override() {
    use minimage_core::updater::{UpdateCheckOutcome, UpdateReleaseInfo, WindowsInstallerAsset};

    let mut app = make_test_app();
    let sample_info = UpdateReleaseInfo {
        version: "2.1.0".to_string(),
        published_at: "2026-12-20T09:00:00Z".to_string(),
        min_supported_version: None,
        notes_vi: "- Tinh nang moi".to_string(),
        notes_en: "- New feature".to_string(),
        release_page_url: "https://github.com/pqminh-4/MinImage/releases/tag/v2.1.0".to_string(),
        windows_x64: WindowsInstallerAsset {
            url: "https://github.com/pqminh-4/MinImage/releases/download/v2.1.0/MinImage_2.1.0_x64-setup.exe".to_string(),
            sha256: "b".repeat(64),
            size_bytes: 23_000_000,
            file_name: "MinImage_2.1.0_x64-setup.exe".to_string(),
        },
        signature_ed25519: None,
    };

    // Background auto-check finds 2.1.0 -> shows subtle badge without forcefully opening modal
    let _ = update(
        &mut app,
        Message::UpdateCheckFinished {
            manual: false,
            result: Ok(UpdateCheckOutcome::Available(sample_info.clone())),
        },
    );
    assert!(matches!(app.update_status, UpdateStatus::Available(_)));
    assert_eq!(app.modal, None);

    // User skips 2.1.0 -> auto-check must stay Idle silently
    let _ = update(&mut app, Message::SkipUpdateVersion("2.1.0".to_string()));
    assert!(matches!(app.update_status, UpdateStatus::Idle));
    let _ = update(
        &mut app,
        Message::UpdateCheckFinished {
            manual: false,
            result: Ok(UpdateCheckOutcome::Available(sample_info.clone())),
        },
    );
    assert!(matches!(app.update_status, UpdateStatus::Idle));

    // Manual check MUST override skipped version and open Update modal directly!
    let _ = update(
        &mut app,
        Message::UpdateCheckFinished {
            manual: true,
            result: Ok(UpdateCheckOutcome::Available(sample_info)),
        },
    );
    assert!(matches!(app.update_status, UpdateStatus::Available(_)));
    assert_eq!(app.modal, Some(ModalKind::Update));
}

#[test]
fn test_go_home_and_close_to_tray_reset_photo_and_release_cache() {
    let mut app = make_test_app();
    let f1 = make_test_frame("vacation.jpg", 256, 256);
    let f2 = make_test_frame("cutout.png", 256, 256);

    // Populate active photo, AI after-frame, right panel, filmstrip, and LRU frame cache
    app.current_path = Some(PathBuf::from("vacation.jpg"));
    app.base_frame = Some((1, Arc::clone(&f1)));
    app.after_frame = Some((2, Arc::clone(&f2)));
    app.right_panel_open = true;
    app.active_tool = DockTool::AiCutout;
    app.show_filmstrip = true;
    app.split_active = true;
    app.services.frame_cache.lock().insert_path(Arc::clone(&f1));
    assert_eq!(app.services.frame_cache.lock().stats().0, 1);

    // 1. GoHome (or Ctrl+W) clears active photo & panels cleanly while keeping frame_cache warm
    let seq_before = app.open_seq;
    let _ = update(&mut app, Message::GoHome);
    assert!(!app.has_image());
    assert!(app.current_path.is_none());
    assert!(app.after_frame.is_none());
    assert!(!app.right_panel_open);
    assert!(!app.show_filmstrip);
    assert!(!app.split_active);
    assert_eq!(app.active_tool, DockTool::Viewer);
    assert!(app.open_seq > seq_before);
    assert_eq!(
        app.services.frame_cache.lock().stats().0,
        1,
        "GoHome should keep LRU cache warm for instant reopen from Recent Files"
    );

    // 2. Re-load a photo + open a modal, then close to System Tray (×)
    app.current_path = Some(PathBuf::from("vacation.jpg"));
    app.base_frame = Some((3, Arc::clone(&f1)));
    app.right_panel_open = true;
    app.modal = Some(ModalKind::Settings);
    app.prefs.keep_in_tray = true;
    app.tray_available = true;
    app.window_id = Some(iced::window::Id::unique());

    let _ = update(&mut app, Message::CloseWindowRequested);
    assert!(!app.has_image(), "Closing to tray must reset active photo to Home");
    assert!(!app.right_panel_open);
    assert_eq!(app.modal, None);
    assert_eq!(
        app.services.frame_cache.lock().stats().0,
        0,
        "Closing to tray must flush cached 4K RGBA frames to free RAM"
    );
    assert_eq!(app.services.frame_cache.lock().stats().1, 0);
}

#[test]
fn test_theme_toggle_recent_verified_and_privacy_bulk_queue_management() {
    let mut app = make_test_app();
    assert!(!app.is_light_mode());

    let _ = update(&mut app, Message::ToggleThemeMode);
    assert!(app.is_light_mode());
    let _ = update(&mut app, Message::ToggleThemeMode);
    assert!(!app.is_light_mode());

    // Background-verified recent files list populates cleanly without disk I/O in view()
    let recent = vec![PathBuf::from("one.jpg"), PathBuf::from("two.png")];
    let _ = update(&mut app, Message::RecentFilesVerified(recent.clone()));
    assert_eq!(app.recent_verified, recent);

    // Privacy Shield bulk queue supports picking, removing individual items, and clearing
    let _ = update(
        &mut app,
        Message::PrivacyFilesPicked(vec![
            PathBuf::from("a.jpg"),
            PathBuf::from("b.jpg"),
            PathBuf::from("c.jpg"),
        ]),
    );
    assert_eq!(app.privacy_bulk_files.len(), 3);

    let _ = update(&mut app, Message::PrivacyRemoveFile(1));
    assert_eq!(
        app.privacy_bulk_files,
        vec![PathBuf::from("a.jpg"), PathBuf::from("c.jpg")]
    );

    let _ = update(&mut app, Message::PrivacyClearFiles);
    assert!(app.privacy_bulk_files.is_empty());
    assert!(app.privacy_bulk_results.is_empty());
}

#[test]
fn test_ai_cutout_cancel_lifecycle_and_crop_straighten_and_batch_develop() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let mut app = make_test_app();
    let f = make_test_frame("landscape.jpg", 1600, 900);
    app.current_path = Some(PathBuf::from("landscape.jpg"));
    app.base_frame = Some((1, f));

    // 1. Crop & Straighten aspect preset (1:1 on 1600x900) centers 900x900 square
    let _ = update(&mut app, Message::SetCropAspect(CropAspectPreset::Square1x1));
    assert!(app.crop_editing);
    assert!(app.is_crop_modified());
    assert_eq!(app.crop.output_dimensions(1600, 900), (900, 900));

    let _ = update(&mut app, Message::SetStraightenDeg(4.5));
    assert!((app.crop.straighten_deg - 4.5).abs() < 1e-4);

    let _ = update(&mut app, Message::ResetCrop);
    assert!(!app.crop_editing);
    assert!(!app.is_crop_modified());

    // 2. Batch Lab Develop preset toggle
    assert!(!app.batch_apply_develop);
    let _ = update(&mut app, Message::BatchToggleApplyDevelop(true));
    assert!(app.batch_apply_develop);

    // 3. AI Cutout Cancel flag + deferred unload on busy lock
    let cancel_flag = Arc::new(AtomicBool::new(false));
    app.ai_busy = true;
    app.ai_cancel = Some(Arc::clone(&cancel_flag));
    let _ = update(&mut app, Message::CancelAiJob);
    assert!(cancel_flag.load(Ordering::SeqCst));

    // Hold ai_sessions lock while closing to tray -> must set pending_ai_unload = true cleanly!
    app.prefs.keep_in_tray = true;
    app.tray_available = true;
    app.window_id = Some(iced::window::Id::unique());
    let svc = Arc::clone(&app.services);
    let held_guard = svc.ai_sessions.lock();
    let _ = update(&mut app, Message::CloseWindowRequested);
    assert!(
        app.pending_ai_unload,
        "Busy ai_sessions lock during tray close must schedule deferred unload"
    );
    drop(held_guard);

    // Stale AiRemoveBgDone arriving after Home reset must execute deferred unload cleanly
    let _ = update(
        &mut app,
        Message::AiRemoveBgDone(0, PathBuf::from("landscape.jpg"), Err("Cancelled".to_string())),
    );
    assert!(!app.pending_ai_unload);
}
