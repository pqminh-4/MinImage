use tokio::sync::mpsc::UnboundedSender;

use crate::i18n::Lang;
use crate::state::ExternalSignal;

#[cfg(target_os = "windows")]
mod win_tray {
    use std::cell::RefCell;

    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    const BRAND_LOGO_PNG: &[u8] = include_bytes!("../../../assets/icons/128x128.png");

    thread_local! {
        static TRAY_MENU_ITEMS: RefCell<Option<(MenuItem, MenuItem)>> = const { RefCell::new(None) };
    }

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

            TRAY_MENU_ITEMS.with(|slot| {
                *slot.borrow_mut() = Some((open_item, quit_item));
            });

            // Decode official MinLogo v2.0 PNG in-memory to crisp 32x32 RGBA (0 disk I/O!)
            let icon = build_brand_tray_icon();

            let tray = TrayIconBuilder::new()
                .with_tooltip("MinImage — Photographic Darkroom DX12")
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

    pub fn update_language(lang: Lang) {
        TRAY_MENU_ITEMS.with(|slot| {
            if let Some((open_item, quit_item)) = slot.borrow().as_ref() {
                open_item.set_text(lang.t("Mở MinImage", "Open MinImage"));
                quit_item.set_text(lang.t("Thoát hoàn toàn", "Quit MinImage"));
            }
        });
    }

    fn build_brand_tray_icon() -> Icon {
        if let Ok(decoded) = minimage_core::decoder::fast_raster::decode_png_fast(BRAND_LOGO_PNG) {
            let target = 32u32;
            let rgba = if decoded.width == target && decoded.height == target {
                decoded.rgba
            } else {
                minimage_core::decoder::resize_rgba_simd(
                    &decoded.rgba,
                    decoded.width,
                    decoded.height,
                    target,
                    target,
                )
                .unwrap_or(decoded.rgba)
            };
            let (w, h) = if rgba.len() == (target * target * 4) as usize {
                (target, target)
            } else {
                (decoded.width, decoded.height)
            };
            if let Ok(ic) = Icon::from_rgba(rgba, w, h) {
                return ic;
            }
        }
        // Fallback minimal Plum Slate icon if embedded PNG decode ever fails
        let size = 32u32;
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        for px in rgba.as_chunks_mut::<4>().0 {
            *px = [0x7C, 0x5C, 0xC4, 0xFF];
        }
        Icon::from_rgba(rgba, size, size).expect("valid tray RGBA icon")
    }
}

#[cfg(target_os = "windows")]
pub use win_tray::{update_language, NativeTray};

#[cfg(not(target_os = "windows"))]
pub struct NativeTray;

#[cfg(not(target_os = "windows"))]
impl NativeTray {
    pub fn start(_tx: UnboundedSender<ExternalSignal>, _lang: Lang) -> Option<Self> {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn update_language(_lang: Lang) {}
