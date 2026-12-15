use serde::{Deserialize, Serialize};

pub const APP_REG_NAME: &str = "MinImage";
pub const CAPABILITIES_SUBKEY: &str = r"Software\MinImage\Capabilities";

pub const PROGID_IMAGE: &str = "MinImage.Image";
pub const PROGID_PSD: &str = "MinImage.PSD";
pub const PROGID_RAW: &str = "MinImage.RAW";

#[derive(Debug, Clone, Copy)]
pub struct ExtSpec {
    pub ext: &'static str, // With leading dot, e.g. ".arw"
    pub prog_id: &'static str,
    pub category: &'static str, // "standard" | "psd" | "raw"
    pub show_in_dashboard: bool,
}

/// Complete registry of all 42 supported image, PSD, and Camera RAW extensions.
pub const ALL_EXT_SPECS: &[ExtSpec] = &[
    // Standard & Next-Gen Images
    ExtSpec { ext: ".jpg", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".jpeg", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".jpe", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".jfif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".png", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".webp", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".avif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".heic", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".heif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".hif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".jxl", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".tif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".tiff", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".bmp", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".gif", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".svg", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: true },
    ExtSpec { ext: ".ico", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".tga", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    ExtSpec { ext: ".qoi", prog_id: PROGID_IMAGE, category: "standard", show_in_dashboard: false },
    // Photoshop Documents
    ExtSpec { ext: ".psd", prog_id: PROGID_PSD, category: "psd", show_in_dashboard: true },
    ExtSpec { ext: ".psb", prog_id: PROGID_PSD, category: "psd", show_in_dashboard: true },
    // Camera RAW Digital Negatives (all 21 formats)
    ExtSpec { ext: ".arw", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".cr2", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".cr3", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".nef", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".nrw", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".dng", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".raf", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".orf", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".rw2", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".pef", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".srw", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: true },
    ExtSpec { ext: ".srf", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".sr2", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".erf", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".kdc", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".dcr", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".mrw", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".mos", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".3fr", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".iiq", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
    ExtSpec { ext: ".x3f", prog_id: PROGID_RAW, category: "raw", show_in_dashboard: false },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatAssocStatus {
    pub ext: String,
    pub category: String,
    pub is_default: bool,
    pub current_app: String,
    pub user_choice_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileAssociationReport {
    pub registered: bool,
    pub exe_path: String,
    pub total_supported: usize,
    pub raw_supported: usize,
    pub auto_claimed_count: usize,
    pub dashboard_owned_count: usize,
    pub dashboard_total_count: usize,
    pub items: Vec<FormatAssocStatus>,
}

#[cfg(target_os = "windows")]
mod win_impl {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;

    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::{
        AssocQueryStringW, SHChangeNotify, SHOpenWithDialog, ASSOCF_NONE, ASSOCSTR_EXECUTABLE,
        ASSOCSTR_FRIENDLYAPPNAME, OAIF_ALLOW_REGISTRATION, OAIF_FORCE_REGISTRATION,
        OAIF_REGISTER_EXT, OPENASINFO, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };

    use super::{
        FileAssociationReport, FormatAssocStatus, ALL_EXT_SPECS, APP_REG_NAME, CAPABILITIES_SUBKEY,
        PROGID_IMAGE, PROGID_PSD, PROGID_RAW,
    };

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn current_clean_exe() -> Result<(String, String), String> {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let raw = exe.to_string_lossy().to_string();
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string();
        let file_name = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("minimage.exe")
            .to_string();
        Ok((clean, file_name))
    }

    fn set_hkcu_sz(subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
        let subkey_w = to_wide_null(subkey);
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
            return Err(format!("RegCreateKeyExW({subkey}) failed: {:?}", status));
        }

        let name_w = value_name.map(to_wide_null);
        let name_ptr = match &name_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };
        let data_w = to_wide_null(data);
        let data_bytes = unsafe {
            std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2)
        };

        let write_res = unsafe {
            RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(data_bytes))
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if write_res.is_err() {
            return Err(format!("RegSetValueExW({subkey}) failed: {:?}", write_res));
        }
        Ok(())
    }

    fn query_hkcu_sz(subkey: &str, value_name: Option<&str>) -> Option<String> {
        let subkey_w = to_wide_null(subkey);
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status.is_err() {
            return None;
        }

        let name_w = value_name.map(to_wide_null);
        let name_ptr = match &name_w {
            Some(v) => PCWSTR(v.as_ptr()),
            None => PCWSTR::null(),
        };

        let mut byte_len = 0u32;
        let q1 = unsafe {
            RegQueryValueExW(hkey, name_ptr, None, None, None, Some(&mut byte_len))
        };
        if q1.is_err() || byte_len < 2 {
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            return None;
        }

        let mut buf = vec![0u8; byte_len as usize];
        let q2 = unsafe {
            RegQueryValueExW(
                hkey,
                name_ptr,
                None,
                None,
                Some(buf.as_mut_ptr()),
                Some(&mut byte_len),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if q2.is_err() {
            return None;
        }

        let u16s: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&v| v != 0)
            .collect();
        Some(String::from_utf16_lossy(&u16s))
    }

    fn has_user_choice_lock(ext: &str) -> Option<String> {
        let latest = format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoiceLatest\ProgId"
        );
        if let Some(p) = query_hkcu_sz(&latest, Some("ProgId")) {
            if !p.is_empty() {
                return Some(p);
            }
        }
        let legacy = format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice"
        );
        if let Some(p) = query_hkcu_sz(&legacy, Some("ProgId")) {
            if !p.is_empty() {
                return Some(p);
            }
        }
        None
    }

    fn assoc_query_string(ext: &str, kind: windows::Win32::UI::Shell::ASSOCSTR) -> Option<String> {
        let ext_w = to_wide_null(ext);
        let open_w = to_wide_null("open");
        let mut len = 0u32;
        unsafe {
            let _ = AssocQueryStringW(
                ASSOCF_NONE,
                kind,
                PCWSTR(ext_w.as_ptr()),
                PCWSTR(open_w.as_ptr()),
                PWSTR::null(),
                &mut len,
            );
            if len == 0 || len > 4096 {
                return None;
            }
            let mut buf = vec![0u16; len as usize];
            let hr = AssocQueryStringW(
                ASSOCF_NONE,
                kind,
                PCWSTR(ext_w.as_ptr()),
                PCWSTR(open_w.as_ptr()),
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            if hr.is_err() {
                return None;
            }
            let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..nul]))
        }
    }

    fn register_progid(
        prog_id: &str,
        friendly_type: &str,
        exe_path: &str,
    ) -> Result<(), String> {
        let base = format!(r"Software\Classes\{prog_id}");
        let icon = format!(r#""{exe_path}",0"#);
        let cmd = format!(r#""{exe_path}" "%1""#);

        set_hkcu_sz(&base, None, friendly_type)?;
        set_hkcu_sz(&base, Some("FriendlyTypeName"), friendly_type)?;
        set_hkcu_sz(&format!(r"{base}\DefaultIcon"), None, &icon)?;

        let app_key = format!(r"{base}\Application");
        set_hkcu_sz(&app_key, Some("ApplicationName"), APP_REG_NAME)?;
        set_hkcu_sz(&app_key, Some("ApplicationCompany"), "MinImage Studio")?;
        set_hkcu_sz(
            &app_key,
            Some("ApplicationDescription"),
            "Aero Prism Native DX12 Image Viewer (RAW, HEIC, AVIF, WebP, PSD)",
        )?;
        set_hkcu_sz(&app_key, Some("ApplicationIcon"), &icon)?;

        let shell_open = format!(r"{base}\shell\open");
        set_hkcu_sz(&format!(r"{base}\shell"), None, "open")?;
        set_hkcu_sz(&shell_open, None, "Open with MinImage")?;
        set_hkcu_sz(&shell_open, Some("FriendlyAppName"), APP_REG_NAME)?;
        set_hkcu_sz(&shell_open, Some("Icon"), &icon)?;
        set_hkcu_sz(&format!(r"{shell_open}\command"), None, &cmd)?;
        Ok(())
    }

    /// Fast 0.05 ms check: skips rewriting 180 Registry keys & SHChangeNotify if already registered
    /// for the exact current executable path (including RAW ProgID).
    pub fn ensure_registered_if_needed() -> Result<bool, String> {
        let (exe_path, _) = current_clean_exe()?;
        let expected_cmd = format!(r#""{exe_path}" "%1""#);
        let reg_ok = query_hkcu_sz(r"Software\RegisteredApplications", Some(APP_REG_NAME))
            .map(|v| v.eq_ignore_ascii_case(CAPABILITIES_SUBKEY))
            .unwrap_or(false);
        let raw_cmd_ok = query_hkcu_sz(&format!(r"Software\Classes\{PROGID_RAW}\shell\open\command"), None)
            .map(|v| v.eq_ignore_ascii_case(&expected_cmd))
            .unwrap_or(false);
        let raw_owp_ok = query_hkcu_sz(r"Software\Classes\.arw\OpenWithProgids", Some(PROGID_RAW)).is_some();

        if reg_ok && raw_cmd_ok && raw_owp_ok {
            return Ok(false);
        }
        let _ = register_minimage_associations()?;
        Ok(true)
    }

    /// Registers MinImage properly under Windows 11 `RegisteredApplications`, `Capabilities\FileAssociations`,
    /// canonical ProgIDs (`MinImage.Image`, `MinImage.PSD`, `MinImage.RAW`), per-extension `OpenWithProgids`,
    /// and `Applications\<exe>\SupportedTypes` for all 42 image + RAW formats, then broadcasts `SHChangeNotify`.
    pub fn register_minimage_associations() -> Result<FileAssociationReport, String> {
        let (exe_path, exe_name) = current_clean_exe()?;
        let icon = format!(r#""{exe_path}",0"#);
        let cmd = format!(r#""{exe_path}" "%1""#);

        // 1. Canonical ProgIDs (clean identifiers with no spaces + full Application metadata)
        register_progid(PROGID_IMAGE, "MinImage Image", &exe_path)?;
        register_progid(PROGID_PSD, "MinImage Photoshop Document", &exe_path)?;
        register_progid(PROGID_RAW, "MinImage Camera RAW", &exe_path)?;

        // 2. Applications\<exe>\SupportedTypes so Windows 11 Open With / Default Apps always lists MinImage for RAW!
        let app_cls = format!(r"Software\Classes\Applications\{exe_name}");
        set_hkcu_sz(&app_cls, Some("FriendlyAppName"), APP_REG_NAME)?;
        set_hkcu_sz(&format!(r"{app_cls}\DefaultIcon"), None, &icon)?;
        set_hkcu_sz(&format!(r"{app_cls}\shell\open"), None, "Open with MinImage")?;
        set_hkcu_sz(&format!(r"{app_cls}\shell\open"), Some("FriendlyAppName"), APP_REG_NAME)?;
        set_hkcu_sz(&format!(r"{app_cls}\shell\open"), Some("Icon"), &icon)?;
        set_hkcu_sz(&format!(r"{app_cls}\shell\open\command"), None, &cmd)?;

        let supported_types_key = format!(r"{app_cls}\SupportedTypes");

        // 3. Capabilities & FileAssociations (official Windows 11 Default Programs spec)
        set_hkcu_sz(CAPABILITIES_SUBKEY, Some("ApplicationName"), APP_REG_NAME)?;
        set_hkcu_sz(
            CAPABILITIES_SUBKEY,
            Some("ApplicationDescription"),
            "Ultra-fast GPU Image Viewer (RAW, HEIC, AVIF, WebP, PSD), Batch Compressor & Offline AI Studio",
        )?;
        set_hkcu_sz(CAPABILITIES_SUBKEY, Some("ApplicationIcon"), &icon)?;

        let caps_assoc_key = format!(r"{CAPABILITIES_SUBKEY}\FileAssociations");

        let mut auto_claimed_count = 0usize;

        for spec in ALL_EXT_SPECS {
            // Map inside Capabilities\FileAssociations
            set_hkcu_sz(&caps_assoc_key, Some(spec.ext), spec.prog_id)?;
            // Map inside Applications\<exe>\SupportedTypes
            set_hkcu_sz(&supported_types_key, Some(spec.ext), "")?;
            // Map inside HKCU\Software\Classes\.ext\OpenWithProgids
            let ext_key = format!(r"Software\Classes\{}", spec.ext);
            set_hkcu_sz(&ext_key, Some("PerceivedType"), "image")?;
            let owp_key = format!(r"{ext_key}\OpenWithProgids");
            set_hkcu_sz(&owp_key, Some(spec.prog_id), "")?;

            // If no Windows UserChoice lock currently owns this extension (common for PSD, JXL, many RAWs),
            // setting the HKCU default ProgID makes MinImage the default immediately!
            if has_user_choice_lock(spec.ext).is_none() {
                let _ = set_hkcu_sz(&ext_key, None, spec.prog_id);
                auto_claimed_count += 1;
            }
        }

        // 4. Register in HKCU\Software\RegisteredApplications (CRITICAL for Windows 11 Default Apps page!)
        set_hkcu_sz(
            r"Software\RegisteredApplications",
            Some(APP_REG_NAME),
            CAPABILITIES_SUBKEY,
        )?;

        // 5. Notify Windows Explorer & Settings immediately (no reboot/logout required!)
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }

        let mut report = inspect_file_association_status()?;
        report.auto_claimed_count = auto_claimed_count;
        Ok(report)
    }

    pub fn unregister_minimage_associations() -> Result<(), String> {
        let (_, exe_name) = current_clean_exe()?;
        unsafe {
            // Remove RegisteredApplications value
            let reg_apps_w = to_wide_null(r"Software\RegisteredApplications");
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(reg_apps_w.as_ptr()),
                0,
                KEY_WRITE,
                &mut hkey,
            )
            .is_ok()
            {
                let name_w = to_wide_null(APP_REG_NAME);
                let _ = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
                let _ = RegCloseKey(hkey);
            }

            // Delete Capabilities & canonical ProgIDs
            for sub in [
                r"Software\MinImage",
                &format!(r"Software\Classes\{PROGID_IMAGE}"),
                &format!(r"Software\Classes\{PROGID_PSD}"),
                &format!(r"Software\Classes\{PROGID_RAW}"),
                &format!(r"Software\Classes\Applications\{exe_name}"),
            ] {
                let w = to_wide_null(sub);
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(w.as_ptr()));
            }

            // Remove OpenWithProgids entries AND any HKCU .ext (Default) pointing to MinImage.*
            for spec in ALL_EXT_SPECS {
                let ext_key = format!(r"Software\Classes\{}", spec.ext);
                if query_hkcu_sz(&ext_key, None)
                    .is_some_and(|v| v.starts_with("MinImage."))
                {
                    let ext_w = to_wide_null(&ext_key);
                    let mut hk = HKEY::default();
                    if RegOpenKeyExW(
                        HKEY_CURRENT_USER,
                        PCWSTR(ext_w.as_ptr()),
                        0,
                        KEY_WRITE,
                        &mut hk,
                    )
                    .is_ok()
                    {
                        let _ = RegDeleteValueW(hk, PCWSTR::null());
                        let _ = RegCloseKey(hk);
                    }
                }

                let owp = format!(r"Software\Classes\{}\OpenWithProgids", spec.ext);
                let owp_w = to_wide_null(&owp);
                let mut hk = HKEY::default();
                if RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(owp_w.as_ptr()),
                    0,
                    KEY_WRITE,
                    &mut hk,
                )
                .is_ok()
                {
                    let pid_w = to_wide_null(spec.prog_id);
                    let _ = RegDeleteValueW(hk, PCWSTR(pid_w.as_ptr()));
                    let _ = RegCloseKey(hk);
                }
            }

            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        Ok(())
    }

    /// Queries live Windows 11 default ownership for every dashboard image & RAW format.
    pub fn inspect_file_association_status() -> Result<FileAssociationReport, String> {
        let (exe_path, _) = current_clean_exe()?;
        let registered = query_hkcu_sz(r"Software\RegisteredApplications", Some(APP_REG_NAME))
            .map(|v| v.eq_ignore_ascii_case(CAPABILITIES_SUBKEY))
            .unwrap_or(false);

        let mut items = Vec::new();
        let mut owned_count = 0usize;

        // Query ALL 42 extensions (marked with show_in_dashboard in ALL_EXT_SPECS)
        for spec in ALL_EXT_SPECS.iter() {
            let uc = has_user_choice_lock(spec.ext);
            let exec_str = assoc_query_string(spec.ext, ASSOCSTR_EXECUTABLE).unwrap_or_default();
            let friendly = assoc_query_string(spec.ext, ASSOCSTR_FRIENDLYAPPNAME).unwrap_or_default();

            let is_default = exec_str.to_ascii_lowercase().contains("minimage")
                || friendly.to_ascii_lowercase().contains("minimage")
                || uc.as_deref().is_some_and(|p| p.starts_with("MinImage."));

            if spec.show_in_dashboard && is_default {
                owned_count += 1;
            }

            let current_app = if is_default {
                "MinImage".to_string()
            } else if !friendly.is_empty() {
                friendly
            } else if let Some(ref p) = uc {
                if p.starts_with("AppX") {
                    "Windows Photos".to_string()
                } else {
                    p.clone()
                }
            } else {
                // Empty string so UI localizes cleanly ("Chưa đặt" / "Unset")
                String::new()
            };

            items.push(FormatAssocStatus {
                ext: spec.ext.to_string(),
                category: spec.category.to_string(),
                is_default,
                current_app,
                user_choice_locked: uc.is_some() && !is_default,
            });
        }

        let raw_supported = ALL_EXT_SPECS.iter().filter(|s| s.category == "raw").count();
        let dashboard_total = ALL_EXT_SPECS.iter().filter(|s| s.show_in_dashboard).count();

        Ok(FileAssociationReport {
            registered,
            exe_path,
            total_supported: ALL_EXT_SPECS.len(),
            raw_supported,
            auto_claimed_count: 0,
            dashboard_owned_count: owned_count,
            dashboard_total_count: dashboard_total,
            items,
        })
    }

    /// Registers all 42 formats (including all 21 RAW formats) and opens Windows 11 Settings
    /// DIRECTLY on MinImage's dedicated Default Apps page (`ms-settings:defaultapps?registeredAppUser=MinImage`).
    pub fn register_and_open_minimage_default_apps() -> Result<FileAssociationReport, String> {
        let report = register_minimage_associations()?;

        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let uri = format!("ms-settings:defaultapps?registeredAppUser={APP_REG_NAME}");
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &uri])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed opening Windows Default Apps for MinImage: {e}"))?;

        Ok(report)
    }

    /// Opens Windows 11's official native "Select a default app / Always" picker (`SHOpenWithDialog`)
    /// for a specific extension (e.g. `.arw`, `.cr3`, `.jpg`, `.heic`) with MinImage guaranteed listed.
    pub fn prompt_native_default_picker(ext: &str) -> Result<(), String> {
        let _ = register_minimage_associations()?;

        let clean_ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        if clean_ext.is_empty() || !clean_ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Invalid file extension".to_string());
        }

        let temp_dir = std::env::temp_dir().join("MinImage_DefaultAssoc");
        let _ = std::fs::create_dir_all(&temp_dir);
        let probe_file: PathBuf = temp_dir.join(format!("minimage_sample.{clean_ext}"));
        if !probe_file.exists() {
            let _ = std::fs::write(&probe_file, b"");
        }

        // Run SHOpenWithDialog on a dedicated STA thread with proper COM cleanup
        std::thread::spawn(move || {
            let file_w = to_wide_null(&probe_file.to_string_lossy());
            let info = OPENASINFO {
                pcszFile: PCWSTR(file_w.as_ptr()),
                pcszClass: PCWSTR::null(),
                oaifInFlags: OAIF_ALLOW_REGISTRATION
                    | OAIF_REGISTER_EXT
                    | OAIF_FORCE_REGISTRATION,
            };
            unsafe {
                let com_ok = windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
                )
                .is_ok();
                let _ = SHOpenWithDialog(None, &info);
                if com_ok {
                    windows::Win32::System::Com::CoUninitialize();
                }
            }
            drop(file_w);
            let _ = std::fs::remove_file(&probe_file);
        });

        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use win_impl::{
    ensure_registered_if_needed, inspect_file_association_status, prompt_native_default_picker,
    register_and_open_minimage_default_apps, register_minimage_associations,
    unregister_minimage_associations,
};

#[cfg(not(target_os = "windows"))]
pub fn ensure_registered_if_needed() -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(target_os = "windows"))]
pub fn register_minimage_associations() -> Result<FileAssociationReport, String> {
    Err("Windows file association registration is only supported on Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn unregister_minimage_associations() -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn inspect_file_association_status() -> Result<FileAssociationReport, String> {
    Err("Windows file association status is only supported on Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn register_and_open_minimage_default_apps() -> Result<FileAssociationReport, String> {
    Err("Windows Default Apps is only supported on Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn prompt_native_default_picker(_ext: &str) -> Result<(), String> {
    Err("Windows Open With picker is only supported on Windows".to_string())
}
