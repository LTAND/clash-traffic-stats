use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::db::TimeRange;
use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePref {
    pub fn code(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "system" => Some(ThemePref::System),
            "light" => Some(ThemePref::Light),
            "dark" => Some(ThemePref::Dark),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    #[serde(default = "default_lang_code")]
    pub lang: String,
    #[serde(default = "default_theme_code")]
    pub theme: String,
    #[serde(default = "default_range_code")]
    pub range: String,
    #[serde(default)]
    pub chart_collapsed: bool,
}

fn default_lang_code() -> String {
    Lang::Zh.code().to_string()
}

fn default_theme_code() -> String {
    ThemePref::System.code().to_string()
}

fn default_range_code() -> String {
    TimeRange::Today.as_code().to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lang: default_lang_code(),
            theme: default_theme_code(),
            range: default_range_code(),
            chart_collapsed: false,
        }
    }
}

impl AppSettings {
    pub fn parsed_lang(&self) -> Lang {
        Lang::from_code(&self.lang).unwrap_or(Lang::Zh)
    }

    pub fn parsed_theme(&self) -> ThemePref {
        ThemePref::from_code(&self.theme).unwrap_or(ThemePref::System)
    }

    pub fn parsed_range(&self) -> TimeRange {
        TimeRange::from_code(&self.range).unwrap_or(TimeRange::Today)
    }
}

pub fn settings_path_for_db(db_path: &Path) -> PathBuf {
    match db_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("settings.json"),
        _ => PathBuf::from("settings.json"),
    }
}

pub fn load_settings(db_path: &Path) -> AppSettings {
    let path = settings_path_for_db(db_path);
    if !path.exists() {
        return AppSettings::default();
    }
    match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<AppSettings>(&raw) {
            Ok(parsed) => parsed,
            Err(e) => {
                eprintln!(
                    "settings: failed to parse {} ({e}); using defaults",
                    path.display()
                );
                AppSettings::default()
            }
        },
        Err(e) => {
            eprintln!(
                "settings: failed to read {} ({e}); using defaults",
                path.display()
            );
            AppSettings::default()
        }
    }
}

pub fn save_settings(db_path: &Path, settings: &AppSettings) -> Result<(), String> {
    let path = settings_path_for_db(db_path);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create settings dir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("failed to serialize settings: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(tag: &str) -> (PathBuf, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "clash-stats-settings-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let db = dir.join("traffic.db");
        (dir, db)
    }

    #[test]
    fn settings_roundtrip_and_missing_default() {
        let (dir, db) = temp_db_path("roundtrip");
        let missing = load_settings(&db);
        assert_eq!(missing.parsed_lang(), Lang::Zh);
        assert_eq!(missing.parsed_theme(), ThemePref::System);
        assert_eq!(missing.parsed_range(), TimeRange::Today);
        assert!(!missing.chart_collapsed);

        let custom = AppSettings {
            lang: Lang::En.code().to_string(),
            theme: ThemePref::Dark.code().to_string(),
            range: TimeRange::Last7Days.as_code().to_string(),
            chart_collapsed: true,
        };
        save_settings(&db, &custom).unwrap();
        let loaded = load_settings(&db);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(loaded, custom);
        assert_eq!(loaded.parsed_lang(), Lang::En);
        assert_eq!(loaded.parsed_theme(), ThemePref::Dark);
        assert_eq!(loaded.parsed_range(), TimeRange::Last7Days);
        assert!(loaded.chart_collapsed);
    }

    #[test]
    fn legacy_json_corrupt_json_and_unknown_values_fallback_safely() {
        let (dir, db) = temp_db_path("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let cfg = settings_path_for_db(&db);

        // Legacy v0.6.0 file with only `lang`
        fs::write(&cfg, r#"{"lang":"en"}"#).unwrap();
        let legacy = load_settings(&db);
        assert_eq!(legacy.parsed_lang(), Lang::En);
        assert_eq!(legacy.parsed_theme(), ThemePref::System);
        assert_eq!(legacy.parsed_range(), TimeRange::Today);
        assert!(!legacy.chart_collapsed);

        fs::write(&cfg, "{invalid-json").unwrap();
        assert_eq!(load_settings(&db).parsed_lang(), Lang::Zh);

        fs::write(
            &cfg,
            r#"{"lang":"xx-invalid","theme":"sepia","range":"century","chart_collapsed":true}"#,
        )
        .unwrap();
        let partial = load_settings(&db);
        assert_eq!(partial.parsed_lang(), Lang::Zh);
        assert_eq!(partial.parsed_theme(), ThemePref::System);
        assert_eq!(partial.parsed_range(), TimeRange::Today);
        assert!(partial.chart_collapsed);
        let _ = fs::remove_dir_all(&dir);
    }
}
