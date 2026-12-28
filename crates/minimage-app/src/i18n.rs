use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Vi,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::Vi => Self::En,
            Self::En => Self::Vi,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "VI",
            Self::En => "EN",
        }
    }

    /// Compact bilingual picker so Vietnamese & English stay 100% consistent everywhere.
    pub fn t<'a>(self, vi: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Vi => vi,
            Self::En => en,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Optically neutral Photographic Darkroom (default for accurate photo grading)
    #[default]
    Dark,
    /// Warm Gallery Porcelain Light
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPrefs {
    pub lang: Lang,
    pub theme_mode: ThemeMode,
    pub cache_budget_mb: usize,
    pub keep_in_tray: bool,
    pub full_bleed_cover: bool,
    pub recent_files: Vec<String>,
    // Auto-Update preferences
    pub auto_check_updates: bool,
    pub last_update_check_unix: i64,
    pub skipped_update_version: Option<String>,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            lang: Lang::Vi,
            theme_mode: ThemeMode::Dark,
            cache_budget_mb: 768,
            keep_in_tray: true,
            full_bleed_cover: false,
            recent_files: Vec::new(),
            auto_check_updates: true,
            last_update_check_unix: 0,
            skipped_update_version: None,
        }
    }
}

impl AppPrefs {
    fn prefs_path() -> PathBuf {
        minimage_core::app_data_dir().join("prefs_v2.json")
    }

    pub fn load() -> Self {
        let path = Self::prefs_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if cfg!(test) {
            return;
        }
        let path = Self::prefs_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn record_recent(&mut self, path_str: &str) {
        self.recent_files
            .retain(|p| !p.eq_ignore_ascii_case(path_str));
        self.recent_files.insert(0, path_str.to_string());
        self.recent_files.truncate(8);
        self.save();
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
