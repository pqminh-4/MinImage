use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use iced::futures::SinkExt;
use iced::keyboard;
use iced::widget::{canvas, image as iced_image, operation, shader, Id, Stack};
use iced::{event, stream, window, Element, Length, Subscription, Task};
use minimage_core::ai::models::{
    delete_installed_model, download_model_with_progress, import_local_model, list_model_statuses,
    AiDownloadProgress, AiTaskKind,
};
use minimage_core::ai::remove_bg::run_remove_bg_mask;
use minimage_core::ai::session::AiSessionManager;
use minimage_core::ai::sharpen_sr::{optical_unsharp_mask, run_ai_sharpen_sr, SharpenMode};
use minimage_core::batch::encoder::{encode_rgba_buffer, EncodeOptions, OutputFormat};
use minimage_core::batch::pipeline::{run_batch_pipeline, BatchJobConfig};
use minimage_core::cache::frame_cache::FrameCache;
use minimage_core::cache::prefetch::PrefetchManager;
use minimage_core::cache::thumb_cache::ThumbCache;
use minimage_core::decoder::format::{is_supported_image_path, SUPPORTED_EXTENSIONS};
use minimage_core::decoder::orientation::apply_exif_orientation;
use minimage_core::decoder::psd_fast::{inspect_psd_layers, render_psd_with_visibility};
use minimage_core::decoder::raw_pipeline::develop_raw_stage2_full;
use minimage_core::decoder::types::{DecodeStage, DecodedFrame, ImageFormatKind};
use minimage_core::decoder::{decode_bytes_fast, decode_file_fast, resize_rgba_simd};
use minimage_core::folder::{collect_folder_images, scan_folder_entries_fast};
use minimage_core::gpu::engine::{
    apply_crop_straighten_cpu, apply_develop_cpu, composite_matte_cpu, compute_histogram_cpu,
    CropStraightenParams, DevelopParams, GpuEngine, MatteCompositeOptions,
};
use minimage_core::metadata::reader::inspect_metadata_file;
use minimage_core::metadata::scrubber::{scrub_file, scrub_files_batch, ScrubOptions};
use minimage_core::platform::clipboard::copy_clean_rgba_to_clipboard;
use minimage_core::platform::file_assoc::{
    ensure_registered_if_needed, inspect_file_association_status, prompt_native_default_picker,
    register_and_open_minimage_default_apps, unregister_minimage_associations,
};
use minimage_core::platform::shell::{move_to_recycle_bin, reveal_in_explorer};
use minimage_core::updater::{
    active_manifest_url, check_for_update, cleanup_stale_installers,
    download_installer_with_progress, is_auto_check_due, launch_silent_installer,
    open_release_page, updates_dir, UpdateCheckOutcome, UpdateDownloadProgress,
};
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::i18n::{format_bytes, AppPrefs, ThemeMode};
use crate::state::{
    AiCutoutDonePayload, AiSharpenDonePayload, AiSharpenStreamEvent, BackendServices, BatchPreset,
    BatchStreamEvent, CompressionPreviewPayload, CropAspectPreset, DockTool, ExternalSignal,
    Message, MinImageApp, ModalKind, ModelDownloadStreamEvent, OpenImageResult, SettingsTab,
    UpdateDownloadStreamEvent, UpdateStatus,
};
use crate::viewport::camera::SpringCamera;
use crate::viewport::shader_widget::{AeroViewportProgram, ViewportEvent};
use crate::views;
use crate::views::modals::build_command_entries;
use crate::win_frame;

/// Global startup handoff for external Named Pipe / Tray signals and CLI launch config.
pub static EXTERNAL_RX: OnceLock<Mutex<Option<UnboundedReceiver<ExternalSignal>>>> =
    OnceLock::new();
pub static INITIAL_LAUNCH: OnceLock<InitialLaunchConfig> = OnceLock::new();

#[derive(Debug, Clone, Default)]
pub struct InitialLaunchConfig {
    pub initial_image: Option<PathBuf>,
    pub post_update: bool,
    pub qa_capture_path: Option<PathBuf>,
    pub qa_open_tool: Option<DockTool>,
    pub qa_open_modal: Option<ModalKind>,
    pub qa_full_bleed: bool,
    pub qa_light_mode: Option<bool>,
    pub tray_available: bool,
}

pub fn boot() -> (MinImageApp, Task<Message>) {
    let mut prefs = AppPrefs::load();
    let launch = INITIAL_LAUNCH.get().cloned().unwrap_or_default();
    if let Some(is_light) = launch.qa_light_mode {
        prefs.theme_mode = if is_light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
    }

    let frame_cache = Arc::new(Mutex::new(FrameCache::new(prefs.cache_budget_mb)));
    let thumb_cache = ThumbCache::open(&minimage_core::thumb_cache_db_path())
        .ok()
        .map(Arc::new);
    let models_dir = minimage_core::models_dir();
    let ai_models = list_model_statuses(&models_dir);

    let services = Arc::new(BackendServices {
        frame_cache,
        thumb_cache,
        prefetch: Arc::new(PrefetchManager::new()),
        gpu_engine: Arc::new(Mutex::new(None)),
        ai_sessions: Arc::new(Mutex::new(AiSessionManager::new())),
        models_dir,
    });

    let camera = SpringCamera {
        full_bleed_cover: prefs.full_bleed_cover || launch.qa_full_bleed,
        ..Default::default()
    };

    let initial_tool = launch.qa_open_tool.unwrap_or(DockTool::Viewer);
    let right_panel_open = launch.qa_open_tool.is_some();
    let initial_cutout_id = ai_models
        .iter()
        .find(|m| m.task == AiTaskKind::RemoveBg && m.installed)
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "bg_u2netp".to_string());

    let app = MinImageApp {
        services: Arc::clone(&services),
        window_id: None,
        win_size: (1380.0, 860.0),
        is_fullscreen: false,
        tray_available: launch.tray_available,
        recent_verified: Vec::new(),
        prefs,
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

        camera,
        develop: DevelopParams::default(),
        crop: CropStraightenParams::default(),
        crop_editing: false,
        crop_aspect: CropAspectPreset::Free,
        split_active: false,
        split_x: 0.5,
        clipping_warn: false,

        active_tool: initial_tool,
        right_panel_open,
        show_filmstrip: false,
        show_more_popover: false,
        modal: launch.qa_open_modal,
        pending_delete: None,
        settings_tab: SettingsTab::DefaultApps,
        show_all_42_formats: false,
        command_query: String::new(),
        command_selected_idx: 0,
        toast: None,
        toast_seq: 0,

        gpu_info: None,
        assoc_report: None,

        ai_models,
        ai_downloading: HashMap::new(),
        ai_download_cancels: HashMap::new(),
        cutout_model_id: initial_cutout_id,
        matte_opts: MatteCompositeOptions {
            backdrop_mode: 3, // AI Bokeh default matching Demo 3!
            edge_feather: 0.72,
            edge_shift: 0.0,
            decontaminate: 0.65,
            // Studio light gradient matching backdrop_thumbs.rs cyclorama preview
            backdrop_a: [0.94, 0.95, 0.97, 1.0],
            backdrop_b: [0.76, 0.80, 0.86, 1.0],
            bokeh_radius: 12.0,
        },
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

        qa_capture_path: launch.qa_capture_path.clone(),
    };

    let mut startup_tasks = vec![
        window::oldest().map(Message::WindowIdResolved),
        // Async DX12 GPU compute engine warmup — NEVER blocks window creation or first photo!
        {
            let svc = Arc::clone(&services);
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || match GpuEngine::new() {
                        Ok(eng) => {
                            let info = eng.info.clone();
                            *svc.gpu_engine.lock() = Some(Arc::new(eng));
                            info
                        }
                        Err(err) => {
                            let mut probed = minimage_core::gpu::probe::probe_gpu_engine();
                            probed.available = false;
                            probed.error = Some(err);
                            probed
                        }
                    })
                    .await
                    .unwrap_or_else(|e| {
                        let mut probed = minimage_core::gpu::probe::probe_gpu_engine();
                        probed.available = false;
                        probed.error = Some(e.to_string());
                        probed
                    })
                },
                Message::GpuReady,
            )
        },
        // Non-blocking 0.05 ms Windows 11 42-format/21-RAW registration check
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let _ = ensure_registered_if_needed();
                    inspect_file_association_status()
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::AssocReportLoaded,
        ),
    ];

    let mut app = app;

    if !app.prefs.recent_files.is_empty() {
        startup_tasks.push(spawn_verify_recent_files(app.prefs.recent_files.clone()));
    }

    if let Some(path) = launch.initial_image {
        startup_tasks.push(Task::done(Message::OpenPath(path)));
    }

    if launch.post_update {
        startup_tasks.push(Task::perform(
            async {
                let _ = tokio::task::spawn_blocking(cleanup_stale_installers).await;
            },
            |_| Message::ClosePopovers,
        ));
        let updated_msg = format!(
            "✓ {} v{}!",
            app.prefs.lang.t("Đã cập nhật thành công lên MinImage", "Successfully updated to MinImage"),
            env!("CARGO_PKG_VERSION")
        );
        startup_tasks.push(notify_toast(&mut app, updated_msg, false));
    } else if launch.qa_capture_path.is_some() && launch.qa_open_modal == Some(ModalKind::Update) {
        // Immediate check when running visual QA on the Update modal with local mock manifest
        startup_tasks.push(Task::done(Message::CheckForUpdatesManual));
    } else if app.prefs.auto_check_updates
        && launch.qa_capture_path.is_none()
        && is_auto_check_due(app.prefs.last_update_check_unix, now_unix_secs())
    {
        // Delay 2.5s so auto-update check has 0 ms impact on the 50 ms startup path!
        startup_tasks.push(Task::perform(
            async {
                tokio::time::sleep(Duration::from_millis(2500)).await;
            },
            |_| Message::AutoCheckUpdateTrigger,
        ));
    }

    if launch.qa_capture_path.is_some() {
        startup_tasks.push(Task::perform(
            async {
                tokio::time::sleep(Duration::from_millis(1200)).await;
            },
            |_| Message::QaCaptureTrigger,
        ));
    }

    (app, Task::batch(startup_tasks))
}

pub fn title(app: &MinImageApp) -> String {
    match &app.base_frame {
        Some((_, f)) => {
            let name = f
                .path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Image");
            format!("{name} — MinImage")
        }
        None => "MinImage".to_string(),
    }
}

pub fn theme(app: &MinImageApp) -> iced::Theme {
    if app.is_light_mode() {
        iced::Theme::Light
    } else {
        iced::Theme::Dark
    }
}

pub fn subscription(app: &MinImageApp) -> Subscription<Message> {
    let mut subs = vec![
        window::events().map(|(id, ev)| Message::WindowEvent(id, ev)),
        event::listen_with(|ev, status, _win| {
            if status == event::Status::Captured {
                return None;
            }
            if let iced::Event::Keyboard(kev) = ev {
                Some(Message::KeyEvent(kev))
            } else {
                None
            }
        }),
        Subscription::run(external_signals_stream).map(Message::External),
    ];

    // Zero idle GPU wakeups: only subscribe to vsync frames while spring camera animates!
    if app.camera.is_animating() {
        subs.push(window::frames().map(Message::AnimationTick));
    }

    Subscription::batch(subs)
}

fn external_signals_stream() -> impl iced::futures::Stream<Item = ExternalSignal> {
    stream::channel(32, async |mut output| {
        let maybe_rx = EXTERNAL_RX.get().and_then(|m| m.lock().take());
        if let Some(mut rx) = maybe_rx {
            while let Some(sig) = rx.recv().await {
                if output.send(sig).await.is_err() {
                    break;
                }
            }
        } else {
            // Keep channel dormant cleanly
            std::future::pending::<()>().await;
        }
    })
}

