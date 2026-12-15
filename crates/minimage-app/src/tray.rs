use tokio::sync::mpsc::UnboundedSender;

use crate::i18n::Lang;
use crate::state::ExternalSignal;

#[cfg(target_os = "windows")]
mod win_tray {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct NativeTray {
        _tray: TrayIcon,
    }

    impl NativeTray {
        pub fn start(tx: UnboundedSender<ExternalSignal>, lang: Lang) -> Option<Self> {
            let menu = Menu::new();
            let open_item = MenuItem::new(
                lang.t("Mở MinImage", "Open MinImage"),
                true,
                None,
            );
            let quit_item = MenuItem::new(
                lang.t("Thoát hoàn toàn", "Quit MinImage"),
                true,
                None,
            );
            let open_id = open_item.id().clone();
            let quit_id = quit_item.id().clone();
            let _ = menu.append(&open_item);
            let _ = menu.append(&quit_item);

            // Generate crisp 32x32 Obsidian Aperture RGBA icon in-memory (0 disk I/O!)
            let icon = build_aperture_tray_icon();

            let tray = TrayIconBuilder::new()
                .with_tooltip("MinImage — Aero Prism Native DX12")
                .with_menu(Box::new(menu))
                .with_icon(icon)
                .build()
                .ok()?;

            // Lightweight background pump forwarding menu/click events directly into Iced's channel
            // and exiting cleanly when the app shuts down.
            std::thread::Builder::new()
                .name("minimage-tray-events".to_string())
                .spawn(move || loop {
                    if tx.is_closed() {
                        break;
                    }
                    if let Ok(ev) = MenuEvent::receiver().try_recv() {
                        if ev.id == open_id {
                            if tx.send(ExternalSignal::FocusWindow).is_err() {
                                break;
                            }
                        } else if ev.id == quit_id {
                            let _ = tx.send(ExternalSignal::ExitApp);
                            break;
                        }
                    }
                    if let Ok(TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }) = TrayIconEvent::receiver().try_recv()
                    {
                        if tx.send(ExternalSignal::FocusWindow).is_err() {
                            break;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                })
                .ok();

            Some(Self { _tray: tray })
        }
    }

    fn build_aperture_tray_icon() -> Icon {
        let size = 32u32;
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                let nx = (x as f32 + 0.5) / size as f32;
                let ny = (y as f32 + 0.5) / size as f32;
                let dx = (nx - 0.5).abs() - 0.34;
                let dy = (ny - 0.5).abs() - 0.34;
                let sd = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 0.14;
                let idx = ((y * size + x) * 4) as usize;
                if sd <= 0.0 {
                    let t = (nx * 0.55 + ny * 0.45).clamp(0.0, 1.0);
                    let mut r = (59.0 * (1.0 - t) + 30.0 * t) as u8;
                    let mut g = (130.0 * (1.0 - t) + 41.0 * t) as u8;
                    let mut b = (246.0 * (1.0 - t) + 99.0 * t) as u8;
                    let d_center = (nx - 0.5).hypot(ny - 0.54);
                    if d_center < 0.12 {
                        r = 255;
                        g = 255;
                        b = 255;
                    } else if (d_center - 0.25).abs() < 0.045 {
                        r = 220;
                        g = 240;
                        b = 255;
                    }
                    rgba[idx] = r;
                    rgba[idx + 1] = g;
                    rgba[idx + 2] = b;
                    rgba[idx + 3] = 255;
                }
            }
        }
        Icon::from_rgba(rgba, size, size).expect("valid tray RGBA icon")
    }
}

#[cfg(target_os = "windows")]
pub use win_tray::NativeTray;

#[cfg(not(target_os = "windows"))]
pub struct NativeTray;

#[cfg(not(target_os = "windows"))]
impl NativeTray {
    pub fn start(_tx: UnboundedSender<ExternalSignal>, _lang: Lang) -> Option<Self> {
        None
    }
}
