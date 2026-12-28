use std::fs;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "MinImage";
pub const APP_PUBLISHER: &str = "MinImage Studio";
pub const APP_EXE: &str = "minimage.exe";
pub const APP_DESC: &str =
    "Native DX12 Image Viewer (RAW, HEIC, AVIF, WebP, PSD), Batch Compressor & Offline AI Studio";

/// Minimum free disk space required before extracting MinImage binaries (75 MiB).
pub const MIN_REQUIRED_INSTALL_BYTES: u64 = 75 * 1024 * 1024;

pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MinImage";
pub const CAPABILITIES_SUBKEY: &str = r"Software\MinImage\Capabilities";
pub const PROGID_IMAGE: &str = "MinImage.Image";
pub const PROGID_PSD: &str = "MinImage.PSD";
pub const PROGID_RAW: &str = "MinImage.RAW";

#[derive(Debug, Clone, Copy)]
pub struct ExtSpec {
    pub ext: &'static str,
    pub prog_id: &'static str,
}

/// Complete registry of all 42 supported image, PSD, and Camera RAW extensions (1-to-1 with minimage-core).
pub const ALL_EXT_SPECS: &[ExtSpec] = &[
    // Standard & Next-Gen Images (19)
    ExtSpec { ext: ".jpg", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".jpeg", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".jpe", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".jfif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".png", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".webp", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".avif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".heic", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".heif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".hif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".jxl", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".tif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".tiff", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".bmp", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".gif", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".svg", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".ico", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".tga", prog_id: PROGID_IMAGE },
    ExtSpec { ext: ".qoi", prog_id: PROGID_IMAGE },
    // Photoshop Documents (2)
    ExtSpec { ext: ".psd", prog_id: PROGID_PSD },
    ExtSpec { ext: ".psb", prog_id: PROGID_PSD },
    // All 21 Camera RAW Formats
    ExtSpec { ext: ".arw", prog_id: PROGID_RAW },
    ExtSpec { ext: ".cr2", prog_id: PROGID_RAW },
    ExtSpec { ext: ".cr3", prog_id: PROGID_RAW },
    ExtSpec { ext: ".nef", prog_id: PROGID_RAW },
    ExtSpec { ext: ".nrw", prog_id: PROGID_RAW },
    ExtSpec { ext: ".dng", prog_id: PROGID_RAW },
    ExtSpec { ext: ".raf", prog_id: PROGID_RAW },
    ExtSpec { ext: ".orf", prog_id: PROGID_RAW },
    ExtSpec { ext: ".rw2", prog_id: PROGID_RAW },
    ExtSpec { ext: ".pef", prog_id: PROGID_RAW },
    ExtSpec { ext: ".srw", prog_id: PROGID_RAW },
    ExtSpec { ext: ".srf", prog_id: PROGID_RAW },
    ExtSpec { ext: ".sr2", prog_id: PROGID_RAW },
    ExtSpec { ext: ".erf", prog_id: PROGID_RAW },
    ExtSpec { ext: ".kdc", prog_id: PROGID_RAW },
    ExtSpec { ext: ".dcr", prog_id: PROGID_RAW },
    ExtSpec { ext: ".mrw", prog_id: PROGID_RAW },
    ExtSpec { ext: ".mos", prog_id: PROGID_RAW },
    ExtSpec { ext: ".3fr", prog_id: PROGID_RAW },
    ExtSpec { ext: ".iiq", prog_id: PROGID_RAW },
    ExtSpec { ext: ".x3f", prog_id: PROGID_RAW },
];

#[derive(Debug, Clone, Default)]
pub struct CliConfig {
    pub silent: bool,
    pub relaunch: bool,
    pub uninstall: bool,
    pub custom_dir: Option<PathBuf>,
    pub qa_capture_path: Option<PathBuf>,
    pub qa_mode: Option<String>,
    pub qa_lang: Option<String>,
    pub qa_theme: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExistingInstall {
    pub install_dir: PathBuf,
    pub version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InstallConfig {
    pub install_dir: PathBuf,
    pub create_desktop_shortcut: bool,
    pub add_context_menu: bool,
    pub register_file_associations: bool,
    pub silent_preserve_desktop_choice: bool,
}

#[derive(Debug, Clone)]
pub struct InstallProgressUpdate {
    pub progress: f32, // 0.0 ..= 1.0
    pub step_key: String,
    pub detail: String,
}

/// Parses raw Windows command line supporting silent `/S`, `/RELAUNCH`,
/// `/D=C:\Unquoted Path With Spaces`, `--uninstall`, and `--qa-*`.
pub fn parse_cli_from_raw(raw: &str) -> CliConfig {
    let mut cfg = CliConfig::default();

    // Extract trailing `/D=<unquoted path>` FIRST before tokenizing spaces!
    let main_part = if let Some(idx) = find_d_flag_index(raw) {
        let dir_str = raw[idx + 3..].trim().trim_matches('"');
        if !dir_str.is_empty() {
            cfg.custom_dir = Some(PathBuf::from(dir_str));
        }
        &raw[..idx]
    } else {
        raw
    };

    let tokens = split_windows_cmdline(main_part);
    let mut i = 1usize; // Skip argv[0]
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        let lower = tok.to_ascii_lowercase();
        match lower.as_str() {
            "/s" | "--silent" | "-s" => cfg.silent = true,
            "/relaunch" | "--relaunch" => cfg.relaunch = true,
            "--uninstall" | "/uninstall" => cfg.uninstall = true,
            "--qa-capture" => {
                if let Some(p) = tokens.get(i + 1) {
                    cfg.qa_capture_path = Some(PathBuf::from(p));
                    i += 2;
                    continue;
                }
            }
            "--qa-mode" => {
                if let Some(m) = tokens.get(i + 1) {
                    cfg.qa_mode = Some(m.to_ascii_lowercase());
                    i += 2;
                    continue;
                }
            }
            "--qa-lang" => {
                if let Some(l) = tokens.get(i + 1) {
                    cfg.qa_lang = Some(l.to_ascii_lowercase());
                    i += 2;
                    continue;
                }
            }
            "--qa-light" => cfg.qa_theme = Some("light".to_string()),
            "--qa-dark" => cfg.qa_theme = Some("dark".to_string()),
            _ => {}
        }
        i += 1;
    }

    cfg
}

fn find_d_flag_index(raw: &str) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut in_quotes = false;
    let mut i = 0usize;
    while i + 3 <= bytes.len() {
        if bytes[i] == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes
            && (i == 0 || bytes[i - 1].is_ascii_whitespace())
            && bytes[i] == b'/'
            && (bytes[i + 1] == b'D' || bytes[i + 1] == b'd')
            && bytes[i + 2] == b'='
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn split_windows_cmdline(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in s.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn parse_current_cli() -> CliConfig {
    #[cfg(target_os = "windows")]
    {
        let raw = unsafe {
            let ptr = windows::Win32::System::Environment::GetCommandLineW();
            if ptr.is_null() {
                String::new()
            } else {
                let mut len = 0usize;
                while *ptr.0.add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(ptr.0, len))
            }
        };
        if !raw.is_empty() {
            return parse_cli_from_raw(&raw);
        }
    }
    let joined = std::env::args()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    parse_cli_from_raw(&joined)
}

pub fn default_install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("Programs").join(APP_NAME);
        }
    }
    PathBuf::from(r"C:\MinImage")
}