pub fn update(app: &mut MinImageApp, message: Message) -> Task<Message> {
    // Auto-clear expired toasts after 4 seconds on any interaction
    if let Some(t) = &app.toast {
        if t.created_at.elapsed() > Duration::from_secs(4) {
            app.toast = None;
        }
    }

    match message {
        // ── Window & Lifecycle ─────────────────────────────────────────────
        Message::WindowIdResolved(id) => {
            app.window_id = id;
            if let Some(win_id) = id {
                return Task::batch([
                    window::scale_factor(win_id).map(Message::ScaleFactorResolved),
                    win_frame::sync_window_chrome(win_id, app.is_light_mode(), || {
                        Message::ChromeSynced
                    }),
                ]);
            }
            Task::none()
        }
        Message::ChromeSynced => Task::none(),
        Message::ScaleFactorResolved(dpr) => {
            app.camera.dpr = dpr.max(1.0);
            Task::none()
        }
        Message::WindowEvent(id, ev) => {
            app.window_id = Some(id);
            match ev {
                window::Event::Resized(sz) => {
                    app.win_size = (sz.width, sz.height);
                    let was_fit = app.camera.is_at_fit_or_cover();
                    app.camera.set_viewport_size(sz.width, sz.height);
                    if was_fit && app.has_image() {
                        app.camera.fit_immediate();
                    }
                    window::scale_factor(id).map(Message::ScaleFactorResolved)
                }
                window::Event::FileDropped(path) => {
                    // Smart Drag & Drop: route into active Batch Lab or Privacy Shield queue when open!
                    if app.right_panel_open && app.active_tool == DockTool::BatchLab {
                        let recursive = app.batch_recursive;
                        return Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    if path.is_dir() {
                                        collect_folder_images(&path, recursive)
                                    } else if is_supported_image_path(&path) {
                                        vec![path]
                                    } else {
                                        Vec::new()
                                    }
                                })
                                .await
                                .unwrap_or_default()
                            },
                            Message::BatchFilesPicked,
                        );
                    }
                    if app.right_panel_open
                        && app.active_tool == DockTool::PrivacyShield
                        && path.is_file()
                        && is_supported_image_path(&path)
                    {
                        return update(app, Message::PrivacyFilesPicked(vec![path]));
                    }
                    update(app, Message::OpenPath(path))
                }
                window::Event::CloseRequested => update(app, Message::CloseWindowRequested),
                _ => Task::none(),
            }
        }
        Message::External(sig) => match sig {
            ExternalSignal::OpenPath(path) => {
                let mut tasks = vec![Task::done(Message::OpenPath(path))];
                if let Some(id) = app.window_id {
                    tasks.push(window::set_mode(id, window::Mode::Windowed));
                    tasks.push(window::minimize(id, false));
                    tasks.push(window::gain_focus(id));
                }
                Task::batch(tasks)
            }
            ExternalSignal::FocusWindow => {
                if let Some(id) = app.window_id {
                    Task::batch([
                        window::set_mode(id, window::Mode::Windowed),
                        window::minimize(id, false),
                        window::gain_focus(id),
                    ])
                } else {
                    Task::none()
                }
            }
            ExternalSignal::ExitApp => iced::exit(),
        },
        Message::DragWindow => app
            .window_id
            .map(window::drag)
            .unwrap_or_else(Task::none),
        Message::MinimizeWindow => app
            .window_id
            .map(|id| window::minimize(id, true))
            .unwrap_or_else(Task::none),
        Message::ToggleMaximizeWindow => app
            .window_id
            .map(window::toggle_maximize)
            .unwrap_or_else(Task::none),
        Message::ToggleFullscreen => {
            app.is_fullscreen = !app.is_fullscreen;
            let mode = if app.is_fullscreen {
                window::Mode::Fullscreen
            } else {
                window::Mode::Windowed
            };
            app.window_id
                .map(|id| window::set_mode(id, mode))
                .unwrap_or_else(Task::none)
        }
        Message::GoHome => {
            reset_to_home(app, false);
            spawn_verify_recent_files(app.prefs.recent_files.clone())
        }
        Message::CloseWindowRequested => {
            // Truly hide to System Tray (`Mode::Hidden`) when Instant-Wake & tray icon are active;
            // reset to Home & release decoded image/AI RAM so reopening MinImage starts fresh on the Welcome screen.
            if app.prefs.keep_in_tray && app.tray_available {
                if let Some(id) = app.window_id {
                    reset_to_home(app, true);
                    app.is_fullscreen = false;
                    return window::set_mode(id, window::Mode::Hidden);
                }
            }
            iced::exit()
        }
        Message::ForceQuit => iced::exit(),

        Message::AnimationTick(now) => {
            let dt = app
                .last_tick_at
                .map(|prev| now.duration_since(prev).as_secs_f32())
                .unwrap_or(1.0 / 120.0);
            app.last_tick_at = Some(now);
            if dt > 0.0005 && dt < 0.25 {
                let inst_fps = (1.0 / dt).clamp(30.0, 240.0);
                app.estimated_fps = ((app.estimated_fps as f32 * 0.85) + (inst_fps * 0.15))
                    .round() as u32;
            }
            let still = app.camera.step(dt);
            if !still {
                app.last_tick_at = None;
            }
            Task::none()
        }

        // ── Keyboard Shortcuts ─────────────────────────────────────────────
        Message::KeyEvent(kev) => handle_keyboard(app, kev),

        // ── Background Warmups ─────────────────────────────────────────────
        Message::GpuReady(info) => {
            app.gpu_info = Some(info);
            Task::none()
        }
        Message::AssocReportLoaded(res) => {
            match res {
                Ok(report) => app.assoc_report = Some(report),
                Err(e) if app.modal == Some(ModalKind::Settings) => {
                    return notify_toast(app, e, true);
                }
                Err(e) => tracing::warn!("File assoc inspection failed: {e}"),
            }
            Task::none()
        }
        Message::AiModelsLoaded(models) => {
            app.ai_models = models;
            // Ensure selected cutout model points to an installed RemoveBg model if one exists
            let cur_installed = app
                .ai_models
                .iter()
                .any(|m| m.id == app.cutout_model_id && m.installed);
            if !cur_installed {
                if let Some(first_bg) = app
                    .ai_models
                    .iter()
                    .find(|m| m.task == AiTaskKind::RemoveBg && m.installed)
                {
                    app.cutout_model_id = first_bg.id.clone();
                }
            }
            Task::none()
        }
        Message::RecentFilesVerified(valid) => {
            app.recent_verified = valid;
            Task::none()
        }

        // ── Viewport Interaction ───────────────────────────────────────────
        Message::Viewport(vev) => match vev {
            ViewportEvent::ZoomAtCursor { x, y, multiplier } => {
                app.camera.zoom_at_cursor(x, y, multiplier);
                app.last_tick_at = Some(Instant::now());
                Task::none()
            }
            ViewportEvent::PanDelta { dx, dy } => {
                app.camera.pan_by(dx, dy);
                Task::none()
            }
            ViewportEvent::SplitDrag { ratio } => {
                app.split_x = ratio;
                Task::none()
            }
            ViewportEvent::DoubleClick { x, y } => {
                app.camera.toggle_double_click(x, y);
                app.last_tick_at = Some(Instant::now());
                Task::none()
            }
            ViewportEvent::ViewportResized { width, height } => {
                let was_fit = app.camera.is_at_fit_or_cover();
                app.win_size = (width, height);
                app.camera.set_viewport_size(width, height);
                if was_fit && app.has_image() {
                    app.camera.fit_immediate();
                }
                Task::none()
            }
            ViewportEvent::ClickCanvasOutsidePopovers => {
                app.show_more_popover = false;
                Task::none()
            }
            ViewportEvent::CropRectChanged {
                left,
                top,
                right,
                bottom,
            } => {
                app.crop.left = left;
                app.crop.top = top;
                app.crop.right = right;
                app.crop.bottom = bottom;
                app.crop = app.crop.sanitized();
                app.crop_aspect = CropAspectPreset::Free;
                Task::none()
            }
        },
        Message::CycleFitMode => {
            if app.camera.full_bleed_cover {
                app.camera.fit_smooth();
            } else if (app.camera.target_scale - app.camera.compute_fit_scale()).abs() < 0.04 {
                app.camera.cover_smooth();
            } else {
                app.camera.fit_smooth();
            }
            app.last_tick_at = Some(Instant::now());
            Task::none()
        }
        Message::ZoomActual100 => {
            app.camera.actual_pixels_smooth();
            app.last_tick_at = Some(Instant::now());
            Task::none()
        }
        Message::ZoomStep(mult) => {
            let (w, h) = app.win_size;
            app.camera.zoom_at_cursor(w * 0.5, h * 0.5, mult);
            app.last_tick_at = Some(Instant::now());
            Task::none()
        }
        Message::RotateCw => {
            app.camera.rotation_deg = (app.camera.rotation_deg + 90.0) % 360.0;
            app.camera.refit_current_mode_smooth();
            app.last_tick_at = Some(Instant::now());
            app.show_more_popover = false;
            Task::none()
        }
        Message::FlipHorizontal => {
            app.camera.flip_h = !app.camera.flip_h;
            app.show_more_popover = false;
            Task::none()
        }
        Message::ToggleSplitCompare => {
            app.split_active = !app.split_active;
            Task::none()
        }
        Message::ToggleClippingWarn => {
            app.clipping_warn = !app.clipping_warn;
            Task::none()
        }

        // ── File Dialogs & Ultra-Fast Image Decode (<15 ms) ────────────────
        Message::PickImageDialog => {
            app.show_more_popover = false;
            let lang = app.prefs.lang;
            Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .add_filter(
                            lang.t("Ảnh & Camera RAW (42 định dạng)", "Images & Camera RAW (42 Formats)"),
                            SUPPORTED_EXTENSIONS,
                        )
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                |opt| match opt {
                    Some(p) => Message::OpenPath(p),
                    None => Message::ClosePopovers,
                },
            )
        }
        Message::PickFolderDialog => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .pick_folder()
                    .await
                    .and_then(|h| {
                        let entries = scan_folder_entries_fast(h.path());
                        entries.first().map(|e| e.path.clone())
                    })
            },
            |opt| match opt {
                Some(p) => Message::OpenPath(p),
                None => Message::ClosePopovers,
            },
        ),
        Message::OpenPath(path) => {
            // Handle folder paths cleanly (Explorer "Browse Folder in MinImage", CLI dir, Drag & Drop folder)
            if path.is_dir() {
                let lang = app.prefs.lang;
                let dir = path;
                app.folder_seq += 1;
                let fseq = app.folder_seq;
                return Task::perform(
                    async move {
                        let entries = tokio::task::spawn_blocking(move || {
                            scan_folder_entries_fast(&dir)
                        })
                        .await
                        .unwrap_or_default();
                        (fseq, entries)
                    },
                    move |(seq, entries)| {
                        if let Some(first) = entries.first() {
                            Message::OpenPath(first.path.clone())
                        } else {
                            let _ = seq;
                            Message::CopyCleanDone(Err(lang
                                .t(
                                    "Không tìm thấy ảnh được hỗ trợ trong thư mục này",
                                    "No supported images found in this folder",
                                )
                                .to_string()))
                        }
                    },
                );
            }

            app.open_seq += 1;
            let req_seq = app.open_seq;
            app.is_decoding = true;
            app.is_raw_stage2_pending = false;
            app.show_more_popover = false;
            if app.modal == Some(ModalKind::CommandPalette) {
                app.modal = None;
            }
            app.after_frame = None;
            app.after_label = None;
            app.split_active = false;
            app.metadata = None;
            app.histogram = None;
            app.privacy_last_scrub = None;
            app.batch_preview_stats = None;
            app.batch_preview_busy = false;
            app.last_cutout_mask = None;
            app.matte_inflight = false;
            app.matte_dirty = false;
            app.psd_layers.clear();
            app.develop = DevelopParams::default();
            app.crop = CropStraightenParams::default();
            app.crop_editing = false;
            app.crop_aspect = CropAspectPreset::Free;

            let svc = Arc::clone(&app.services);
            let path_clone = path.clone();
            let same_folder = path
                .parent()
                .map(|p| {
                    app.folder_dir
                        .as_ref()
                        .is_some_and(|cur| cur.eq_ignore_ascii_case(p))
                })
                .unwrap_or(false);

            let decode_task = Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || {
                        // 1. Sub-millisecond RAM LRU cache hit check
                        let cached = svc.frame_cache.lock().get_by_path(&path_clone);
                        let (frame, has_stage2_raw) = if let Some(f) = cached {
                            let is_raw_s1 = f.format == ImageFormatKind::Raw
                                && f.stage == DecodeStage::Stage1Preview;
                            (f, is_raw_s1)
                        } else {
                            let (decoded, stage2) = decode_file_fast(&path_clone)?;
                            let arc = Arc::new(decoded);
                            svc.frame_cache.lock().insert_path(Arc::clone(&arc));
                            (arc, stage2)
                        };

                        let psd_layers = if frame.format == ImageFormatKind::Psd {
                            std::fs::read(&path_clone)
                                .ok()
                                .and_then(|b| inspect_psd_layers(&b).ok())
                        } else {
                            None
                        };

                        Ok(OpenImageResult {
                            path: path_clone,
                            frame,
                            has_stage2_raw,
                            psd_layers,
                        })
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    (req_seq, res)
                },
                |(seq, r)| Message::ImageDecoded(seq, r),
            );

            // Scan sibling folder in parallel WITHOUT blocking first frame!
            let mut batch = vec![decode_task];
            if !same_folder {
                if let Some(dir) = path.parent().map(|p| p.to_path_buf()) {
                    app.folder_seq += 1;
                    let fseq = app.folder_seq;
                    let dir_clone = dir.clone();
                    batch.push(Task::perform(
                        async move {
                            let entries = tokio::task::spawn_blocking(move || {
                                scan_folder_entries_fast(&dir_clone)
                            })
                            .await
                            .unwrap_or_default();
                            (fseq, dir, entries)
                        },
                        |(seq, d, e)| Message::FolderScanned(seq, d, e),
                    ));
                }
            }
            Task::batch(batch)
        }
        Message::ImageDecoded(req_seq, res) => {
            // Discard stale out-of-order decode completions when rapidly stepping photos!
            if req_seq != app.open_seq {
                return Task::none();
            }
            app.is_decoding = false;
            match res {
                Ok(out) => {
                    let fid = app.next_frame_id();
                    app.current_path = Some(out.path.clone());
                    if app.qa_capture_path.is_none() {
                        app.prefs.record_recent(&out.path.to_string_lossy());
                    }
                    app.recent_verified
                        .retain(|p| !p.eq_ignore_ascii_case(&out.path));
                    app.recent_verified.insert(0, out.path.clone());
                    app.recent_verified.truncate(6);
                    app.camera.set_image_size(out.frame.width, out.frame.height);
                    app.camera.set_viewport_size(app.win_size.0, app.win_size.1);
                    app.camera.rotation_deg = 0.0;
                    app.camera.flip_h = false;
                    app.camera.fit_immediate();
                    app.base_frame = Some((fid, Arc::clone(&out.frame)));
                    app.is_raw_stage2_pending = out.has_stage2_raw;
                    if let Some(layers) = out.psd_layers {
                        app.psd_layers = layers;
                    }

                    // Update folder index & trigger neighbor prefetch
                    if let Some(idx) = app
                        .folder_entries
                        .iter()
                        .position(|e| e.path.eq_ignore_ascii_case(&out.path))
                    {
                        app.folder_index = idx;
                        schedule_neighbor_prefetch(app);
                    }

                    let mut followups = Vec::new();

                    // Async Metadata & EXIF/GPS audit
                    let meta_path = out.path.clone();
                    let meta_ret_path = out.path.clone();
                    followups.push(Task::perform(
                        async move {
                            let res = tokio::task::spawn_blocking(move || {
                                inspect_metadata_file(&meta_path)
                            })
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()));
                            (meta_ret_path, res)
                        },
                        |(p, r)| Message::MetadataReady(p, Box::new(r)),
                    ));

                    // Async Histogram (GPU DX12 compute or CPU SIMD fallback)
                    followups.push(spawn_histogram_task(app, Arc::clone(&out.frame), false));

                    // Async Stage-2 Full 14/16-bit RAW DX12 Malvar-He-Cutler / Non-Bayer Demosaic!
                    if out.has_stage2_raw {
                        let raw_path = out.path.clone();
                        let raw_ret_path = out.path.clone();
                        let svc_r = Arc::clone(&app.services);
                        let orig_meta = Arc::clone(&out.frame);
                        followups.push(Task::perform(
                            async move {
                                let res = tokio::task::spawn_blocking(move || {
                                    let started = Instant::now();
                                    let bytes =
                                        std::fs::read(&raw_path).map_err(|e| e.to_string())?;
                                    let gpu_opt = svc_r.gpu_engine.lock().clone();
                                    let (out_full, bayer_opt) =
                                        develop_raw_stage2_full(gpu_opt.as_deref(), &bytes, 0.0)?;
                                    let full = Arc::new(DecodedFrame {
                                        image_id: orig_meta.image_id.clone(),
                                        path: raw_path.clone(),
                                        format: ImageFormatKind::Raw,
                                        width: out_full.width,
                                        height: out_full.height,
                                        original_width: out_full.width,
                                        original_height: out_full.height,
                                        rgba: Arc::new(out_full.rgba),
                                        stage: DecodeStage::Stage2Full,
                                        decode_ms: started.elapsed().as_secs_f64() * 1000.0,
                                        decoder_name: out_full.decoder_name.to_string(),
                                        bit_depth: out_full.bit_depth,
                                        color_space: "sRGB".to_string(),
                                        has_alpha: false,
                                        file_size: orig_meta.file_size,
                                        raw_bayer: bayer_opt,
                                        icc_profile: None,
                                    });
                                    svc_r.frame_cache.lock().insert_path(Arc::clone(&full));
                                    Ok(full)
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()));
                                (req_seq, raw_ret_path, res)
                            },
                            |(seq, p, r)| Message::RawStage2Ready(seq, p, r),
                        ));
                    }

                    // Preload filmstrip thumbs if visible
                    if app.show_filmstrip {
                        followups.push(request_visible_thumbs(app));
                    }

                    Task::batch(followups)
                }
                Err(err) => notify_toast(app, err, true),
            }
        }
        Message::RawStage2Ready(req_seq, p, res) => {
            if req_seq != app.open_seq
                || !app
                    .current_path
                    .as_ref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(&p))
            {
                return Task::none();
            }
            app.is_raw_stage2_pending = false;
            match res {
                Ok(full) => {
                    let was_fit = app.camera.is_at_fit_or_cover();
                    let old_w = app.camera.img_w.max(1.0);
                    let fid = app.next_frame_id();
                    app.camera.set_image_size(full.width, full.height);
                    if was_fit {
                        app.camera.fit_immediate();
                    } else {
                        // Preserve exact visual framing when full-res sensor replaces lower-res preview!
                        let ratio = old_w / (full.width.max(1) as f32);
                        app.camera.scale =
                            (app.camera.scale * ratio).clamp(SpringCamera::MIN_SCALE, SpringCamera::MAX_SCALE);
                        app.camera.target_scale = (app.camera.target_scale * ratio)
                            .clamp(SpringCamera::MIN_SCALE, SpringCamera::MAX_SCALE);
                    }
                    app.base_frame = Some((fid, Arc::clone(&full)));
                    spawn_histogram_task(app, full, app.is_develop_modified())
                }
                Err(err) => {
                    tracing::warn!("RAW Stage-2 demosaic failed for {}: {err}", p.display());
                    let lang = app.prefs.lang;
                    notify_toast(
                        app,
                        format!(
                            "{}: {err}",
                            lang.t("RAW Stage-2 dùng bản xem trước", "RAW Stage-2 fallback to preview")
                        ),
                        true,
                    )
                }
            }
        }
        Message::MetadataReady(path, res) => {
            if app.current_path.as_ref().is_some_and(|p| p.eq_ignore_ascii_case(&path)) {
                app.metadata = (*res).ok();
            }
            Task::none()
        }
        Message::HistogramReady(hseq, hist) => {
            if hseq == app.histogram_seq {
                app.histogram = Some(hist);
                app.histogram_cache.clear();
            }
            Task::none()
        }
        Message::FolderScanned(fseq, dir, entries) => {
            if fseq != app.folder_seq {
                return Task::none();
            }
            // Clear stale thumbnails from previous folder to prevent unbounded RAM growth
            if app
                .folder_dir
                .as_ref()
                .is_none_or(|prev| !prev.eq_ignore_ascii_case(&dir))
            {
                app.thumb_handles.clear();
                app.thumb_inflight.clear();
                app.thumb_failed.clear();
            }
            app.folder_dir = Some(dir);
            app.folder_entries = entries;
            if let Some(cur) = &app.current_path {
                if let Some(idx) = app
                    .folder_entries
                    .iter()
                    .position(|e| e.path.eq_ignore_ascii_case(cur))
                {
                    app.folder_index = idx;
                }
            }
            schedule_neighbor_prefetch(app);
            if app.show_filmstrip {
                return request_visible_thumbs(app);
            }
            Task::none()
        }
        Message::ThumbLoaded(path, res) => {
            app.thumb_inflight.remove(&path);
            match res {
                Ok((w, h, rgba)) => {
                    let handle = iced_image::Handle::from_rgba(w, h, rgba);
                    app.thumb_handles.insert(path, handle);
                }
                Err(_) => {
                    app.thumb_failed.insert(path);
                }
            }
            Task::none()
        }
        Message::StepPhoto(delta) => {
            let len = app.folder_entries.len();
            if len <= 1 {
                return Task::none();
            }
            let next_idx = ((app.folder_index as isize + delta).rem_euclid(len as isize)) as usize;
            // Optimistic update so rapid repeated ArrowRight/Left steps smoothly without stalling!
            app.folder_index = next_idx;
            let next_path = app.folder_entries[next_idx].path.clone();
            update(app, Message::OpenPath(next_path))
        }
        Message::RevealInExplorer => {
            app.show_more_popover = false;
            if let Some(p) = &app.current_path {
                if let Err(e) = reveal_in_explorer(p) {
                    return notify_toast(app, e, true);
                }
            }
            Task::none()
        }
        Message::RequestDeleteCurrent => {
            app.show_more_popover = false;
            let Some(path) = app.current_path.clone() else {
                return Task::none();
            };
            app.pending_delete = Some(path);
            app.modal = Some(ModalKind::ConfirmDelete);
            Task::none()
        }
        Message::ConfirmDeleteCurrent => {
            app.modal = None;
            let target = app.pending_delete.take().or_else(|| app.current_path.clone());
            let Some(path) = target else {
                return Task::none();
            };
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        move_to_recycle_bin(&path)?;
                        Ok(path)
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::RecycleDone,
            )
        }
        Message::MoveCurrentToRecycleBin => {
            app.show_more_popover = false;
            app.pending_delete = None;
            let Some(path) = app.current_path.clone() else {
                return Task::none();
            };
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        move_to_recycle_bin(&path)?;
                        Ok(path)
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::RecycleDone,
            )
        }
        Message::RecycleDone(res) => match res {
            Ok(deleted) => {
                let was_current = app
                    .current_path
                    .as_ref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(&deleted));
                app.services.frame_cache.lock().remove_path(&deleted);
                app.thumb_handles.retain(|k, _| !k.eq_ignore_ascii_case(&deleted));
                app.batch_files.retain(|p| !p.eq_ignore_ascii_case(&deleted));
                app.privacy_bulk_files
                    .retain(|p| !p.eq_ignore_ascii_case(&deleted));
                app.recent_verified
                    .retain(|p| !p.eq_ignore_ascii_case(&deleted));
                let deleted_str = deleted.to_string_lossy().to_string();
                let prev_len = app.prefs.recent_files.len();
                app.prefs
                    .recent_files
                    .retain(|p| !p.eq_ignore_ascii_case(&deleted_str));
                if app.prefs.recent_files.len() != prev_len {
                    app.prefs.save();
                }
                app.folder_entries
                    .retain(|e| !e.path.eq_ignore_ascii_case(&deleted));
                let lang = app.prefs.lang;
                let toast_task = notify_toast(
                    app,
                    lang.t("Đã chuyển ảnh vào Thùng rác", "Moved photo to Recycle Bin"),
                    false,
                );
                if !was_current {
                    return toast_task;
                }
                if let Some(next) = app
                    .folder_entries
                    .get(app.folder_index.min(app.folder_entries.len().saturating_sub(1)))
                {
                    let p = next.path.clone();
                    return Task::batch([toast_task, update(app, Message::OpenPath(p))]);
                } else {
                    app.current_path = None;
                    app.base_frame = None;
                    app.after_frame = None;
                    app.after_label = None;
                    app.split_active = false;
                    app.is_raw_stage2_pending = false;
                    app.metadata = None;
                    app.histogram = None;
                    app.histogram_cache.clear();
                    app.psd_layers.clear();
                    app.last_cutout_mask = None;
                    app.privacy_last_scrub = None;
                    app.batch_preview_stats = None;
                    app.folder_index = 0;
                }
                toast_task
            }
            Err(e) => notify_toast(app, e, true),
        },

        // ── Navigation & Panels ────────────────────────────────────────────
        Message::SelectDockTool(tool) => {
            app.show_more_popover = false;
            if app.active_tool == tool && app.right_panel_open {
                app.right_panel_open = false;
            } else {
                app.active_tool = tool;
                app.right_panel_open = true;
            }
            Task::none()
        }
        Message::ToggleRightPanel => {
            app.right_panel_open = !app.right_panel_open;
            app.show_more_popover = false;
            Task::none()
        }
        Message::ToggleFilmstrip => {
            app.show_filmstrip = !app.show_filmstrip;
            app.show_more_popover = false;
            if app.show_filmstrip {
                return request_visible_thumbs(app);
            }
            Task::none()
        }
        Message::ToggleMorePopover => {
            app.show_more_popover = !app.show_more_popover;
            Task::none()
        }
        Message::ClosePopovers => {
            app.show_more_popover = false;
            Task::none()
        }
        Message::OpenModal(kind) => {
            app.modal = Some(kind);
            app.show_more_popover = false;
            app.command_query.clear();
            app.command_selected_idx = 0;
            match kind {
                ModalKind::Settings => Task::perform(
                    async {
                        tokio::task::spawn_blocking(inspect_file_association_status)
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::AssocReportLoaded,
                ),
                ModalKind::AiModels => {
                    let dir = app.services.models_dir.clone();
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || list_model_statuses(&dir))
                                .await
                                .unwrap_or_default()
                        },
                        Message::AiModelsLoaded,
                    )
                }
                ModalKind::CommandPalette => operation::focus(Id::new("cmd_palette_input")),
                ModalKind::ConfirmDelete | ModalKind::Update => Task::none(),
            }
        }
        Message::OpenSettingsOnTab(tab) => {
            app.settings_tab = tab;
            update(app, Message::OpenModal(ModalKind::Settings))
        }
        Message::CloseModal => {
            app.modal = None;
            app.pending_delete = None;
            Task::none()
        }
        Message::SelectSettingsTab(t) => {
            app.settings_tab = t;
            Task::none()
        }
        Message::ToggleLanguage => {
            app.prefs.lang = app.prefs.lang.toggle();
            app.prefs.save();
            crate::tray::update_language(app.prefs.lang);
            Task::none()
        }
        Message::ToggleThemeMode => {
            app.prefs.theme_mode = app.prefs.theme_mode.toggle();
            app.prefs.save();
            app.histogram_cache.clear();
            if let Some(win_id) = app.window_id {
                return win_frame::sync_window_chrome(win_id, app.is_light_mode(), || {
                    Message::ChromeSynced
                });
            }
            Task::none()
        }

        // ── Live DX12 Non-Destructive Develop ──────────────────────────────
        Message::SetExposure(v) => {
            app.develop.exposure = v;
            refresh_live_histogram(app)
        }
        Message::SetContrast(v) => {
            app.develop.contrast = v;
            refresh_live_histogram(app)
        }
        Message::SetHighlights(v) => {
            app.develop.highlights = v;
            refresh_live_histogram(app)
        }
        Message::SetShadows(v) => {
            app.develop.shadows = v;
            refresh_live_histogram(app)
        }
        Message::SetTemperature(v) => {
            app.develop.temperature = v;
            refresh_live_histogram(app)
        }
        Message::SetTint(v) => {
            app.develop.tint = v;
            refresh_live_histogram(app)
        }
        Message::SetSaturation(v) => {
            app.develop.saturation = v;
            refresh_live_histogram(app)
        }
        Message::SetVibrance(v) => {
            app.develop.vibrance = v;
            refresh_live_histogram(app)
        }
        Message::SetVignette(v) => {
            app.develop.vignette = v;
            refresh_live_histogram(app)
        }
        Message::ResetDevelop => {
            app.develop = DevelopParams::default();
            refresh_live_histogram(app)
        }
        Message::ToggleCropMode => {
            if !app.has_image() {
                return Task::none();
            }
            app.crop_editing = !app.crop_editing;
            if app.crop_editing {
                app.active_tool = DockTool::Viewer;
                app.right_panel_open = true;
                app.split_active = false;
            }
            Task::none()
        }
        Message::SetStraightenDeg(deg) => {
            app.crop.straighten_deg = deg.clamp(-45.0, 45.0);
            Task::none()
        }
        Message::SetCropAspect(preset) => {
            app.crop_aspect = preset;
            if let (Some(target_ratio), Some((_, frame))) = (preset.ratio(), &app.base_frame) {
                let img_w = frame.width.max(1) as f32;
                let img_h = frame.height.max(1) as f32;
                let img_ratio = img_w / img_h;
                let (cw, ch) = if img_ratio > target_ratio {
                    (target_ratio / img_ratio, 1.0)
                } else {
                    (1.0, img_ratio / target_ratio)
                };
                let ml = (1.0 - cw) * 0.5;
                let mt = (1.0 - ch) * 0.5;
                app.crop.left = ml;
                app.crop.top = mt;
                app.crop.right = 1.0 - ml;
                app.crop.bottom = 1.0 - mt;
                app.crop = app.crop.sanitized();
                app.crop_editing = true;
            }
            Task::none()
        }
        Message::ResetCrop => {
            app.crop = CropStraightenParams::default();
            app.crop_aspect = CropAspectPreset::Free;
            app.crop_editing = false;
            Task::none()
        }
        Message::TogglePsdLayer(idx) => {
            if let Some(layer) = app.psd_layers.iter_mut().find(|l| l.index == idx) {
                layer.visible = !layer.visible;
            }
            let Some(path) = app.current_path.clone() else {
                return Task::none();
            };
            app.psd_seq += 1;
            let pseq = app.psd_seq;
            let ret_path = path.clone();
            let visible: Vec<usize> = app
                .psd_layers
                .iter()
                .filter(|l| l.visible)
                .map(|l| l.index)
                .collect();
            let base_meta = app.base_frame.as_ref().map(|(_, f)| Arc::clone(f));
            Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || {
                        let started = Instant::now();
                        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                        let out = render_psd_with_visibility(&bytes, &visible)?;
                        let file_size = base_meta.as_ref().map(|f| f.file_size).unwrap_or(0);
                        let image_id = base_meta
                            .as_ref()
                            .map(|f| f.image_id.clone())
                            .unwrap_or_else(|| "psd".to_string());
                        Ok(Arc::new(DecodedFrame {
                            image_id,
                            path,
                            format: ImageFormatKind::Psd,
                            width: out.width,
                            height: out.height,
                            original_width: out.width,
                            original_height: out.height,
                            rgba: Arc::new(out.rgba),
                            stage: DecodeStage::Stage2Full,
                            decode_ms: started.elapsed().as_secs_f64() * 1000.0,
                            decoder_name: out.decoder_name.to_string(),
                            bit_depth: out.bit_depth,
                            color_space: "sRGB".to_string(),
                            has_alpha: out.has_alpha,
                            file_size,
                            raw_bayer: None,
                            icc_profile: None,
                        }))
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    (pseq, ret_path, res)
                },
                |(seq, p, r)| Message::PsdRendered(seq, p, r),
            )
        }
        Message::PsdRendered(pseq, path, res) => {
            if pseq != app.psd_seq
                || !app
                    .current_path
                    .as_ref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(&path))
            {
                return Task::none();
            }
            match res {
                Ok(frame) => {
                    let fid = app.next_frame_id();
                    app.base_frame = Some((fid, Arc::clone(&frame)));
                    spawn_histogram_task(app, frame, app.is_develop_modified())
                }
                Err(e) => notify_toast(app, e, true),
            }
        }

        // ── Clean 0-EXIF Clipboard Copy & Save PNG ─────────────────────────
        Message::CopyCleanToClipboard => {
            let Some(frame) = app.export_target_frame().cloned() else {
                return Task::none();
            };
            let dev = app.develop.clone();
            let dev_modified = app.is_develop_modified();
            let crop = app.crop;
            let orientation = camera_transform_orientation(app.camera.rotation_deg, app.camera.flip_h);
            let svc = Arc::clone(&app.services);
            let lang = app.prefs.lang;

            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        let pixels = bake_develop_if_needed(&svc, &frame, &dev, dev_modified);
                        let (cw, ch, cropped_px): (u32, u32, Cow<'_, [u8]>) = if !crop.is_identity()
                        {
                            let (nw, nh, out) =
                                apply_crop_straighten_cpu(&pixels, frame.width, frame.height, &crop);
                            (nw, nh, Cow::Owned(out))
                        } else {
                            (frame.width, frame.height, pixels)
                        };
                        let (w, h, final_px): (u32, u32, Cow<'_, [u8]>) = if orientation > 1 {
                            let (nw, nh, rot) = apply_exif_orientation(
                                cropped_px.into_owned(),
                                cw,
                                ch,
                                orientation,
                            );
                            (nw, nh, Cow::Owned(rot))
                        } else {
                            (cw, ch, cropped_px)
                        };
                        copy_clean_rgba_to_clipboard(w, h, &final_px)?;
                        Ok(lang
                            .t(
                                "Đã Copy ảnh sạch (0 EXIF / 0 GPS) vào Clipboard!",
                                "Copied clean image (0 EXIF / 0 GPS) to Clipboard!",
                            )
                            .to_string())
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::CopyCleanDone,
            )
        }
        Message::CopyCleanDone(res) => match res {
            Ok(msg) => notify_toast(app, msg, false),
            Err(e) => notify_toast(app, e, true),
        },
        Message::SaveCleanPngDialog => {
            app.show_more_popover = false;
            let Some(frame) = app.export_target_frame().cloned() else {
                return Task::none();
            };
            let default_stem = frame
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("minimage");
            let suggested = format!("{default_stem}_clean.png");
            let dev = app.develop.clone();
            let dev_modified = app.is_develop_modified();
            let crop = app.crop;
            let orientation = camera_transform_orientation(app.camera.rotation_deg, app.camera.flip_h);
            let svc = Arc::clone(&app.services);
            let lang = app.prefs.lang;

            Task::perform(
                async move {
                    let Some(handle) = rfd::AsyncFileDialog::new()
                        .set_file_name(&suggested)
                        .add_filter(lang.t("PNG sạch (0 EXIF)", "Clean PNG (0 EXIF)"), &["png"])
                        .add_filter(lang.t("WebP (0 EXIF)", "WebP (0 EXIF)"), &["webp"])
                        .add_filter(lang.t("AVIF (0 EXIF)", "AVIF (0 EXIF)"), &["avif"])
                        .add_filter(lang.t("JPEG (0 EXIF)", "JPEG (0 EXIF)"), &["jpg", "jpeg"])
                        .save_file()
                        .await
                    else {
                        return Ok(String::new());
                    };
                    let dest = handle.path().to_path_buf();
                    tokio::task::spawn_blocking(move || {
                        let pixels = bake_develop_if_needed(&svc, &frame, &dev, dev_modified);
                        let (cw, ch, cropped_px): (u32, u32, Cow<'_, [u8]>) = if !crop.is_identity()
                        {
                            let (nw, nh, out) =
                                apply_crop_straighten_cpu(&pixels, frame.width, frame.height, &crop);
                            (nw, nh, Cow::Owned(out))
                        } else {
                            (frame.width, frame.height, pixels)
                        };
                        let (w, h, final_px): (u32, u32, Cow<'_, [u8]>) = if orientation > 1 {
                            let (nw, nh, rot) = apply_exif_orientation(
                                cropped_px.into_owned(),
                                cw,
                                ch,
                                orientation,
                            );
                            (nw, nh, Cow::Owned(rot))
                        } else {
                            (cw, ch, cropped_px)
                        };
                        let ext = dest
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("png")
                            .to_ascii_lowercase();
                        let fmt = match ext.as_str() {
                            "webp" => OutputFormat::Webp,
                            "jpg" | "jpeg" => OutputFormat::Jpeg,
                            "avif" => OutputFormat::Avif,
                            _ => OutputFormat::Png,
                        };
                        let opts = EncodeOptions {
                            format: fmt,
                            quality: 94.0,
                            lossless: fmt == OutputFormat::Png,
                            strip_metadata: true,
                            ..Default::default()
                        };
                        let enc = encode_rgba_buffer(&final_px, w, h, &opts)?;
                        std::fs::write(&dest, &enc.bytes)
                            .map_err(|e| format!("{}: {e}", lang.t("Lưu ảnh thất bại", "Save failed")))?;
                        Ok(format!(
                            "{} ({}, 0 EXIF)",
                            lang.t("Đã lưu", "Saved"),
                            format_bytes(enc.bytes.len() as u64)
                        ))
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::SaveCleanDone,
            )
        }
        Message::SaveCleanDone(res) => match res {
            Ok(msg) if !msg.is_empty() => notify_toast(app, msg, false),
            Err(e) => notify_toast(app, e, true),
            _ => Task::none(),
        },

        // ── Offline AI Studio: Remove BG & Matte Composite ─────────────────
        Message::SelectCutoutModel(id) => {
            app.cutout_model_id = id;
            Task::none()
        }
        Message::SetBackdropMode(mode) => {
            app.matte_opts.backdrop_mode = mode;
            if mode == 2 {
                // Studio light cyclorama gradient matching backdrop_thumbs.rs preview
                app.matte_opts.backdrop_a = [0.94, 0.95, 0.97, 1.0];
                app.matte_opts.backdrop_b = [0.76, 0.80, 0.86, 1.0];
            }
            recomposite_matte_if_mask_ready(app)
        }
        Message::SetBackdropSolidColor(col) => {
            app.matte_opts.backdrop_a = col;
            app.matte_opts.backdrop_mode = 1;
            recomposite_matte_if_mask_ready(app)
        }
        Message::SetMatteFeather(v) => {
            app.matte_opts.edge_feather = v;
            recomposite_matte_if_mask_ready(app)
        }
        Message::SetMatteEdgeShift(v) => {
            app.matte_opts.edge_shift = v;
            recomposite_matte_if_mask_ready(app)
        }
        Message::SetMatteDecontam(v) => {
            app.matte_opts.decontaminate = v;
            recomposite_matte_if_mask_ready(app)
        }
        Message::SetMatteBokeh(v) => {
            app.matte_opts.bokeh_radius = v;
            recomposite_matte_if_mask_ready(app)
        }
        Message::RunAiRemoveBg => {
            if app.ai_busy {
                return Task::none();
            }
            let Some((_, frame)) = &app.base_frame else {
                return Task::none();
            };
            let Some(target_path) = app.current_path.clone() else {
                return Task::none();
            };
            // Ensure chosen model is installed; fallback to any installed RemoveBg model
            let model_id = if app
                .ai_models
                .iter()
                .any(|m| m.id == app.cutout_model_id && m.installed)
            {
                app.cutout_model_id.clone()
            } else if let Some(installed_bg) = app
                .ai_models
                .iter()
                .find(|m| m.task == AiTaskKind::RemoveBg && m.installed)
            {
                app.cutout_model_id = installed_bg.id.clone();
                installed_bg.id.clone()
            } else {
                app.modal = Some(ModalKind::AiModels);
                return Task::none();
            };

            let frame = Arc::clone(frame);
            let svc = Arc::clone(&app.services);
            let matte_opts = app.matte_opts.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            app.ai_seq += 1;
            let aseq = app.ai_seq;
            app.ai_cancel = Some(Arc::clone(&cancel));
            app.ai_busy = true;
            let ret_path = target_path.clone();

            Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || {
                        let mask_out = {
                            let mut sessions = svc.ai_sessions.lock();
                            run_remove_bg_mask(
                                &mut sessions,
                                &svc.models_dir,
                                &model_id,
                                &frame.rgba,
                                frame.width,
                                frame.height,
                                &cancel,
                            )?
                        };
                        if cancel.load(Ordering::Relaxed) {
                            return Err("Cancelled".to_string());
                        }
                        let comp_rgba = composite_with_gpu_or_cpu(
                            &svc,
                            &frame.rgba,
                            &mask_out.alpha_mask,
                            frame.width,
                            frame.height,
                            &matte_opts,
                        );
                        if cancel.load(Ordering::Relaxed) {
                            return Err("Cancelled".to_string());
                        }
                        let composited = Arc::new(DecodedFrame {
                            rgba: Arc::new(comp_rgba),
                            has_alpha: matte_opts.backdrop_mode == 0,
                            decoder_name: format!("ai-cutout:{}", mask_out.model_name),
                            ..(*frame).clone()
                        });
                        Ok(AiCutoutDonePayload {
                            mask: Arc::new(mask_out.alpha_mask),
                            composited,
                            inference_ms: mask_out.inference_ms,
                            provider_label: mask_out.provider_label,
                            model_name: mask_out.model_name,
                        })
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    (aseq, ret_path, res)
                },
                |(seq, p, r)| Message::AiRemoveBgDone(seq, p, r),
            )
        }
        Message::AiRemoveBgDone(aseq, target_path, res) => {
            if app.pending_ai_unload {
                app.services.ai_sessions.lock().unload_all();
                app.pending_ai_unload = false;
            }
            if aseq != app.ai_seq {
                return Task::none();
            }
            app.ai_busy = false;
            app.ai_cancel = None;
            if !app
                .current_path
                .as_ref()
                .is_some_and(|cur| cur.eq_ignore_ascii_case(&target_path))
            {
                return Task::none();
            }
            match res {
                Ok(out) => {
                    let aid = app.next_frame_id();
                    app.last_cutout_mask = Some((target_path, out.mask));
                    app.after_frame = Some((aid, out.composited));
                    app.after_label = Some(
                        app.prefs
                            .lang
                            .t("AI Tách nền", "AI Cutout")
                            .to_string(),
                    );
                    app.split_active = true;
                    app.ai_provider_badge = out.provider_label.clone();
                    app.ai_last_ms = Some(out.inference_ms);
                    notify_toast(
                        app,
                        format!(
                            "✓ {} ({:.0} ms · {})",
                            out.model_name, out.inference_ms, out.provider_label
                        ),
                        false,
                    )
                }
                Err(ref e) if e == "Cancelled" => notify_toast(
                    app,
                    app.prefs
                        .lang
                        .t("Đã hủy tách nền AI", "AI cutout cancelled"),
                    false,
                ),
                Err(e) => notify_toast(app, e, true),
            }
        }
        Message::AiMatteRecomposited(mseq, target_path, res) => {
            app.matte_inflight = false;
            if mseq == app.matte_seq
                && app
                    .current_path
                    .as_ref()
                    .is_some_and(|cur| cur.eq_ignore_ascii_case(&target_path))
            {
                if let Ok(comp) = res {
                    let aid = app.next_frame_id();
                    app.after_frame = Some((aid, comp));
                }
            }
            if app.matte_dirty {
                app.matte_dirty = false;
                return recomposite_matte_if_mask_ready(app);
            }
            Task::none()
        }

        // ── Offline AI Studio: Neural Sharpen / 2x / 4x SR ─────────────────
        Message::SetSharpenMode(m) => {
            app.sharpen_mode = m;
            Task::none()
        }
        Message::SetSharpenStrength(v) => {
            app.sharpen_strength = v;
            Task::none()
        }
        Message::RunOpticalSharpen => {
            if app.ai_busy {
                return Task::none();
            }
            let Some((_, frame)) = &app.base_frame else {
                return Task::none();
            };
            let Some(target_path) = app.current_path.clone() else {
                return Task::none();
            };
            let frame = Arc::clone(frame);
            let strength = app.sharpen_strength;
            app.ai_seq += 1;
            let aseq = app.ai_seq;
            app.ai_busy = true;
            let ret_path = target_path.clone();

            Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || {
                        let started = Instant::now();
                        let sharp =
                            optical_unsharp_mask(&frame.rgba, frame.width, frame.height, strength);
                        let out = Arc::new(DecodedFrame {
                            rgba: Arc::new(sharp),
                            decoder_name: "optical-unsharp-rayon".to_string(),
                            ..(*frame).clone()
                        });
                        Ok(AiSharpenDonePayload {
                            frame: out,
                            inference_ms: started.elapsed().as_secs_f64() * 1000.0,
                            provider_label: "Rayon Optical".to_string(),
                            tiles: 1,
                        })
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    (aseq, ret_path, res)
                },
                |(seq, p, res)| Message::AiSharpenStream(seq, p, AiSharpenStreamEvent::Done(res)),
            )
        }
        Message::RunAiSharpen => {
            if app.ai_busy {
                return Task::none();
            }
            let Some((_, frame)) = &app.base_frame else {
                return Task::none();
            };
            let Some(target_path) = app.current_path.clone() else {
                return Task::none();
            };
            let frame = Arc::clone(frame);
            let svc = Arc::clone(&app.services);
            let mode = app.sharpen_mode;
            let strength = app.sharpen_strength;
            let cancel = Arc::new(AtomicBool::new(false));
            app.ai_seq += 1;
            let aseq = app.ai_seq;
            app.ai_cancel = Some(Arc::clone(&cancel));
            app.ai_busy = true;
            app.ai_progress = None;
            let ret_path = target_path.clone();

            let s = stream::channel(32, async move |mut output| {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let worker = tokio::task::spawn_blocking(move || {
                    let mut sessions = svc.ai_sessions.lock();
                    let task_id = uuid::Uuid::new_v4().to_string();
                    let tx_prog = tx.clone();
                    let res = run_ai_sharpen_sr(
                        &mut sessions,
                        &svc.models_dir,
                        "sr_realesrgan_v3",
                        &task_id,
                        &frame.rgba,
                        frame.width,
                        frame.height,
                        mode,
                        strength,
                        cancel,
                        move |p| {
                            let _ = tx_prog.send(AiSharpenStreamEvent::Tile(p));
                        },
                    )
                    .map(|out| {
                        let dec = Arc::new(DecodedFrame {
                            width: out.width,
                            height: out.height,
                            original_width: out.width,
                            original_height: out.height,
                            rgba: Arc::new(out.rgba),
                            decoder_name: format!("ai-sr:{}", out.provider_label),
                            ..(*frame).clone()
                        });
                        AiSharpenDonePayload {
                            frame: dec,
                            inference_ms: out.inference_ms,
                            provider_label: out.provider_label,
                            tiles: out.tiles_processed,
                        }
                    });
                    let _ = tx.send(AiSharpenStreamEvent::Done(res));
                });

                while let Some(ev) = rx.recv().await {
                    let _ = output.send(ev).await;
                }
                let _ = worker.await;
            });

            Task::run(s, move |ev| Message::AiSharpenStream(aseq, ret_path.clone(), ev))
        }
        Message::CancelAiJob => {
            if let Some(flag) = &app.ai_cancel {
                flag.store(true, Ordering::SeqCst);
            }
            Task::none()
        }
        Message::AiSharpenStream(aseq, target_path, ev) => {
            if matches!(ev, AiSharpenStreamEvent::Done(_)) && app.pending_ai_unload {
                app.services.ai_sessions.lock().unload_all();
                app.pending_ai_unload = false;
            }
            if aseq != app.ai_seq {
                return Task::none();
            }
            match ev {
                AiSharpenStreamEvent::Tile(p) => {
                    app.ai_progress = Some(p);
                    Task::none()
                }
                AiSharpenStreamEvent::Done(res) => {
                    app.ai_busy = false;
                    app.ai_progress = None;
                    app.ai_cancel = None;
                    if !app
                        .current_path
                        .as_ref()
                        .is_some_and(|cur| cur.eq_ignore_ascii_case(&target_path))
                    {
                        return Task::none();
                    }
                    match res {
                        Ok(out) => {
                            let aid = app.next_frame_id();
                            app.after_frame = Some((aid, out.frame));
                            app.after_label = Some(
                                app.prefs
                                    .lang
                                    .t("AI Làm nét", "AI Sharpen")
                                    .to_string(),
                            );
                            app.split_active = true;
                            app.ai_provider_badge = out.provider_label.clone();
                            app.ai_last_ms = Some(out.inference_ms);
                            notify_toast(
                                app,
                                format!(
                                    "✓ {} ({} tiles · {:.0} ms · {})",
                                    app.prefs.lang.t("AI Làm nét", "AI Sharpen"),
                                    out.tiles,
                                    out.inference_ms,
                                    out.provider_label
                                ),
                                false,
                            )
                        }
                        Err(e) => notify_toast(app, e, true),
                    }
                }
            }
        }
        Message::ClearAiPreview => {
            app.after_frame = None;
            app.after_label = None;
            app.split_active = false;
            Task::none()
        }

        // ── AI Model Manager ───────────────────────────────────────────────
        Message::DownloadAiModel(model_id) => {
            // Prevent concurrent duplicate downloads of the same model!
            if app.ai_downloading.contains_key(&model_id) {
                return Task::none();
            }
            let cancel = Arc::new(AtomicBool::new(false));
            app.ai_download_cancels
                .insert(model_id.clone(), Arc::clone(&cancel));
            app.ai_downloading.insert(
                model_id.clone(),
                AiDownloadProgress {
                    model_id: model_id.clone(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    percent: 0.0,
                    status: "downloading".to_string(),
                },
            );

            let models_dir = app.services.models_dir.clone();
            let mid_for_map = model_id.clone();
            let s = stream::channel(32, async move |mut output| {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let mid_inner = model_id.clone();
                let dl = tokio::spawn(async move {
                    let tx_p = tx.clone();
                    let res = download_model_with_progress(
                        &models_dir,
                        &mid_inner,
                        cancel,
                        move |p| {
                            let _ = tx_p.send(ModelDownloadStreamEvent::Progress(p));
                        },
                    )
                    .await;
                    let _ = tx.send(ModelDownloadStreamEvent::Done(res));
                });
                while let Some(ev) = rx.recv().await {
                    let _ = output.send(ev).await;
                }
                let _ = dl.await;
            });
            Task::run(s, move |ev| {
                Message::ModelDownloadStream(mid_for_map.clone(), ev)
            })
        }
        Message::CancelAiModelDownload(model_id) => {
            if let Some(flag) = app.ai_download_cancels.get(&model_id) {
                flag.store(true, Ordering::SeqCst);
            }
            Task::none()
        }
        Message::ModelDownloadStream(mid, ev) => match ev {
            ModelDownloadStreamEvent::Progress(p) => {
                app.ai_downloading.insert(mid, p);
                Task::none()
            }
            ModelDownloadStreamEvent::Done(res) => {
                app.ai_downloading.remove(&mid);
                app.ai_download_cancels.remove(&mid);
                let lang = app.prefs.lang;
                let toast_task = match res {
                    Ok(st) => {
                        let badge = if st.verified_against_catalog {
                            lang.t("đã xác thực SHA-256", "SHA-256 verified")
                        } else {
                            lang.t("đã ghi SHA-256", "SHA-256 recorded")
                        };
                        notify_toast(app, format!("✓ {} ({badge})", st.name), false)
                    }
                    Err(e) => notify_toast(app, e, true),
                };
                let dir = app.services.models_dir.clone();
                let refresh = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || list_model_statuses(&dir))
                            .await
                            .unwrap_or_default()
                    },
                    Message::AiModelsLoaded,
                );
                Task::batch([toast_task, refresh])
            }
        },
        Message::ImportLocalOnnxDialog(model_id) => {
            let dir = app.services.models_dir.clone();
            let lang = app.prefs.lang;
            Task::perform(
                async move {
                    let Some(h) = rfd::AsyncFileDialog::new()
                        .add_filter(lang.t("Mô hình ONNX", "ONNX Model"), &["onnx"])
                        .pick_file()
                        .await
                    else {
                        return Err(String::new());
                    };
                    let p = h.path().to_path_buf();
                    tokio::task::spawn_blocking(move || import_local_model(&dir, &model_id, &p))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::ImportLocalOnnxDone,
            )
        }
        Message::ImportLocalOnnxDone(res) => {
            let lang = app.prefs.lang;
            let toast_task = match res {
                Ok(st) => {
                    let badge = if st.verified_against_catalog {
                        lang.t("khớp SHA-256 chuẩn", "matches official SHA-256")
                    } else {
                        lang.t("ONNX cục bộ · đã ghi SHA-256", "Local ONNX · SHA-256 recorded")
                    };
                    notify_toast(app, format!("✓ {} ({badge})", st.name), false)
                }
                Err(e) if !e.is_empty() => notify_toast(app, e, true),
                _ => Task::none(),
            };
            let dir = app.services.models_dir.clone();
            let refresh = Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || list_model_statuses(&dir))
                        .await
                        .unwrap_or_default()
                },
                Message::AiModelsLoaded,
            );
            Task::batch([toast_task, refresh])
        }
        Message::DeleteAiModel(model_id) => {
            if app.ai_busy {
                return notify_toast(
                    app,
                    app.prefs.lang.t(
                        "Không thể xóa model khi AI đang xử lý",
                        "Cannot delete model while AI inference is running",
                    ),
                    true,
                );
            }
            let svc = Arc::clone(&app.services);
            let dir = app.services.models_dir.clone();
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        svc.ai_sessions.lock().unload_model(&model_id);
                        delete_installed_model(&dir, &model_id)?;
                        Ok(model_id)
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::DeleteAiModelDone,
            )
        }
        Message::DeleteAiModelDone(res) => {
            let toast_task = match res {
                Err(e) => notify_toast(app, e, true),
                Ok(_) => Task::none(),
            };
            let dir = app.services.models_dir.clone();
            let refresh = Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || list_model_statuses(&dir))
                        .await
                        .unwrap_or_default()
                },
                Message::AiModelsLoaded,
            );
            Task::batch([toast_task, refresh])
        }

        // ── Batch Lab (Rayon WebP / AVIF / JPEG / PNG) ─────────────────────
        Message::BatchAddFilesDialog => {
            let lang = app.prefs.lang;
            Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .add_filter(
                            lang.t("Ảnh & Camera RAW (42 định dạng)", "Images & Camera RAW (42 Formats)"),
                            SUPPORTED_EXTENSIONS,
                        )
                        .pick_files()
                        .await
                        .map(|list| list.into_iter().map(|h| h.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                Message::BatchFilesPicked,
            )
        }
        Message::BatchFilesPicked(files) => {
            for p in files {
                if !app.batch_files.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
                    app.batch_files.push(p);
                }
            }
            Task::none()
        }
        Message::BatchAddFolderDialog => {
            let recursive = app.batch_recursive;
            Task::perform(
                async move {
                    let Some(handle) = rfd::AsyncFileDialog::new().pick_folder().await else {
                        return Vec::new();
                    };
                    let folder = handle.path().to_path_buf();
                    tokio::task::spawn_blocking(move || collect_folder_images(&folder, recursive))
                        .await
                        .unwrap_or_default()
                },
                Message::BatchFilesPicked,
            )
        }
        Message::BatchUseCurrentFolder => {
            for e in &app.folder_entries {
                if !app
                    .batch_files
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&e.path))
                {
                    app.batch_files.push(e.path.clone());
                }
            }
            Task::none()
        }
        Message::BatchRemoveFile(idx) => {
            if idx < app.batch_files.len() {
                app.batch_files.remove(idx);
            }
            Task::none()
        }
        Message::BatchClearFiles => {
            app.batch_files.clear();
            app.batch_summary = None;
            Task::none()
        }
        Message::BatchApplyPreset(preset) => {
            match preset {
                BatchPreset::WebBalanced => {
                    app.batch_encode.format = OutputFormat::Webp;
                    app.batch_encode.quality = 82.0;
                    app.batch_encode.lossless = false;
                    app.batch_encode.max_dimension = None;
                }
                BatchPreset::AvifMaxSave => {
                    app.batch_encode.format = OutputFormat::Avif;
                    app.batch_encode.quality = 72.0;
                    app.batch_encode.avif_speed = 6;
                    app.batch_encode.lossless = false;
                    app.batch_encode.max_dimension = None;
                }
                BatchPreset::Social2k => {
                    app.batch_encode.format = OutputFormat::Webp;
                    app.batch_encode.quality = 84.0;
                    app.batch_encode.lossless = false;
                    app.batch_encode.max_dimension = Some(2048);
                }
                BatchPreset::LosslessPng => {
                    app.batch_encode.format = OutputFormat::Png;
                    app.batch_encode.lossless = true;
                    app.batch_encode.max_dimension = None;
                }
            }
            Task::none()
        }
        Message::BatchSetFormat(f) => {
            app.batch_encode.format = f;
            // Reset lossless appropriately so switching from PNG to WebP/AVIF/JPG never gets stuck!
            app.batch_encode.lossless = f == OutputFormat::Png;
            Task::none()
        }
        Message::BatchSetQuality(q) => {
            app.batch_encode.quality = q;
            Task::none()
        }
        Message::BatchSetAvifSpeed(s) => {
            app.batch_encode.avif_speed = s;
            Task::none()
        }
        Message::BatchSetMaxDim(d) => {
            app.batch_encode.max_dimension = d;
            Task::none()
        }
        Message::BatchSetSuffix(s) => {
            app.batch_suffix = s;
            Task::none()
        }
        Message::BatchToggleLossless(v) => {
            app.batch_encode.lossless = v;
            Task::none()
        }
        Message::BatchToggleOverwrite(v) => {
            app.batch_overwrite = v;
            Task::none()
        }
        Message::BatchToggleRecursive(v) => {
            app.batch_recursive = v;
            Task::none()
        }
        Message::BatchToggleFullRaw(v) => {
            app.batch_full_raw = v;
            Task::none()
        }
        Message::BatchToggleStripMetadata(v) => {
            app.batch_encode.strip_metadata = v;
            Task::none()
        }
        Message::BatchToggleApplyDevelop(v) => {
            app.batch_apply_develop = v;
            Task::none()
        }
        Message::BatchPickOutputDirDialog => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .pick_folder()
                    .await
                    .map(|h| h.path().to_path_buf())
            },
            Message::BatchOutputDirPicked,
        ),
        Message::BatchOutputDirPicked(opt) => {
            if let Some(dir) = opt {
                app.batch_output_dir = Some(dir);
            }
            Task::none()
        }
        Message::BatchRunPreview => {
            if app.batch_preview_busy {
                return Task::none();
            }
            let Some((_, frame)) = &app.base_frame else {
                return Task::none();
            };
            let Some(target_path) = app.current_path.clone() else {
                return Task::none();
            };
            let frame = Arc::clone(frame);
            let opts = app.batch_encode.clone();
            let dev = app.develop.clone();
            let dev_modified = app.batch_apply_develop && app.is_develop_modified();
            let svc = Arc::clone(&app.services);
            app.batch_preview_seq += 1;
            let bpseq = app.batch_preview_seq;
            app.batch_preview_busy = true;
            let ret_path = target_path.clone();

            Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || {
                        let pixels = bake_develop_if_needed(&svc, &frame, &dev, dev_modified);
                        let enc = encode_rgba_buffer(&pixels, frame.width, frame.height, &opts)?;
                        let compressed_bytes = enc.bytes.len() as u64;
                        let pseudo_path =
                            PathBuf::from(format!("preview.{}", opts.format.extension()));
                        let (mut decoded, _) = decode_bytes_fast(
                            &enc.bytes,
                            &pseudo_path,
                            compressed_bytes,
                            Instant::now(),
                        )?;
                        decoded.path = frame.path.clone();
                        Ok(CompressionPreviewPayload {
                            preview_frame: Arc::new(decoded),
                            original_bytes: frame.file_size,
                            compressed_bytes,
                            format_label: opts.format.extension().to_ascii_uppercase(),
                        })
                    })
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                    (bpseq, ret_path, res)
                },
                |(seq, p, r)| Message::BatchPreviewReady(seq, p, r),
            )
        }
        Message::BatchPreviewReady(bpseq, target_path, res) => {
            if bpseq != app.batch_preview_seq {
                return Task::none();
            }
            app.batch_preview_busy = false;
            if !app
                .current_path
                .as_ref()
                .is_some_and(|cur| cur.eq_ignore_ascii_case(&target_path))
            {
                return Task::none();
            }
            match res {
                Ok(p) => {
                    let aid = app.next_frame_id();
                    app.after_frame = Some((aid, p.preview_frame));
                    app.after_label = Some(p.format_label.clone());
                    app.split_active = true;
                    app.batch_preview_stats =
                        Some((p.original_bytes, p.compressed_bytes, p.format_label));
                }
                Err(e) => return notify_toast(app, e, true),
            }
            Task::none()
        }
        Message::BatchStart => {
            if app.batch_files.is_empty() || app.batch_busy {
                return Task::none();
            }
            let cfg = BatchJobConfig {
                files: app
                    .batch_files
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect(),
                output_dir: app
                    .batch_output_dir
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                suffix: app.batch_suffix.clone(),
                overwrite: app.batch_overwrite,
                threads: None,
                full_raw_demosaic: app.batch_full_raw,
                develop: if app.batch_apply_develop && app.is_develop_modified() {
                    Some(app.develop.clone())
                } else {
                    None
                },
                encode: app.batch_encode.clone(),
            };
            let cancel = Arc::new(AtomicBool::new(false));
            app.batch_cancel = Some(Arc::clone(&cancel));
            app.batch_busy = true;
            app.batch_done_count = 0;
            app.batch_total_count = cfg.files.len();
            app.batch_summary = None;

            let s = stream::channel(64, async move |mut output| {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let worker = tokio::task::spawn_blocking(move || {
                    let job_id = uuid::Uuid::new_v4().to_string();
                    let tx_item = tx.clone();
                    let res = run_batch_pipeline(job_id, &cfg, cancel, move |item| {
                        let _ = tx_item.send(BatchStreamEvent::Item(item));
                    });
                    let _ = tx.send(BatchStreamEvent::Done(res));
                });
                while let Some(ev) = rx.recv().await {
                    let _ = output.send(ev).await;
                }
                let _ = worker.await;
            });

            Task::run(s, Message::BatchStream)
        }
        Message::BatchCancel => {
            if let Some(c) = &app.batch_cancel {
                c.store(true, Ordering::SeqCst);
            }
            Task::none()
        }
        Message::BatchStream(ev) => match ev {
            BatchStreamEvent::Item(it) => {
                app.batch_done_count = it.completed;
                Task::none()
            }
            BatchStreamEvent::Done(res) => {
                app.batch_busy = false;
                app.batch_cancel = None;
                match res {
                    Ok(summary) => {
                        let msg = format!(
                            "✓ Batch {}/{} (-{:.1}% · {:.1}s)",
                            summary.succeeded,
                            summary.total,
                            summary.total_savings_pct,
                            summary.total_duration_ms / 1000.0
                        );
                        app.batch_summary = Some(summary);
                        notify_toast(app, msg, false)
                    }
                    Err(e) => notify_toast(app, e, true),
                }
            }
        },

        // ── Privacy Shield (Lossless EXIF / GPS Scrubber) ──────────────────
        Message::ScrubCurrentFile(overwrite) => {
            let Some(path) = app.current_path.clone() else {
                return Task::none();
            };
            app.scrub_seq += 1;
            let sseq = app.scrub_seq;
            app.privacy_busy = true;
            let ret_path = path.clone();
            let opts = ScrubOptions {
                preserve_icc: app.privacy_preserve_icc,
                auto_bake_orientation: true,
                overwrite,
                output_path: None,
            };
            Task::perform(
                async move {
                    let res = tokio::task::spawn_blocking(move || scrub_file(&path, &opts))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                    (sseq, ret_path, res)
                },
                |(seq, p, r)| Message::ScrubCurrentDone(seq, p, r),
            )
        }
        Message::ScrubCurrentDone(sseq, src_path, res) => {
            if sseq != app.scrub_seq {
                return Task::none();
            }
            app.privacy_busy = false;
            match res {
                Ok(sr) => {
                    let out_path = PathBuf::from(&sr.output_path);
                    let overwritten = out_path.eq_ignore_ascii_case(&src_path);
                    if overwritten {
                        app.services.frame_cache.lock().remove_path(&src_path);
                    }
                    let lang = app.prefs.lang;
                    let saved_note = if overwritten {
                        lang.t("Đã ghi đè bản gốc sạch EXIF/GPS", "Overwrote original (0 EXIF / 0 GPS)")
                            .to_string()
                    } else {
                        let out_name = out_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&sr.output_path);
                        format!(
                            "{}: {}",
                            lang.t("Đã lưu bản sạch", "Saved clean copy"),
                            out_name
                        )
                    };
                    let toast_task = notify_toast(
                        app,
                        format!(
                            "✓ {} ({} · -{})",
                            saved_note,
                            sr.mode,
                            format_bytes(sr.metadata_removed_bytes.max(0) as u64)
                        ),
                        false,
                    );
                    if app
                        .current_path
                        .as_ref()
                        .is_some_and(|cur| cur.eq_ignore_ascii_case(&src_path))
                    {
                        app.privacy_last_scrub = Some(sr);
                        if overwritten {
                            let p = src_path;
                            let meta_task = Task::perform(
                                async move {
                                    let p_read = p.clone();
                                    let r = tokio::task::spawn_blocking(move || {
                                        inspect_metadata_file(&p_read)
                                    })
                                    .await
                                    .unwrap_or_else(|e| Err(e.to_string()));
                                    (p, r)
                                },
                                |(p, r)| Message::MetadataReady(p, Box::new(r)),
                            );
                            return Task::batch([toast_task, meta_task]);
                        }
                    }
                    toast_task
                }
                Err(e) => notify_toast(app, e, true),
            }
        }
        Message::PrivacyPickFilesDialog => {
            let lang = app.prefs.lang;
            Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .add_filter(
                            lang.t("Ảnh (JPEG/PNG/WebP/HEIC/AVIF)", "Images (JPEG/PNG/WebP/HEIC/AVIF)"),
                            &["jpg", "jpeg", "jpe", "jfif", "png", "webp", "heic", "heif", "avif"],
                        )
                        .pick_files()
                        .await
                        .map(|list| list.into_iter().map(|h| h.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                Message::PrivacyFilesPicked,
            )
        }
        Message::PrivacyFilesPicked(files) => {
            if !files.is_empty() {
                for f in files {
                    if !app
                        .privacy_bulk_files
                        .iter()
                        .any(|x| x.eq_ignore_ascii_case(&f))
                    {
                        app.privacy_bulk_files.push(f);
                    }
                }
                app.privacy_bulk_results.clear();
            }
            Task::none()
        }
        Message::PrivacyRemoveFile(idx) => {
            if idx < app.privacy_bulk_files.len() {
                app.privacy_bulk_files.remove(idx);
                app.privacy_bulk_results.clear();
            }
            Task::none()
        }
        Message::PrivacyClearFiles => {
            app.privacy_bulk_files.clear();
            app.privacy_bulk_results.clear();
            Task::none()
        }
        Message::PrivacyTogglePreserveIcc(v) => {
            app.privacy_preserve_icc = v;
            Task::none()
        }
        Message::PrivacyToggleBulkOverwrite(v) => {
            app.privacy_bulk_overwrite = v;
            Task::none()
        }
        Message::PrivacyToggleShowTags => {
            app.privacy_show_tags = !app.privacy_show_tags;
            Task::none()
        }
        Message::PrivacyRunBulk => {
            if app.privacy_bulk_files.is_empty() || app.privacy_busy {
                return Task::none();
            }
            app.privacy_busy = true;
            let files = app.privacy_bulk_files.clone();
            let opts = ScrubOptions {
                preserve_icc: app.privacy_preserve_icc,
                auto_bake_orientation: true,
                overwrite: app.privacy_bulk_overwrite,
                output_path: None,
            };
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || scrub_files_batch(&files, &opts))
                        .await
                        .unwrap_or_default()
                },
                Message::PrivacyBulkDone,
            )
        }
        Message::PrivacyBulkDone(results) => {
            app.privacy_busy = false;
            if app.privacy_bulk_overwrite {
                let mut fc = app.services.frame_cache.lock();
                for f in &app.privacy_bulk_files {
                    fc.remove_path(f);
                }
            }
            let ok = results
                .iter()
                .filter(|r| r.as_ref().is_ok_and(|s| s.verified_clean))
                .count();
            let total = results.len();
            app.privacy_bulk_results = results;
            let lang = app.prefs.lang;
            notify_toast(
                app,
                format!(
                    "✓ {}: {ok}/{total} {}",
                    lang.t("Lá chắn Riêng tư", "Privacy Shield"),
                    lang.t("đã xác minh 0 EXIF", "verified 0 EXIF")
                ),
                false,
            )
        }

        // ── Settings & Windows 11 Default Apps ─────────────────────────────
        Message::RegisterAndOpenDefaultApps => Task::perform(
            async {
                tokio::task::spawn_blocking(register_and_open_minimage_default_apps)
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::AssocReportLoaded,
        ),
        Message::UnregisterFileAssociations => Task::perform(
            async {
                tokio::task::spawn_blocking(unregister_minimage_associations)
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::UnregisterAssocDone,
        ),
        Message::UnregisterAssocDone(res) => {
            let lang = app.prefs.lang;
            let toast_task = match res {
                Ok(()) => notify_toast(
                    app,
                    lang.t(
                        "Đã gỡ đăng ký liên kết tệp MinImage khỏi Windows",
                        "Unregistered MinImage Windows file associations",
                    ),
                    false,
                ),
                Err(e) => notify_toast(app, e, true),
            };
            let refresh = Task::perform(
                async {
                    tokio::task::spawn_blocking(inspect_file_association_status)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::AssocReportLoaded,
            );
            Task::batch([toast_task, refresh])
        }
        Message::PromptNativeExtPicker(ext) => Task::perform(
            async move {
                tokio::task::spawn_blocking(move || prompt_native_default_picker(&ext))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::PromptNativeExtDone,
        ),
        Message::PromptNativeExtDone(res) => {
            if let Err(e) = res {
                return notify_toast(app, e, true);
            }
            Task::none()
        }
        Message::RefreshAssocStatus => Task::perform(
            async {
                tokio::task::spawn_blocking(inspect_file_association_status)
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::AssocReportLoaded,
        ),
        Message::ToggleShowAllFormats => {
            app.show_all_42_formats = !app.show_all_42_formats;
            Task::none()
        }
        Message::SetCacheBudgetMb(mb) => {
            app.prefs.cache_budget_mb = mb;
            app.prefs.save();
            app.services.frame_cache.lock().set_budget_mb(mb);
            Task::none()
        }
        Message::ClearThumbCache => {
            app.thumb_handles.clear();
            app.thumb_inflight.clear();
            app.thumb_failed.clear();
            let Some(tc) = app.services.thumb_cache.clone() else {
                return Task::none();
            };
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || tc.clear())
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::ClearThumbCacheDone,
            )
        }
        Message::ClearThumbCacheDone(res) => {
            let lang = app.prefs.lang;
            match res {
                Ok(()) => notify_toast(
                    app,
                    lang.t(
                        "Đã xóa bộ nhớ đệm Thumbnail SQLite",
                        "Cleared SQLite Thumbnail Cache",
                    ),
                    false,
                ),
                Err(e) => notify_toast(app, e, true),
            }
        }
        Message::ToggleAiPreferDirectml(prefer) => {
            app.ai_prefer_directml = prefer;
            if !app.ai_busy {
                let mut sess = app.services.ai_sessions.lock();
                sess.prefer_gpu_directml = prefer;
                sess.unload_all();
            }
            let lang = app.prefs.lang;
            notify_toast(
                app,
                if prefer {
                    lang.t(
                        "Đã bật ưu tiên GPU DirectML cho AI Offline",
                        "Enabled DirectML GPU preference for Offline AI",
                    )
                } else {
                    lang.t(
                        "Đã chuyển AI Offline sang chế độ CPU",
                        "Switched Offline AI to CPU execution mode",
                    )
                },
                false,
            )
        }
        Message::UnloadAiSessions => {
            if app.ai_busy {
                return notify_toast(
                    app,
                    app.prefs.lang.t(
                        "Đang chạy AI, không thể giải phóng ngay",
                        "Cannot unload AI sessions while inference is active",
                    ),
                    true,
                );
            }
            app.services.ai_sessions.lock().unload_all();
            app.ai_provider_badge.clear();
            notify_toast(
                app,
                app.prefs.lang.t(
                    "Đã giải phóng toàn bộ bộ nhớ VRAM/RAM phiên AI",
                    "Unloaded all cached AI ONNX sessions (VRAM/RAM freed)",
                ),
                false,
            )
        }
        Message::ToggleKeepInTray(v) => {
            app.prefs.keep_in_tray = v;
            app.prefs.save();
            Task::none()
        }
        Message::ToggleFullBleedDefault(v) => {
            app.prefs.full_bleed_cover = v;
            app.prefs.save();
            app.camera.full_bleed_cover = v;
            if app.has_image() {
                if v {
                    app.camera.cover_smooth();
                } else {
                    app.camera.fit_smooth();
                }
                app.last_tick_at = Some(Instant::now());
            }
            Task::none()
        }

        // ── Command Palette ────────────────────────────────────────────────
        Message::CommandPaletteQueryChanged(q) => {
            app.command_query = q;
            app.command_selected_idx = 0;
            Task::none()
        }
        Message::CommandPaletteMove(delta) => {
            let q = app.command_query.trim().to_ascii_lowercase();
            let count = build_command_entries(app.prefs.lang)
                .into_iter()
                .filter(|e| q.is_empty() || e.label.to_ascii_lowercase().contains(&q))
                .count();
            if count > 0 {
                app.command_selected_idx = ((app.command_selected_idx as isize + delta)
                    .rem_euclid(count as isize)) as usize;
            }
            Task::none()
        }
        Message::ExecuteCommandIndex(idx) => {
            let q = app.command_query.trim().to_ascii_lowercase();
            let filtered: Vec<_> = build_command_entries(app.prefs.lang)
                .into_iter()
                .filter(|e| q.is_empty() || e.label.to_ascii_lowercase().contains(&q))
                .collect();
            app.modal = None;
            if let Some(chosen) = filtered.into_iter().nth(idx) {
                return update(app, chosen.message);
            }
            Task::none()
        }

        Message::DismissToast => {
            app.toast = None;
            Task::none()
        }
        Message::ToastExpired(seq) => {
            if app.toast_seq == seq {
                app.toast = None;
            }
            Task::none()
        }

        // ── Auto-Updater (GitHub Releases + latest.json + Silent SFX) ──────
        Message::AutoCheckUpdateTrigger => {
            if !app.prefs.auto_check_updates
                || matches!(
                    app.update_status,
                    UpdateStatus::Checking
                        | UpdateStatus::Downloading { .. }
                        | UpdateStatus::ReadyToInstall { .. }
                        | UpdateStatus::Installing
                )
            {
                return Task::none();
            }
            Task::perform(
                async { check_for_update(env!("CARGO_PKG_VERSION")).await },
                |result| Message::UpdateCheckFinished {
                    manual: false,
                    result,
                },
            )
        }
        Message::CheckForUpdatesManual => {
            if matches!(
                app.update_status,
                UpdateStatus::Downloading { .. } | UpdateStatus::Installing
            ) {
                app.modal = Some(ModalKind::Update);
                return Task::none();
            }
            app.update_status = UpdateStatus::Checking;
            Task::perform(
                async { check_for_update(env!("CARGO_PKG_VERSION")).await },
                |result| Message::UpdateCheckFinished {
                    manual: true,
                    result,
                },
            )
        }
        Message::UpdateCheckFinished { manual, result } => {
            let lang = app.prefs.lang;
            match result {
                Ok(UpdateCheckOutcome::Available(info)) => {
                    app.prefs.last_update_check_unix = now_unix_secs();
                    app.prefs.save();
                    if !manual
                        && app.prefs.skipped_update_version.as_deref()
                            == Some(info.version.as_str())
                    {
                        app.update_status = UpdateStatus::Idle;
                        return Task::none();
                    }
                    app.update_status = UpdateStatus::Available(info);
                    if manual {
                        app.modal = Some(ModalKind::Update);
                    }
                    Task::none()
                }
                Ok(UpdateCheckOutcome::UpToDate { latest, .. }) => {
                    app.prefs.last_update_check_unix = now_unix_secs();
                    app.prefs.save();
                    app.update_status = UpdateStatus::UpToDate(latest);
                    if manual {
                        return notify_toast(
                            app,
                            format!(
                                "✓ {} (v{})",
                                lang.t("Bạn đang dùng phiên bản mới nhất", "MinImage is up to date"),
                                env!("CARGO_PKG_VERSION")
                            ),
                            false,
                        );
                    }
                    Task::none()
                }
                Err(err) => {
                    if manual {
                        app.update_status = UpdateStatus::Error(err.clone());
                        return notify_toast(
                            app,
                            format!(
                                "{}: {err}",
                                lang.t("Không thể kiểm tra cập nhật", "Update check failed")
                            ),
                            true,
                        );
                    }
                    // Silent background check never annoys the user when offline
                    if matches!(app.update_status, UpdateStatus::Checking) {
                        app.update_status = UpdateStatus::Idle;
                    }
                    Task::none()
                }
            }
        }
        Message::StartUpdateDownload => {
            let info = match &app.update_status {
                UpdateStatus::Available(info) => info.clone(),
                UpdateStatus::ReadyToInstall { .. } => {
                    return update(app, Message::InstallDownloadedUpdate);
                }
                _ => return Task::none(),
            };
            let cancel = Arc::new(AtomicBool::new(false));
            app.update_cancel = Some(Arc::clone(&cancel));
            app.update_status = UpdateStatus::Downloading {
                info: info.clone(),
                progress: UpdateDownloadProgress {
                    downloaded_bytes: 0,
                    total_bytes: info.windows_x64.size_bytes,
                    percent: 0.0,
                    speed_bps: 0.0,
                    status: "downloading".to_string(),
                },
            };

            let (_, allow_local) = active_manifest_url();
            let dest_dir = updates_dir();

            let s = stream::channel(32, async move |mut output| {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let dl = tokio::spawn(async move {
                    let tx_p = tx.clone();
                    let res = download_installer_with_progress(
                        &info,
                        &dest_dir,
                        allow_local,
                        cancel,
                        move |prog| {
                            let _ = tx_p.send(UpdateDownloadStreamEvent::Progress(prog));
                        },
                    )
                    .await;
                    let _ = tx.send(UpdateDownloadStreamEvent::Done(res));
                });
                while let Some(ev) = rx.recv().await {
                    let _ = output.send(ev).await;
                }
                let _ = dl.await;
            });

            Task::run(s, Message::UpdateDownloadStream)
        }
        Message::CancelUpdateDownload => {
            if let Some(flag) = &app.update_cancel {
                flag.store(true, Ordering::SeqCst);
            }
            Task::none()
        }
        Message::UpdateDownloadStream(ev) => match ev {
            UpdateDownloadStreamEvent::Progress(progress) => {
                if let UpdateStatus::Downloading { info, .. } = &app.update_status {
                    app.update_status = UpdateStatus::Downloading {
                        info: info.clone(),
                        progress,
                    };
                }
                Task::none()
            }
            UpdateDownloadStreamEvent::Done(res) => {
                app.update_cancel = None;
                let maybe_info = match &app.update_status {
                    UpdateStatus::Downloading { info, .. } => Some(info.clone()),
                    UpdateStatus::Available(info) => Some(info.clone()),
                    _ => None,
                };
                let lang = app.prefs.lang;
                match res {
                    Ok(installer_path) => {
                        if let Some(info) = maybe_info {
                            app.update_status = UpdateStatus::ReadyToInstall {
                                info: info.clone(),
                                installer_path,
                            };
                            notify_toast(
                                app,
                                format!(
                                    "✓ {} v{} (SHA-256 OK)",
                                    lang.t("Đã tải & xác thực xong", "Verified download ready"),
                                    info.version
                                ),
                                false,
                            )
                        } else {
                            Task::none()
                        }
                    }
                    Err(err) => {
                        if err == "Cancelled" {
                            if let Some(info) = maybe_info {
                                app.update_status = UpdateStatus::Available(info);
                            } else {
                                app.update_status = UpdateStatus::Idle;
                            }
                            notify_toast(
                                app,
                                lang.t("Đã hủy tải bản cập nhật", "Update download cancelled"),
                                false,
                            )
                        } else {
                            app.update_status = UpdateStatus::Error(err.clone());
                            notify_toast(app, err, true)
                        }
                    }
                }
            }
        },
        Message::InstallDownloadedUpdate => {
            let (installer_path, expected_sha) = match &app.update_status {
                UpdateStatus::ReadyToInstall {
                    info,
                    installer_path,
                } => (installer_path.clone(), info.windows_x64.sha256.clone()),
                _ => return Task::none(),
            };
            match launch_silent_installer(
                &installer_path,
                &expected_sha,
                app.current_path.as_deref(),
            ) {
                Ok(()) => {
                    app.update_status = UpdateStatus::Installing;
                    iced::exit()
                }
                Err(e) => {
                    app.update_status = UpdateStatus::Error(e.clone());
                    notify_toast(app, e, true)
                }
            }
        }
        Message::SkipUpdateVersion(ver) => {
            app.prefs.skipped_update_version = Some(ver.clone());
            app.prefs.save();
            app.update_status = UpdateStatus::Idle;
            app.modal = None;
            let lang = app.prefs.lang;
            notify_toast(
                app,
                format!(
                    "{} v{ver}",
                    lang.t("Đã bỏ qua thông báo phiên bản", "Skipped update notifications for")
                ),
                false,
            )
        }
        Message::OpenReleasePage(url) => {
            if let Err(e) = open_release_page(&url) {
                return notify_toast(app, e, true);
            }
            Task::none()
        }
        Message::ToggleAutoCheckUpdates(v) => {
            app.prefs.auto_check_updates = v;
            app.prefs.save();
            Task::none()
        }

        // ── Optional Automated DX12 Visual QA Screenshot ───────────────────
        Message::QaCaptureTrigger => {
            if let Some(id) = app.window_id {
                return window::screenshot(id).map(Message::QaScreenshotCaptured);
            }
            Task::none()
        }
        Message::QaScreenshotCaptured(shot) => {
            if let Some(out_path) = app.qa_capture_path.clone() {
                let opts = EncodeOptions {
                    format: OutputFormat::Png,
                    lossless: true,
                    strip_metadata: true,
                    ..Default::default()
                };
                if let Ok(enc) =
                    encode_rgba_buffer(&shot.rgba, shot.size.width, shot.size.height, &opts)
                {
                    let _ = std::fs::write(&out_path, &enc.bytes);
                }
            }
            iced::exit()
        }
    }
}

pub fn view(app: &MinImageApp) -> Element<'_, Message> {
    let glass_regions = app.compute_glass_regions();
    let time_sec = app.started_at.elapsed().as_secs_f32();

    // Base layer: 100% Full-Bleed DX12 GPU Viewport + Real-Time 20-Tap Frosted Glass Shader
    let viewport_shader: Element<'_, Message> = Element::from(
        shader(AeroViewportProgram {
            base_frame: app.base_frame.clone(),
            after_frame: app.after_frame.clone(),
            camera: app.camera.clone(),
            develop: app.develop.clone(),
            crop: app.crop,
            crop_editing: app.crop_editing,
            split_active: app.split_active,
            split_x: app.split_x,
            clipping_warn: app.clipping_warn,
            glass_regions,
            modal_open: app.modal.is_some(),
            popover_open: app.show_more_popover,
            is_light: app.is_light_mode(),
            time_sec,
        })
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .map(Message::Viewport);

    let mut stack = Stack::new()
        .width(Length::Fill)
        .height(Length::Fill)
        .push(viewport_shader);

    // Floating frosted-glass darkroom overlays (zero solid bars)
    if let Some(split_badges) = views::overlays::view_split_badges(app) {
        stack = stack.push(split_badges);
    }
    if let Some(filmstrip) = views::overlays::view_filmstrip(app) {
        stack = stack.push(filmstrip);
    }
    if let Some(capsule) = views::overlays::view_bottom_capsule(app) {
        stack = stack.push(capsule);
    }
    if let Some(dock) = views::overlays::view_crystal_dock(app) {
        stack = stack.push(dock);
    }
    if let Some(right_card) = views::right_card::view_right_card(app) {
        stack = stack.push(right_card);
    }
    // Push More Popover ABOVE Right Card and Filmstrip so it is never obscured on narrow windows!
    if let Some(more_pop) = views::overlays::view_more_popover(app) {
        stack = stack.push(more_pop);
    }
    if let Some(island) = views::overlays::view_dynamic_island(app) {
        stack = stack.push(island);
    }
    if let Some(welcome) = views::welcome::view_welcome_card(app) {
        stack = stack.push(welcome);
    }

    // Minimal top-left MinImage mark & top-right window controls
    stack = stack.push(views::overlays::view_top_chrome(app));

    if let Some(toast) = views::overlays::view_toast(app) {
        stack = stack.push(toast);
    }
    if let Some(modal) = views::modals::view_active_modal(app) {
        stack = stack.push(modal);
    }

    stack.into()
}

