use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    #[serde(default = "default_lang_code")]
    pub lang: String,
}

fn default_lang_code() -> String {
    Lang::Zh.code().to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lang: default_lang_code(),
        }
    }
}

impl AppSettings {
    pub fn parsed_lang(&self) -> Lang {
        Lang::from_code(&self.lang).unwrap_or(Lang::Zh)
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
        assert_eq!(load_settings(&db).parsed_lang(), Lang::Zh);

        let en = AppSettings {
            lang: Lang::En.code().to_string(),
        };
        save_settings(&db, &en).unwrap();
        let loaded = load_settings(&db);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(loaded, en);
        assert_eq!(loaded.parsed_lang(), Lang::En);
    }

    #[test]
    fn corrupt_json_and_unknown_lang_fallback_safely() {
        let (dir, db) = temp_db_path("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let cfg = settings_path_for_db(&db);
        fs::write(&cfg, "{invalid-json").unwrap();
        assert_eq!(load_settings(&db).parsed_lang(), Lang::Zh);

        fs::write(&cfg, r#"{"lang":"xx-invalid"}"#).unwrap();
        assert_eq!(load_settings(&db).parsed_lang(), Lang::Zh);
        let _ = fs::remove_dir_all(&dir);
    }
}
