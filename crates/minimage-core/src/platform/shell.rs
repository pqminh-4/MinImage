use std::cmp::Ordering;
use std::path::Path;

/// Natural filename comparison matching Windows Explorer (`StrCmpLogicalW`) ordering:
/// `IMG_2.ARW` sorts before `IMG_10.ARW`, case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();

    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ca), Some(&cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let mut na = String::new();
                    let mut nb = String::new();
                    while let Some(&c) = ia.peek() {
                        if c.is_ascii_digit() {
                            na.push(c);
                            ia.next();
                        } else {
                            break;
                        }
                    }
                    while let Some(&c) = ib.peek() {
                        if c.is_ascii_digit() {
                            nb.push(c);
                            ib.next();
                        } else {
                            break;
                        }
                    }
                    let ta = na.trim_start_matches('0');
                    let tb = nb.trim_start_matches('0');
                    let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    let len_ord = na.len().cmp(&nb.len());
                    if len_ord != Ordering::Equal {
                        return len_ord;
                    }
                } else {
                    let la = ca.to_lowercase();
                    let lb = cb.to_lowercase();
                    let ord = la.cmp(lb);
                    ia.next();
                    ib.next();
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
            }
        }
    }
}

/// Reveals the given file selected in Windows Explorer (handles spaces in paths properly via raw_arg).
pub fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let raw = abs.to_string_lossy().replace('/', "\\");
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        std::process::Command::new("explorer.exe")
            .raw_arg(format!(r#"/select,"{clean}""#))
            .spawn()
            .map_err(|e| format!("Failed opening Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Explorer reveal is only supported on Windows".to_string())
    }
}

/// Opens Windows 11 Default Apps directly on MinImage's registered capabilities page.
pub fn open_default_apps_settings() -> Result<(), String> {
    crate::platform::file_assoc::register_and_open_minimage_default_apps().map(|_| ())
}

/// Moves a file safely to the Windows Recycle Bin instead of permanent deletion.
pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("File does not exist".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::{
            SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FO_DELETE, SHFILEOPSTRUCTW,
        };

        // SHFileOperationW requires an absolute path without \\?\ verbatim prefix to use Recycle Bin reliably
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let raw = abs.to_string_lossy().replace('/', "\\");
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);

        let mut wide: Vec<u16> = OsStr::new(clean).encode_wide().collect();
        wide.push(0);
        wide.push(0); // Double null-terminated as required by SHFileOperationW

        let mut op = SHFILEOPSTRUCTW {
            hwnd: Default::default(),
            wFunc: FO_DELETE,
            pFrom: PCWSTR(wide.as_ptr()),
            pTo: PCWSTR::null(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
            fAnyOperationsAborted: Default::default(),
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: PCWSTR::null(),
        };

        let code = unsafe { SHFileOperationW(&mut op) };
        if code != 0 {
            return Err(format!("SHFileOperationW recycle failed with code {code}"));
        }
        if op.fAnyOperationsAborted.as_bool() {
            return Err("Recycle Bin operation was aborted".to_string());
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}