// ── Helper Functions ────────────────────────────────────────────────────────

fn handle_keyboard(app: &mut MinImageApp, ev: keyboard::Event) -> Task<Message> {
    let keyboard::Event::KeyPressed { key, modifiers, .. } = ev else {
        return Task::none();
    };

    if matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
        if app.modal.is_some() {
            app.modal = None;
            app.pending_delete = None;
            return Task::none();
        }
        if app.show_more_popover {
            app.show_more_popover = false;
            return Task::none();
        }
        if app.crop_editing {
            app.crop_editing = false;
            return Task::none();
        }
        if app.is_fullscreen {
            return update(app, Message::ToggleFullscreen);
        }
        return Task::none();
    }

    // Lock all viewer/destructive shortcuts whenever ANY modal is open!
    if let Some(modal) = app.modal {
        match modal {
            ModalKind::ConfirmDelete
                if matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter)) =>
            {
                return update(app, Message::ConfirmDeleteCurrent);
            }
            ModalKind::CommandPalette => match key {
                keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                    return update(app, Message::CommandPaletteMove(1));
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                    return update(app, Message::CommandPaletteMove(-1));
                }
                _ => {}
            },
            _ => {}
        }
        return Task::none();
    }

    let ctrl = modifiers.command();
    let shift = modifiers.shift();
    let alt = modifiers.alt();
    let no_mod = !ctrl && !alt;

    match key.as_ref() {
        keyboard::Key::Named(keyboard::key::Named::ArrowRight)
        | keyboard::Key::Named(keyboard::key::Named::Space)
            if no_mod =>
        {
            update(app, Message::StepPhoto(1))
        }
        keyboard::Key::Named(keyboard::key::Named::ArrowLeft) if no_mod => {
            update(app, Message::StepPhoto(-1))
        }
        keyboard::Key::Named(keyboard::key::Named::Delete) if no_mod => {
            if shift {
                update(app, Message::MoveCurrentToRecycleBin)
            } else {
                update(app, Message::RequestDeleteCurrent)
            }
        }
        keyboard::Key::Named(keyboard::key::Named::F11) => update(app, Message::ToggleFullscreen),
        keyboard::Key::Character(raw) => {
            let ch = raw.to_ascii_lowercase();
            match ch.as_str() {
                "k" if ctrl && !alt => update(app, Message::OpenModal(ModalKind::CommandPalette)),
                "," if ctrl && !alt => update(app, Message::OpenModal(ModalKind::Settings)),
                "w" if ctrl && !alt => update(app, Message::GoHome),
                "o" if ctrl && shift && !alt => update(app, Message::PickFolderDialog),
                "o" if ctrl && !alt => update(app, Message::PickImageDialog),
                "c" if ctrl && shift && !alt => update(app, Message::CopyCleanToClipboard),
                "s" if ctrl && !alt => update(app, Message::SaveCleanPngDialog),
                "0" if ctrl && !alt => update(app, Message::CycleFitMode),
                "1" if ctrl && !alt => update(app, Message::ZoomActual100),
                "+" | "=" if no_mod || ctrl => update(app, Message::ZoomStep(1.22)),
                "-" if no_mod || ctrl => update(app, Message::ZoomStep(1.0 / 1.22)),
                "\\" if no_mod => update(app, Message::ToggleSplitCompare),
                "i" if no_mod => update(app, Message::ToggleRightPanel),
                "b" if no_mod => update(app, Message::ToggleFilmstrip),
                "j" if no_mod => update(app, Message::ToggleClippingWarn),
                "r" if no_mod => update(app, Message::RotateCw),
                "c" if no_mod => update(app, Message::ToggleCropMode),
                "f" if no_mod => update(app, Message::ToggleFullscreen),
                _ => Task::none(),
            }
        }
        _ => Task::none(),
    }
}

