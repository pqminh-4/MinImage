// Prevents console window on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icons;
mod state;
mod theme;
mod tray;
mod viewport;
mod views;
mod win_frame;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use iced::window;
use iced::Size;
use minimage_core::platform::single_instance::PipeCommand;
use parking_lot::Mutex;

use crate::app::{InitialLaunchConfig, EXTERNAL_RX, INITIAL_LAUNCH};
use crate::i18n::AppPrefs;
use crate::state::{DockTool, ExternalSignal, ModalKind};

fn parse_launch_config() -> (InitialLaunchConfig, bool) {
    let args: Vec<String> = std::env::args().collect();
    let mut cfg = InitialLaunchConfig::default();
    let mut quit_only = false;
    let mut after_double_dash = false;

    let mut i = 1usize;
    while i < args.len() {
        let a = args[i].as_str();
        if !after_double_dash {
            match a {
                "--" => {
                    after_double_dash = true;
                    i += 1;
                    continue;
                }
                "--quit" => {
                    quit_only = true;
                    i += 1;
                    continue;
                }
                "--post-update" => {
                    cfg.post_update = true;
                    i += 1;
                    continue;
                }
                "--qa-update" => {
                    cfg.qa_open_modal = Some(ModalKind::Update);
                    i += 1;
                    continue;
                }
                "--qa-capture" => {
                    if let Some(p) = args.get(i + 1) {
                        cfg.qa_capture_path = Some(PathBuf::from(p));
                        i += 2;
                        continue;
                    }
                }
                "--qa-ai" => {
                    cfg.qa_open_tool = Some(DockTool::AiCutout);
                    i += 1;
                    continue;
                }
                "--qa-inspector" => {
                    cfg.qa_open_tool = Some(DockTool::Viewer);
                    i += 1;
                    continue;
                }
                "--qa-batch" => {
                    cfg.qa_open_tool = Some(DockTool::BatchLab);
                    i += 1;
                    continue;
                }
                "--qa-settings" => {
                    cfg.qa_open_modal = Some(ModalKind::Settings);
                    i += 1;
                    continue;
                }
                "--qa-cover" => {
                    cfg.qa_full_bleed = true;
                    i += 1;
                    continue;
                }
                "--qa-light" => {
                    cfg.qa_light_mode = Some(true);
                    i += 1;
                    continue;
                }
                "--qa-dark" => {
                    cfg.qa_light_mode = Some(false);
                    i += 1;
                    continue;
                }
                _ if a.starts_with('-') => {
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        if cfg.initial_image.is_none() {
            let pb = PathBuf::from(a.trim().trim_matches('"'));
            if pb.exists() {
                cfg.initial_image = Some(pb);
            }
        }
        i += 1;
    }
    (cfg, quit_only)
}

fn main() -> iced::Result {
    let (mut launch, quit_only) = parse_launch_config();

    // Graceful shutdown hook for SFX installer/uninstaller (`minimage.exe --quit`)
    if quit_only {
        let _ = minimage_core::platform::single_instance::send_quit_to_primary();
        return Ok(());
    }

    // Restore previously open photo after a silent auto-update relaunch
    if launch.post_update && launch.initial_image.is_none() {
        launch.initial_image = minimage_core::updater::consume_relaunch_photo();
    }

    // Step 1 (CRITICAL FOR < 15 ms OPEN): Single-instance Named Pipe handoff BEFORE Iced/wgpu!
    // Skipped only during isolated `--qa-capture` runs.
    let (ext_tx, ext_rx) = tokio::sync::mpsc::unbounded_channel::<ExternalSignal>();
    let _single_guard = if launch.qa_capture_path.is_none() {
        let tx_pipe = ext_tx.clone();
        match minimage_core::platform::single_instance::acquire_or_forward(
            launch.initial_image.as_ref(),
            move |cmd| {
                let sig = match cmd {
                    PipeCommand::OpenPath(p) => ExternalSignal::OpenPath(p),
                    PipeCommand::FocusWindow => ExternalSignal::FocusWindow,
                    PipeCommand::ExitApp => ExternalSignal::ExitApp,
                };
                let _ = tx_pipe.send(sig);
            },
        ) {
            Ok(guard) => Some(guard),
            Err(()) => {
                // Handed off to warm primary instance in < 5 ms — exit immediately!
                return Ok(());
            }
        }
    } else {
        None
    };

    // Start native Windows System Tray for Instant-Wake mode
    let initial_lang = AppPrefs::load().lang;
    let _tray_guard = if launch.qa_capture_path.is_none() {
        tray::NativeTray::start(ext_tx, initial_lang)
    } else {
        None
    };
    launch.tray_available = _tray_guard.is_some();

    let _ = EXTERNAL_RX.set(Mutex::new(Some(ext_rx)));
    let _ = INITIAL_LAUNCH.set(launch);

    // Lightweight tracing (zero blocking I/O)
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .try_init();

    // Prefer DirectX 12 natively in iced_wgpu on Windows 11 only!
    #[cfg(target_os = "windows")]
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: Called once on main thread before any wgpu/iced threads spawn.
        unsafe {
            std::env::set_var("WGPU_BACKEND", "dx12");
        }
    }

    #[cfg(target_os = "windows")]
    let platform_specific = window::settings::PlatformSpecific {
        drag_and_drop: true,
        skip_taskbar: false,
        undecorated_shadow: true,
        corner_preference: window::settings::platform::CornerPreference::Round,
    };

    #[cfg(not(target_os = "windows"))]
    let platform_specific = window::settings::PlatformSpecific::default();

    let win_settings = window::Settings {
        size: Size::new(1380.0, 860.0),
        min_size: Some(Size::new(760.0, 520.0)),
        position: window::Position::Centered,
        decorations: false,
        transparent: false,
        resizable: true,
        exit_on_close_request: false,
        platform_specific,
        ..Default::default()
    };

    iced::application(app::boot, app::update, app::view)
        .title(app::title)
        .subscription(app::subscription)
        .theme(app::theme)
        .font(include_bytes!("../../../assets/fonts/Inter-Regular.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-Medium.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"))
        .font(include_bytes!("../../../assets/fonts/Inter-Bold.ttf"))
        .font(include_bytes!("../../../assets/fonts/BeVietnamPro-SemiBold.ttf"))
        .font(include_bytes!("../../../assets/fonts/BeVietnamPro-Bold.ttf"))
        .font(include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"))
        .font(include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf"))
        .default_font(theme::FONT_UI)
        .antialiasing(true)
        .window(win_settings)
        .run()
}