pub fn user_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("MinImage");
        }
    }
    PathBuf::from(".minimage")
}

pub fn measure_dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            total = total.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
        } else if p.is_dir() {
            total = total.saturating_add(measure_dir_bytes(&p));
        }
    }
    total
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::time::{Duration, Instant};

    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn clean_win_path(p: &Path) -> String {
        let s = p.to_string_lossy();
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
    }

    pub fn detect_system_prefers_vi() -> bool {
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
        if len > 0 {
            let locale = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
            return locale.to_ascii_lowercase().starts_with("vi");
        }
        true
    }

    /// Reads Windows `AppsUseLightTheme` (`1` = Light, `0` = Dark) so the installer matches OS theme automatically.
    pub fn detect_system_prefers_light() -> bool {
        query_hkcu_dword(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "AppsUseLightTheme",
        )
        .map(|v| v != 0)
        .unwrap_or(false)
    }

    /// Synchronizes Windows 11 DWM immersive dark mode, rounded corners, border color, and caption color.
    pub fn apply_installer_win32_chrome(win: &dyn iced::window::Window, is_light: bool) {
        use core::ffi::c_void;
        use raw_window_handle::RawWindowHandle;
        use windows::Win32::Foundation::{BOOL, HWND};
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        };

        let hwnd_ptr: *mut c_void = match win.window_handle() {
            Ok(h) => match h.as_raw() {
                RawWindowHandle::Win32(w) => w.hwnd.get() as *mut c_void,
                _ => return,
            },
            Err(_) => return,
        };
        let hwnd = HWND(hwnd_ptr);

        let colorref = |r: u8, g: u8, b: u8| -> u32 {
            (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
        };

        unsafe {
            let dark_mode = BOOL::from(!is_light);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_mode as *const BOOL as *const c_void,
                core::mem::size_of::<BOOL>() as u32,
            );
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &round as *const _ as *const c_void,
                core::mem::size_of_val(&round) as u32,
            );
            let border = if is_light {
                colorref(0xD2, 0xCE, 0xC8)
            } else {
                colorref(0x2A, 0x28, 0x33)
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border as *const u32 as *const c_void,
                core::mem::size_of::<u32>() as u32,
            );
            let caption = if is_light {
                colorref(0xF6, 0xF5, 0xF3)
            } else {
                colorref(0x12, 0x12, 0x15)
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption as *const u32 as *const c_void,
                core::mem::size_of::<u32>() as u32,
            );
        }
    }

    fn query_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
        }
        .is_err()
        {
            return None;
        }
        let name_w = to_wide(value_name);
        let mut val = 0u32;
        let mut len = core::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(name_w.as_ptr()),
                None,
                None,
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut len),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        (ok.is_ok() && len == 4).then_some(val)
    }

    pub fn query_free_disk_bytes(path: &Path) -> Option<u64> {
        let mut probe = path.to_path_buf();
        while !probe.exists() {
            if !probe.pop() {
                break;
            }
        }
        let target = if probe.as_os_str().is_empty() {
            PathBuf::from(r"C:\")
        } else {
            probe
        };
        let wide = to_wide(&clean_win_path(&target));
        let mut free_avail = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_avail), None, None).is_ok()
        };
        ok.then_some(free_avail)
    }

    fn set_hkcu_sz(subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
        };
        if status.is_err() {
            return Err(format!("RegCreateKeyExW({subkey}) failed: {status:?}"));
        }
        let name_w = value_name.map(to_wide);
        let name_ptr = match &name_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };
        let data_w = to_wide(data);
        let bytes = unsafe {
            std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2)
        };
        let res = unsafe { RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(bytes)) };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if res.is_err() {
            return Err(format!("RegSetValueExW({subkey}) failed: {res:?}"));
        }
        Ok(())
    }

    fn set_hkcu_dword(subkey: &str, value_name: &str, val: u32) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
        };
        if status.is_err() {
            return Err(format!("RegCreateKeyExW({subkey}) failed: {status:?}"));
        }
        let name_w = to_wide(value_name);
        let bytes = val.to_le_bytes();
        let res = unsafe {
            RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_DWORD, Some(&bytes))
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if res.is_err() {
            return Err(format!("RegSetValueExW({subkey}\\{value_name}) failed: {res:?}"));
        }
        Ok(())
    }

    fn query_hkcu_sz(subkey: &str, value_name: Option<&str>) -> Option<String> {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
        }
        .is_err()
        {
            return None;
        }
        let name_w = value_name.map(to_wide);
        let name_ptr = match &name_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };
        let mut len = 0u32;
        let ok = unsafe { RegQueryValueExW(hkey, name_ptr, None, None, None, Some(&mut len)) };
        if ok.is_err() || len < 2 {
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok2 = unsafe {
            RegQueryValueExW(
                hkey,
                name_ptr,
                None,
                None,
                Some(buf.as_mut_ptr()),
                Some(&mut len),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if ok2.is_err() {
            return None;
        }
        let u16s: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&v| v != 0)
            .collect();
        Some(String::from_utf16_lossy(&u16s))
    }

    fn delete_hkcu_tree(subkey: &str) {
        let subkey_w = to_wide(subkey);
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()));
        }
    }

    fn delete_hkcu_value(subkey: &str, value_name: &str) {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                KEY_WRITE,
                &mut hkey,
            )
        }
        .is_ok()
        {
            let name_w = to_wide(value_name);
            unsafe {
                let _ = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
                let _ = RegCloseKey(hkey);
            }
        }
    }

    pub fn detect_existing_install() -> Option<ExistingInstall> {
        let dir_str = query_hkcu_sz(r"Software\MinImage", Some("InstallDir"))?;
        let dir = PathBuf::from(&dir_str);
        if !dir.join(APP_EXE).exists() {
            return None;
        }
        let ver = query_hkcu_sz(UNINSTALL_KEY, Some("DisplayVersion"));
        Some(ExistingInstall {
            install_dir: dir,
            version: ver,
        })
    }

    /// Sends graceful `--quit` to any running MinImage instance, waits cleanly for file locks
    /// to release, and falls back to `taskkill` only if an older/stuck instance refuses to exit.
    pub fn graceful_close_minimage(install_dir: &Path) {
        let exe = install_dir.join(APP_EXE);
        if exe.exists() {
            let _ = std::process::Command::new(&exe)
                .arg("--quit")
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            let deadline = Instant::now() + Duration::from_millis(1600);
            while Instant::now() < deadline {
                if fs::OpenOptions::new().write(true).open(&exe).is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(80));
            }
        }
        // Fallback if another instance outside install_dir or a stuck instance holds the lock
        let _ = std::process::Command::new("taskkill")
            .args(["/IM", APP_EXE])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        std::thread::sleep(Duration::from_millis(300));
        if exe.exists() && fs::OpenOptions::new().write(true).open(&exe).is_err() {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", APP_EXE])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            std::thread::sleep(Duration::from_millis(350));
        }
    }

    pub fn start_menu_dir() -> Option<PathBuf> {
        std::env::var("APPDATA").ok().map(|a| {
            PathBuf::from(a)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(APP_NAME)
        })
    }

    pub fn desktop_shortcut_path() -> Option<PathBuf> {
        std::env::var("USERPROFILE")
            .ok()
            .map(|u| PathBuf::from(u).join("Desktop").join(format!("{APP_NAME}.lnk")))
    }

    /// Creates a crisp native Windows `.lnk` shortcut via COM `IShellLinkW` (zero PowerShell/VBS!).
    pub fn create_windows_shortcut(
        lnk_path: &Path,
        target_exe: &Path,
        args: &str,
        description: &str,
        icon_exe: &Path,
    ) -> Result<(), String> {
        if let Some(parent) = lnk_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();

            let res: Result<(), String> = (|| {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("CoCreateInstance(ShellLink) failed: {e}"))?;

                let target_w = to_wide(&clean_win_path(target_exe));
                link.SetPath(PCWSTR(target_w.as_ptr()))
                    .map_err(|e| format!("IShellLink::SetPath failed: {e}"))?;

                if let Some(wd) = target_exe.parent() {
                    let wd_w = to_wide(&clean_win_path(wd));
                    let _ = link.SetWorkingDirectory(PCWSTR(wd_w.as_ptr()));
                }
                if !args.is_empty() {
                    let args_w = to_wide(args);
                    let _ = link.SetArguments(PCWSTR(args_w.as_ptr()));
                }
                let desc_w = to_wide(description);
                let _ = link.SetDescription(PCWSTR(desc_w.as_ptr()));
                let icon_w = to_wide(&clean_win_path(icon_exe));
                let _ = link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0);

                let persist: IPersistFile = link
                    .cast()
                    .map_err(|e| format!("QueryInterface(IPersistFile) failed: {e}"))?;
                let lnk_w = to_wide(&clean_win_path(lnk_path));
                persist
                    .Save(PCWSTR(lnk_w.as_ptr()), true)
                    .map_err(|e| format!("IPersistFile::Save failed: {e}"))?;
                Ok(())
            })();

            if should_uninit {
                CoUninitialize();
            }
            res
        }
    }

    fn register_progid(prog_id: &str, desc: &str, exe_str: &str) -> Result<(), String> {
        let base = format!(r"Software\Classes\{prog_id}");
        let icon = format!(r#""{exe_str}",0"#);
        let cmd = format!(r#""{exe_str}" "%1""#);

        set_hkcu_sz(&base, None, desc)?;
        set_hkcu_sz(&base, Some("FriendlyTypeName"), desc)?;
        set_hkcu_sz(&format!(r"{base}\DefaultIcon"), None, &icon)?;
        set_hkcu_sz(&format!(r"{base}\Application"), Some("ApplicationName"), APP_NAME)?;
        set_hkcu_sz(
            &format!(r"{base}\Application"),
            Some("ApplicationCompany"),
            APP_PUBLISHER,
        )?;
        set_hkcu_sz(
            &format!(r"{base}\Application"),
            Some("ApplicationDescription"),
            APP_DESC,
        )?;
        set_hkcu_sz(&format!(r"{base}\Application"), Some("ApplicationIcon"), &icon)?;
        set_hkcu_sz(&format!(r"{base}\shell"), None, "open")?;
        set_hkcu_sz(&format!(r"{base}\shell\open"), None, "Open with MinImage")?;
        set_hkcu_sz(
            &format!(r"{base}\shell\open"),
            Some("FriendlyAppName"),
            APP_NAME,
        )?;
        set_hkcu_sz(&format!(r"{base}\shell\open"), Some("Icon"), &icon)?;
        set_hkcu_sz(&format!(r"{base}\shell\open\command"), None, &cmd)?;
        Ok(())
    }

    pub fn write_install_registry(
        cfg: &InstallConfig,
        installed_bytes: u64,
    ) -> Result<(), String> {
        let dir_str = clean_win_path(&cfg.install_dir);
        let exe_str = clean_win_path(&cfg.install_dir.join(APP_EXE));
        let uninst_str = clean_win_path(&cfg.install_dir.join("Uninstall.exe"));
        let icon = format!(r#""{exe_str}",0"#);

        // 1. Add/Remove Programs & InstallDir metadata
        set_hkcu_sz(r"Software\MinImage", Some("InstallDir"), &dir_str)?;
        set_hkcu_sz(UNINSTALL_KEY, Some("DisplayName"), APP_NAME)?;
        set_hkcu_sz(
            UNINSTALL_KEY,
            Some("DisplayVersion"),
            env!("CARGO_PKG_VERSION"),
        )?;
        set_hkcu_sz(UNINSTALL_KEY, Some("Publisher"), APP_PUBLISHER)?;
        set_hkcu_sz(UNINSTALL_KEY, Some("DisplayIcon"), &icon)?;
        set_hkcu_sz(
            UNINSTALL_KEY,
            Some("UninstallString"),
            &format!(r#""{uninst_str}" --uninstall"#),
        )?;
        set_hkcu_sz(
            UNINSTALL_KEY,
            Some("QuietUninstallString"),
            &format!(r#""{uninst_str}" --uninstall /S"#),
        )?;
        set_hkcu_dword(UNINSTALL_KEY, "NoModify", 1)?;
        set_hkcu_dword(UNINSTALL_KEY, "NoRepair", 1)?;
        let kb = (installed_bytes / 1024).min(u32::MAX as u64) as u32;
        set_hkcu_dword(UNINSTALL_KEY, "EstimatedSize", kb)?;

        // 2. All 42 image + 21 Camera RAW Windows 11 Default Apps Capabilities
        if cfg.register_file_associations {
            register_progid(PROGID_IMAGE, "MinImage Image", &exe_str)?;
            register_progid(PROGID_PSD, "MinImage Photoshop Document", &exe_str)?;
            register_progid(PROGID_RAW, "MinImage Camera RAW", &exe_str)?;

            let app_key = format!(r"Software\Classes\Applications\{APP_EXE}");
            set_hkcu_sz(&app_key, Some("FriendlyAppName"), APP_NAME)?;
            set_hkcu_sz(&format!(r"{app_key}\DefaultIcon"), None, &icon)?;
            set_hkcu_sz(&format!(r"{app_key}\shell\open"), None, "Open with MinImage")?;
            set_hkcu_sz(
                &format!(r"{app_key}\shell\open"),
                Some("FriendlyAppName"),
                APP_NAME,
            )?;
            set_hkcu_sz(&format!(r"{app_key}\shell\open"), Some("Icon"), &icon)?;
            set_hkcu_sz(
                &format!(r"{app_key}\shell\open\command"),
                None,
                &format!(r#""{exe_str}" "%1""#),
            )?;

            set_hkcu_sz(CAPABILITIES_SUBKEY, Some("ApplicationName"), APP_NAME)?;
            set_hkcu_sz(
                CAPABILITIES_SUBKEY,
                Some("ApplicationDescription"),
                APP_DESC,
            )?;
            set_hkcu_sz(CAPABILITIES_SUBKEY, Some("ApplicationIcon"), &icon)?;

            let file_assoc_key = format!(r"{CAPABILITIES_SUBKEY}\FileAssociations");
            let supp_key = format!(r"{app_key}\SupportedTypes");
            for spec in ALL_EXT_SPECS {
                set_hkcu_sz(&file_assoc_key, Some(spec.ext), spec.prog_id)?;
                set_hkcu_sz(
                    &format!(r"Software\Classes\{}", spec.ext),
                    Some("PerceivedType"),
                    "image",
                )?;
                set_hkcu_sz(
                    &format!(r"Software\Classes\{}\OpenWithProgids", spec.ext),
                    Some(spec.prog_id),
                    "",
                )?;
                set_hkcu_sz(&supp_key, Some(spec.ext), "")?;
            }

            set_hkcu_sz(
                r"Software\RegisteredApplications",
                Some(APP_NAME),
                CAPABILITIES_SUBKEY,
            )?;
        }

        // 3. Windows Explorer Context Menu
        if cfg.add_context_menu {
            let img_shell = r"Software\Classes\SystemFileAssociations\image\shell\MinImageOpen";
            set_hkcu_sz(img_shell, None, "Open with MinImage")?;
            set_hkcu_sz(img_shell, Some("Icon"), &icon)?;
            set_hkcu_sz(
                &format!(r"{img_shell}\command"),
                None,
                &format!(r#""{exe_str}" "%1""#),
            )?;

            let dir_shell = r"Software\Classes\Directory\shell\MinImageBrowse";
            set_hkcu_sz(dir_shell, None, "Browse Folder in MinImage")?;
            set_hkcu_sz(dir_shell, Some("Icon"), &icon)?;
            set_hkcu_sz(
                &format!(r"{dir_shell}\command"),
                None,
                &format!(r#""{exe_str}" "%1""#),
            )?;
        }

        notify_shell_assoc_changed();
        Ok(())
    }

    pub fn remove_all_registry() {
        delete_hkcu_tree(UNINSTALL_KEY);
        delete_hkcu_value(r"Software\RegisteredApplications", APP_NAME);
        delete_hkcu_tree(r"Software\MinImage");
        delete_hkcu_tree(&format!(r"Software\Classes\{PROGID_IMAGE}"));
        delete_hkcu_tree(&format!(r"Software\Classes\{PROGID_PSD}"));
        delete_hkcu_tree(&format!(r"Software\Classes\{PROGID_RAW}"));
        delete_hkcu_tree(&format!(r"Software\Classes\Applications\{APP_EXE}"));
        delete_hkcu_tree(r"Software\Classes\SystemFileAssociations\image\shell\MinImageOpen");
        delete_hkcu_tree(r"Software\Classes\Directory\shell\MinImageBrowse");

        for spec in ALL_EXT_SPECS {
            delete_hkcu_value(
                &format!(r"Software\Classes\{}\OpenWithProgids", spec.ext),
                spec.prog_id,
            );
            if let Some(cur) = query_hkcu_sz(&format!(r"Software\Classes\{}", spec.ext), None) {
                if cur == spec.prog_id {
                    delete_hkcu_value(&format!(r"Software\Classes\{}", spec.ext), "");
                }
            }
        }
        notify_shell_assoc_changed();
    }

    fn notify_shell_assoc_changed() {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }

    pub fn launch_minimage(install_dir: &Path, post_update: bool) -> Result<(), String> {
        let exe = install_dir.join(APP_EXE);
        let mut cmd = std::process::Command::new(&exe);
        if post_update {
            cmd.arg("--post-update");
        }
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map_err(|e| format!("Failed launching {}: {e}", exe.display()))?;
        Ok(())
    }

    pub fn open_windows_default_apps() -> Result<(), String> {
        let uri = format!("ms-settings:defaultapps?registeredAppUser={APP_NAME}");
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &uri])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed opening Windows Default Apps: {e}"))?;
        Ok(())
    }

    /// Schedules clean background deletion of `Uninstall.exe` and empty `install_dir`
    /// right after the uninstaller exits.
    pub fn schedule_self_delete(install_dir: &Path) {
        let uninst = clean_win_path(&install_dir.join("Uninstall.exe"));
        let dir = clean_win_path(install_dir);
        // Use raw_arg + outer quotes so cmd.exe strips only the outer quotes and
        // preserves exact inner quotes around paths with spaces (no Rust CRT \" escaping).
        let raw = format!(
            "/C \"ping 127.0.0.1 -n 3 > nul & del /F /Q \"{uninst}\" & rmdir \"{dir}\" 2>nul\""
        );
        let _ = std::process::Command::new("cmd")
            .current_dir(std::env::temp_dir())
            .raw_arg(raw)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn();
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::*;

/// Estimates required free disk space from the embedded SFX footer (minimum 75 MiB).
pub fn estimate_required_install_bytes(setup_exe: &Path) -> u64 {
    match minimage_installer::sfx::read_sfx_footer(setup_exe) {
        Ok(footer) => {
            // Uncompressed EXE/DLL payloads are typically ~2.5-3.2x the LZMA2 stream + stub for Uninstall.exe
            let est = footer
                .payload_offset
                .saturating_add(footer.payload_len.saturating_mul(3))
                .saturating_add(8 * 1024 * 1024);
            est.max(MIN_REQUIRED_INSTALL_BYTES)
        }
        Err(_) => MIN_REQUIRED_INSTALL_BYTES,
    }
}

/// Counts bytes of existing MinImage binaries inside `install_dir` that will be overwritten in-place.
pub fn reclaimable_install_bytes(install_dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(install_dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name == APP_EXE || name == "uninstall.exe" || name.ends_with(".dll") {
            total = total.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
        }
    }
    total
}

/// Hard-blocks extraction if the destination volume does not have enough free disk space.
pub fn validate_free_disk_space(
    free_bytes: Option<u64>,
    reclaimable_bytes: u64,
    required_bytes: u64,
    target_dir: &Path,
) -> Result<(), String> {
    if let Some(free) = free_bytes {
        let effective = free.saturating_add(reclaimable_bytes);
        if effective < required_bytes {
            return Err(format!(
                "Insufficient free disk space at {} (available: {}, required: ~{}). Free up disk space or choose another folder.",
                target_dir.display(),
                format_bytes(free),
                format_bytes(required_bytes),
            ));
        }
    }
    Ok(())
}

/// Executes the complete end-to-end installation pipeline with progress callbacks.
pub fn perform_install<F>(
    setup_exe: &Path,
    cfg: &InstallConfig,
    mut on_progress: F,
) -> Result<u64, String>
where
    F: FnMut(InstallProgressUpdate),
{
    let required_bytes = estimate_required_install_bytes(setup_exe);
    let free_bytes = query_free_disk_bytes(&cfg.install_dir);
    let reclaimable = reclaimable_install_bytes(&cfg.install_dir);
    validate_free_disk_space(free_bytes, reclaimable, required_bytes, &cfg.install_dir)?;

    on_progress(InstallProgressUpdate {
        progress: 0.04,
        step_key: "close".to_string(),
        detail: String::new(),
    });
    graceful_close_minimage(&cfg.install_dir);

    let extracted =
        minimage_installer::sfx::extract_sfx_payload(setup_exe, &cfg.install_dir, |p, detail| {
        let (key, det) = if let Some(fname) = detail.strip_prefix("file:") {
            ("extract".to_string(), fname.to_string())
        } else {
            (detail, String::new())
        };
        on_progress(InstallProgressUpdate {
            progress: 0.08 + p * 0.78,
            step_key: key,
            detail: det,
        });
    })?;

    // Create Start Menu & Desktop Shortcuts via native COM IShellLinkW
    on_progress(InstallProgressUpdate {
        progress: 0.90,
        step_key: "shortcuts".to_string(),
        detail: String::new(),
    });
    let app_exe = cfg.install_dir.join(APP_EXE);
    let uninst_exe = cfg.install_dir.join("Uninstall.exe");

    if let Some(sm) = start_menu_dir() {
        let _ = create_windows_shortcut(
            &sm.join(format!("{APP_NAME}.lnk")),
            &app_exe,
            "",
            APP_DESC,
            &app_exe,
        );
        let _ = create_windows_shortcut(
            &sm.join(format!("Uninstall {APP_NAME}.lnk")),
            &uninst_exe,
            "--uninstall",
            "Uninstall MinImage",
            &app_exe,
        );
    }

    if let Some(desk) = desktop_shortcut_path() {
        let should_create = if cfg.silent_preserve_desktop_choice {
            desk.exists()
        } else {
            cfg.create_desktop_shortcut
        };
        if should_create {
            let _ = create_windows_shortcut(&desk, &app_exe, "", APP_DESC, &app_exe);
        }
    }

    // Write 42-format/21-RAW Windows 11 Registry + Add/Remove Programs + Context Menu
    on_progress(InstallProgressUpdate {
        progress: 0.95,
        step_key: "registry".to_string(),
        detail: String::new(),
    });
    let total_installed = extracted.total_uncompressed_bytes + extracted.uninstall_stub_bytes;
    write_install_registry(cfg, total_installed)?;

    on_progress(InstallProgressUpdate {
        progress: 1.0,
        step_key: "done".to_string(),
        detail: String::new(),
    });

    Ok(total_installed)
}

/// Executes complete clean uninstallation with optional user-data / AI-models preservation.
pub fn perform_uninstall<F>(
    install_dir: &Path,
    remove_user_data: bool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(InstallProgressUpdate),
{
    on_progress(InstallProgressUpdate {
        progress: 0.15,
        step_key: "close".to_string(),
        detail: String::new(),
    });
    graceful_close_minimage(install_dir);

    on_progress(InstallProgressUpdate {
        progress: 0.40,
        step_key: "files".to_string(),
        detail: String::new(),
    });
    for name in [APP_EXE, "DirectML.dll"] {
        let p = install_dir.join(name);
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
    }
    if let Ok(entries) = fs::read_dir(install_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
            {
                let _ = fs::remove_file(&p);
            }
        }
    }

    on_progress(InstallProgressUpdate {
        progress: 0.65,
        step_key: "shortcuts".to_string(),
        detail: String::new(),
    });
    if let Some(sm) = start_menu_dir() {
        let _ = fs::remove_dir_all(&sm);
    }
    if let Some(desk) = desktop_shortcut_path() {
        let _ = fs::remove_file(&desk);
    }

    on_progress(InstallProgressUpdate {
        progress: 0.82,
        step_key: "registry".to_string(),
        detail: String::new(),
    });
    remove_all_registry();

    if remove_user_data {
        on_progress(InstallProgressUpdate {
            progress: 0.92,
            step_key: "userdata".to_string(),
            detail: String::new(),
        });
        let ud = user_data_dir();
        if ud.exists() {
            let _ = fs::remove_dir_all(&ud);
        }
    }

    on_progress(InstallProgressUpdate {
        progress: 1.0,
        step_key: "done".to_string(),
        detail: String::new(),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parser_silent_and_dir_flags() {
        let raw = r#""C:\Temp\MinImage_2.2.0_x64-setup.exe" /S /RELAUNCH /D=C:\Users\Minh Nguyen\AppData\Local\Programs\MinImage"#;
        let cfg = parse_cli_from_raw(raw);
        assert!(cfg.silent);
        assert!(cfg.relaunch);
        assert!(!cfg.uninstall);
        assert_eq!(
            cfg.custom_dir,
            Some(PathBuf::from(
                r"C:\Users\Minh Nguyen\AppData\Local\Programs\MinImage"
            ))
        );

        let raw_un = r#""C:\Users\Đào Bảo\Programs\MinImage\Uninstall.exe" --uninstall /S"#;
        let cfg_un = parse_cli_from_raw(raw_un);
        assert!(cfg_un.uninstall);
        assert!(cfg_un.silent);
        assert!(!cfg_un.relaunch);
        assert_eq!(cfg_un.custom_dir, None);
    }

    #[test]
    fn test_42_extensions_table_completeness() {
        assert_eq!(ALL_EXT_SPECS.len(), 42);
        let std_n = ALL_EXT_SPECS
            .iter()
            .filter(|s| s.prog_id == PROGID_IMAGE)
            .count();
        let psd_n = ALL_EXT_SPECS
            .iter()
            .filter(|s| s.prog_id == PROGID_PSD)
            .count();
        let raw_n = ALL_EXT_SPECS
            .iter()
            .filter(|s| s.prog_id == PROGID_RAW)
            .count();
        assert_eq!(std_n, 19);
        assert_eq!(psd_n, 2);
        assert_eq!(raw_n, 21);
        assert!(ALL_EXT_SPECS.iter().any(|s| s.ext == ".arw"));
        assert!(ALL_EXT_SPECS.iter().any(|s| s.ext == ".cr3"));
        assert!(ALL_EXT_SPECS.iter().any(|s| s.ext == ".heic"));
        assert!(ALL_EXT_SPECS.iter().any(|s| s.ext == ".avif"));
        assert!(ALL_EXT_SPECS.iter().any(|s| s.ext == ".psd"));
    }

    #[test]
    fn test_validate_free_disk_space_blocks_low_space_and_allows_upgrade() {
        let dir = Path::new(r"C:\Users\Test\AppData\Local\Programs\MinImage");
        let req = 80 * 1024 * 1024;

        // Insufficient disk space must be blocked before extraction
        assert!(validate_free_disk_space(Some(20 * 1024 * 1024), 0, req, dir).is_err());

        // Exact boundary and sufficient space succeed
        assert!(validate_free_disk_space(Some(req), 0, req, dir).is_ok());
        assert!(validate_free_disk_space(Some(500 * 1024 * 1024), 0, req, dir).is_ok());

        // In-place upgrade counts reclaimable existing binaries cleanly
        assert!(
            validate_free_disk_space(Some(45 * 1024 * 1024), 40 * 1024 * 1024, req, dir).is_ok()
        );

        // Unknown volume query does not spuriously fail
        assert!(validate_free_disk_space(None, 0, req, dir).is_ok());
    }
}
