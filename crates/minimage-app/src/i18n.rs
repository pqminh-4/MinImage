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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPrefs {
    pub lang: Lang,
    pub cache_budget_mb: usize,
    pub keep_in_tray: bool,
    pub full_bleed_cover: bool,
    pub recent_files: Vec<String>,
    // Auto-Update preferences
    pub auto_check_updates: bool,
    pub last_update_check_unix: i64,
    pub skipped_update_version: Option<String>,
    // MinDesign v3.1 VisionOS Theme & Glass Settings
    pub theme_mode: String,
    pub backdrop_frost: f32,
    pub menu_frost: f32,
    pub clear_glass: bool,
}

impl Default for AppPrefs {
    fn default() -> Self {
        let glass = minstudio_ui::GlassSettings::balanced();
        Self {
            lang: Lang::Vi,
            cache_budget_mb: 768,
            keep_in_tray: true,
            full_bleed_cover: false,
            recent_files: Vec::new(),
            auto_check_updates: true,
            last_update_check_unix: 0,
            skipped_update_version: None,
            theme_mode: "vision_glass".to_string(),
            backdrop_frost: glass.backdrop_frost,
            menu_frost: glass.menu_expanded_frost,
            clear_glass: matches!(glass.blur_mode, minstudio_ui::BackdropBlurMode::ClearGlass),
        }
    }
}

impl AppPrefs {
    pub fn parsed_theme_mode(&self) -> minstudio_ui::ThemeMode {
        match self.theme_mode.as_str() {
            "vision_glass_light" => minstudio_ui::ThemeMode::VisionGlassLight,
            "obsidian_aurora" => minstudio_ui::ThemeMode::ObsidianAurora,
            "luminous_pearl" => minstudio_ui::ThemeMode::LuminousPearl,
            "optical_lite" => minstudio_ui::ThemeMode::OpticalLite,
            _ => minstudio_ui::ThemeMode::VisionGlass,
        }
    }

    pub fn set_theme_mode(&mut self, mode: minstudio_ui::ThemeMode) {
        self.theme_mode = match mode {
            minstudio_ui::ThemeMode::VisionGlass => "vision_glass",
            minstudio_ui::ThemeMode::VisionGlassLight => "vision_glass_light",
            minstudio_ui::ThemeMode::ObsidianAurora => "obsidian_aurora",
            minstudio_ui::ThemeMode::LuminousPearl => "luminous_pearl",
            minstudio_ui::ThemeMode::OpticalLite => "optical_lite",
        }
        .to_string();
    }

    pub fn glass_settings(&self) -> minstudio_ui::GlassSettings {
        minstudio_ui::GlassSettings {
            backdrop_frost: self.backdrop_frost.clamp(0.0, 1.0),
            menu_expanded_frost: self.menu_frost.clamp(0.65, 0.98),
            blur_mode: if self.clear_glass {
                minstudio_ui::BackdropBlurMode::ClearGlass
            } else {
                minstudio_ui::BackdropBlurMode::Win11Acrylic
            },
        }
    }

    pub fn set_glass_settings(&mut self, g: minstudio_ui::GlassSettings) {
        self.backdrop_frost = g.backdrop_frost.clamp(0.0, 1.0);
        self.menu_frost = g.menu_expanded_frost.clamp(0.65, 0.98);
        self.clear_glass = matches!(g.blur_mode, minstudio_ui::BackdropBlurMode::ClearGlass);
    }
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