/// Clears the active photo, folder context, and open tool drawers to return cleanly
/// to the MinImage Welcome Home screen. When `release_caches` is true (hiding to System Tray),
/// also flushes cached 4K RGBA frames and idle ONNX sessions to keep tray RAM minimal.
pub(crate) fn reset_to_home(app: &mut MinImageApp, release_caches: bool) {
    // Bump all async request sequence numbers so any in-flight decode/AI/scan result is ignored as stale.
    app.open_seq = app.open_seq.wrapping_add(1);
    app.folder_seq = app.folder_seq.wrapping_add(1);
    app.psd_seq = app.psd_seq.wrapping_add(1);
    app.matte_seq = app.matte_seq.wrapping_add(1);
    app.ai_seq = app.ai_seq.wrapping_add(1);
    app.batch_preview_seq = app.batch_preview_seq.wrapping_add(1);
    app.scrub_seq = app.scrub_seq.wrapping_add(1);
    app.histogram_seq = app.histogram_seq.wrapping_add(1);
    app.frame_seq = app.frame_seq.wrapping_add(1);

    if let Some(cancel) = app.ai_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }

    app.current_path = None;
    app.base_frame = None;
    app.after_frame = None;
    app.after_label = None;
    app.is_decoding = false;
    app.is_raw_stage2_pending = false;
    app.metadata = None;
    app.histogram = None;
    app.histogram_cache.clear();
    app.psd_layers.clear();
    app.folder_dir = None;
    app.folder_entries.clear();
    app.folder_index = 0;
    app.thumb_handles.clear();
    app.thumb_inflight.clear();
    app.thumb_failed.clear();

    app.develop = DevelopParams::default();
    app.crop = CropStraightenParams::default();
    app.crop_editing = false;
    app.crop_aspect = CropAspectPreset::Free;
    app.split_active = false;
    app.split_x = 0.5;
    app.clipping_warn = false;

    app.last_cutout_mask = None;
    app.ai_busy = false;
    app.ai_progress = None;
    app.ai_last_ms = None;
    app.matte_inflight = false;
    app.matte_dirty = false;
    app.batch_preview_busy = false;
    app.batch_preview_stats = None;
    app.privacy_last_scrub = None;

    app.active_tool = DockTool::Viewer;
    app.right_panel_open = false;
    app.show_filmstrip = false;
    app.show_more_popover = false;
    app.pending_delete = None;
    app.modal = None;

    let keep_cover = app.camera.full_bleed_cover;
    let keep_vw = app.camera.view_w;
    let keep_vh = app.camera.view_h;
    let keep_dpr = app.camera.dpr;
    app.camera = SpringCamera {
        view_w: keep_vw,
        view_h: keep_vh,
        dpr: keep_dpr,
        full_bleed_cover: keep_cover,
        ..Default::default()
    };

    if release_caches {
        app.services.frame_cache.lock().clear();
        if let Some(mut sessions) = app.services.ai_sessions.try_lock() {
            sessions.unload_all();
            app.pending_ai_unload = false;
        } else {
            // Worker currently holds ai_sessions lock: defer unload until worker finishes
            app.pending_ai_unload = true;
        }
    }
}

