//! Native Windows 11 borderless window guard (`WM_STYLECHANGING`) & DWM Dark/Light border sync.
//!
//! Prevents `winit` style reconstruction from restoring `WS_SYSMENU` on maximize / Aero Snap / restore
//! (which otherwise causes Windows 11 DWM to flash a white native title bar or ghost `_ [] x` buttons),
//! and keeps DWM immersive dark mode, rounded corners, border color, and caption backdrop color
//! synchronized with MinImage's Darkroom (`#121215`) and Warm Gallery Light (`#F6F5F3`) modes.

use iced::{window, Task};

/// Applies the Win11 `WM_STYLECHANGING` guard and syncs DWM dark/light border attributes.
pub fn sync_window_chrome<M: Send + 'static>(
    id: window::Id,
    is_light: bool,
    on_done: fn() -> M,
) -> Task<M> {
    window::run(id, move |win| {
        #[cfg(target_os = "windows")]
        apply_win32_chrome(win, is_light);
        #[cfg(not(target_os = "windows"))]
        let _ = (win, is_light);
        on_done()
    })
}

#[cfg(target_os = "windows")]
mod win32_impl {
    use core::ffi::c_void;

    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, STYLESTRUCT,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WM_NCDESTROY,
        WM_STYLECHANGING, WS_SYSMENU,
    };

    const MINIMAGE_FRAMELESS_SUBCLASS_ID: usize = 0x4D49_4E49; // "MINI"

    /// Converts `(R, G, B)` bytes to Win32 `COLORREF` (`0x00BBGGRR`).
    const fn colorref(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    unsafe extern "system" fn frameless_style_guard_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uid_subclass: usize,
        _dw_ref_data: usize,
    ) -> LRESULT {
        if msg == WM_STYLECHANGING && (wparam as i32) == GWL_STYLE && lparam != 0 {
            let ss = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
            ss.styleNew &= !WS_SYSMENU;
        } else if msg == WM_NCDESTROY {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(frameless_style_guard_proc), uid_subclass);
            }
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    pub fn apply_win32_chrome(win: &dyn iced::window::Window, is_light: bool) {
        let hwnd: HWND = match win.window_handle() {
            Ok(handle) => match handle.as_raw() {
                RawWindowHandle::Win32(h) => h.hwnd.get() as *mut c_void,
                _ => return,
            },
            Err(_) => return,
        };

        unsafe {
            // 1. Idempotently install WM_STYLECHANGING guard and strip WS_SYSMENU immediately
            let _ = SetWindowSubclass(
                hwnd,
                Some(frameless_style_guard_proc),
                MINIMAGE_FRAMELESS_SUBCLASS_ID,
                0,
            );
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            if (style & (WS_SYSMENU as isize)) != 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_SYSMENU as isize));
                let _ = SetWindowPos(
                    hwnd,
                    core::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }

            // 2. Sync DWM Immersive Dark Mode polarity (Win10 2004+ & Win11)
            let dark_mode: BOOL = if is_light { 0 } else { 1 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_mode as *const BOOL as *const c_void,
                core::mem::size_of::<BOOL>() as u32,
            );

            // 3. Crisp Windows 11 rounded corners
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &round as *const _ as *const c_void,
                core::mem::size_of_val(&round) as u32,
            );

            // 4. Sync Windows 11 1px frame border & caption color (prevents white flash on resize/snap)
            let border_color: u32 = if is_light {
                colorref(0xD2, 0xCE, 0xC8) // Warm Gallery subtle stone hairline
            } else {
                colorref(0x2A, 0x28, 0x33) // Darkroom Plum-Slate graphite hairline
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                &border_color as *const u32 as *const c_void,
                core::mem::size_of::<u32>() as u32,
            );

            let caption_color: u32 = if is_light {
                colorref(0xF6, 0xF5, 0xF3) // Warm Gallery Light (#F6F5F3)
            } else {
                colorref(0x12, 0x12, 0x15) // Photographic Darkroom (#121215)
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR as u32,
                &caption_color as *const u32 as *const c_void,
                core::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(target_os = "windows")]
use win32_impl::apply_win32_chrome;