/// Maps camera clockwise rotation (0/90/180/270) + horizontal screen flip to EXIF orientation 1..=8
/// so exported/copied pixels match `aero_viewport.wgsl::screen_px_to_img_uv` pixel-for-pixel.
pub fn camera_transform_orientation(rotation_deg: f32, flip_h: bool) -> u32 {
    let steps = (((rotation_deg / 90.0).round() as i32) % 4 + 4) % 4;
    match (steps, flip_h) {
        (0, false) => 1,
        (0, true) => 2,
        (1, false) => 6,
        (1, true) => 5,
        (2, false) => 3,
        (2, true) => 4,
        (3, false) => 8,
        (3, true) => 7,
        _ => 1,
    }
}

fn schedule_neighbor_prefetch(app: &MinImageApp) {
    if app.folder_entries.len() <= 1 {
        return;
    }
    let mut targets = Vec::new();
    let len = app.folder_entries.len();
    for offset in [1isize, 2, -1] {
        let idx = ((app.folder_index as isize + offset).rem_euclid(len as isize)) as usize;
        if idx != app.folder_index {
            targets.push(app.folder_entries[idx].path.clone());
        }
    }
    app.services
        .prefetch
        .schedule_neighbors(targets, Arc::clone(&app.services.frame_cache));
}

fn request_visible_thumbs(app: &mut MinImageApp) -> Task<Message> {
    let Some(tc) = app.services.thumb_cache.clone() else {
        return Task::none();
    };
    let total = app.folder_entries.len();
    // Matches `view_filmstrip` exact ±18 window (36 items) so outer thumbnails never stay blank!
    let start = app.folder_index.saturating_sub(18);
    let end = (start + 36).min(total);

    let mut tasks = Vec::new();
    for entry in &app.folder_entries[start..end] {
        if app.thumb_handles.contains_key(&entry.path)
            || app.thumb_inflight.contains(&entry.path)
            || app.thumb_failed.contains(&entry.path)
        {
            continue;
        }
        app.thumb_inflight.insert(entry.path.clone());
        let p = entry.path.clone();
        let path_ret = entry.path.clone();
        let tc_c = Arc::clone(&tc);
        tasks.push(Task::perform(
            async move {
                // Decode WebP -> RGBA completely OFF the UI thread!
                let res = tokio::task::spawn_blocking(move || {
                    let webp_bytes = tc_c.get_or_generate(&p, 160)?;
                    let (dec, _) = decode_bytes_fast(
                        &webp_bytes,
                        &p,
                        webp_bytes.len() as u64,
                        Instant::now(),
                    )?;
                    let rgba = Arc::try_unwrap(dec.rgba).unwrap_or_else(|a| (*a).clone());
                    Ok((dec.width, dec.height, rgba))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                (path_ret, res)
            },
            |(path, r)| Message::ThumbLoaded(path, r),
        ));
    }
    Task::batch(tasks)
}

fn spawn_histogram_task(
    app: &mut MinImageApp,
    frame: Arc<DecodedFrame>,
    apply_develop: bool,
) -> Task<Message> {
    app.histogram_seq += 1;
    let hseq = app.histogram_seq;
    let svc_h = Arc::clone(&app.services);
    let dev = app.develop.clone();

    Task::perform(
        async move {
            let hist = tokio::task::spawn_blocking(move || {
                if apply_develop {
                    // Fast live histogram on <= 512px proxy with exact Linear-light Develop applied
                    let max_d = 512u32;
                    let (sw, sh, src_cow): (u32, u32, Cow<'_, [u8]>) =
                        if frame.width > max_d || frame.height > max_d {
                            let s = (max_d as f64) / (frame.width.max(frame.height) as f64);
                            let nw = (frame.width as f64 * s).round().max(1.0) as u32;
                            let nh = (frame.height as f64 * s).round().max(1.0) as u32;
                            match resize_rgba_simd(&frame.rgba, frame.width, frame.height, nw, nh) {
                                Ok(r) => (nw, nh, Cow::Owned(r)),
                                Err(_) => (frame.width, frame.height, Cow::Borrowed(&frame.rgba)),
                            }
                        } else {
                            (frame.width, frame.height, Cow::Borrowed(&frame.rgba))
                        };
                    let developed = apply_develop_cpu(&src_cow, sw, sh, &dev);
                    return compute_histogram_cpu(&developed, sw, sh);
                }

                let gpu_opt = svc_h.gpu_engine.lock().clone();
                if let Some(gpu) = gpu_opt {
                    if let Ok(h) = gpu.compute_histogram(&frame.rgba, frame.width, frame.height) {
                        return h;
                    }
                }
                compute_histogram_cpu(&frame.rgba, frame.width, frame.height)
            })
            .await
            .unwrap_or_else(|_| compute_histogram_cpu(&[0, 0, 0, 255], 1, 1));
            (hseq, hist)
        },
        |(seq, h)| Message::HistogramReady(seq, h),
    )
}

fn refresh_live_histogram(app: &mut MinImageApp) -> Task<Message> {
    let Some((_, frame)) = &app.base_frame else {
        return Task::none();
    };
    let frame = Arc::clone(frame);
    let modified = app.is_develop_modified();
    spawn_histogram_task(app, frame, modified)
}

fn bake_develop_if_needed<'a>(
    svc: &Arc<BackendServices>,
    frame: &'a DecodedFrame,
    dev: &DevelopParams,
    modified: bool,
) -> Cow<'a, [u8]> {
    if !modified {
        return Cow::Borrowed(frame.rgba.as_slice());
    }
    let gpu_opt = svc.gpu_engine.lock().clone();
    if let Some(gpu) = gpu_opt {
        if let Ok(baked) =
            gpu.apply_develop_and_matte(&frame.rgba, frame.width, frame.height, dev, None, None)
        {
            return Cow::Owned(baked);
        }
    }
    // Exact Linear-light Rayon CPU fallback so Develop edits are NEVER silently lost!
    Cow::Owned(apply_develop_cpu(&frame.rgba, frame.width, frame.height, dev))
}

fn composite_with_gpu_or_cpu(
    svc: &Arc<BackendServices>,
    rgba: &[u8],
    mask: &[u8],
    width: u32,
    height: u32,
    opts: &MatteCompositeOptions,
) -> Vec<u8> {
    let gpu_opt = svc.gpu_engine.lock().clone();
    if let Some(gpu) = gpu_opt {
        if let Ok(out) = gpu.apply_develop_and_matte(
            rgba,
            width,
            height,
            &DevelopParams::default(),
            Some(mask),
            Some(opts),
        ) {
            return out;
        }
    }
    composite_matte_cpu(rgba, mask, width, height, opts)
}

fn recomposite_matte_if_mask_ready(app: &mut MinImageApp) -> Task<Message> {
    let Some((_, frame)) = &app.base_frame else {
        return Task::none();
    };
    let Some((mask_path, mask)) = &app.last_cutout_mask else {
        return Task::none();
    };
    if !app
        .current_path
        .as_ref()
        .is_some_and(|p| p.eq_ignore_ascii_case(mask_path))
    {
        return Task::none();
    }
    // Coalesce rapid slider drags: at most 1 GPU/CPU recomposite in flight at a time!
    if app.matte_inflight {
        app.matte_dirty = true;
        return Task::none();
    }

    app.matte_inflight = true;
    app.matte_dirty = false;
    app.matte_seq += 1;
    let mseq = app.matte_seq;
    let target_path = mask_path.clone();
    let frame = Arc::clone(frame);
    let mask = Arc::clone(mask);
    let opts = app.matte_opts.clone();
    let svc = Arc::clone(&app.services);

    Task::perform(
        async move {
            let res = tokio::task::spawn_blocking(move || {
                let comp = composite_with_gpu_or_cpu(
                    &svc,
                    &frame.rgba,
                    &mask,
                    frame.width,
                    frame.height,
                    &opts,
                );
                Ok(Arc::new(DecodedFrame {
                    rgba: Arc::new(comp),
                    has_alpha: opts.backdrop_mode == 0,
                    ..(*frame).clone()
                }))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            (mseq, target_path, res)
        },
        |(seq, p, r)| Message::AiMatteRecomposited(seq, p, r),
    )
}

/// Shows a floating toast AND schedules an automatic 4-second expiry timer so toasts dismiss even when idle.
fn notify_toast(app: &mut MinImageApp, msg: impl Into<String>, is_error: bool) -> Task<Message> {
    let seq = app.show_toast(msg, is_error);
    Task::perform(
        async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            seq
        },
        Message::ToastExpired,
    )
}

fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Checks `Path::exists()` off the UI thread so offline network/SMB recent paths never stall rendering.
fn spawn_verify_recent_files(paths: Vec<String>) -> Task<Message> {
    if paths.is_empty() {
        return Task::done(Message::RecentFilesVerified(Vec::new()));
    }
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                paths
                    .into_iter()
                    .map(PathBuf::from)
                    .filter(|pb| pb.exists())
                    .take(6)
                    .collect()
            })
            .await
            .unwrap_or_default()
        },
        Message::RecentFilesVerified,
    )
}

/// Extension trait for clean case-insensitive Windows Path comparison.
trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}
