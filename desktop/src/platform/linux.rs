use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::extract_desktop_entry_name;

pub fn read_desktop_display_name(exe_path: &str) -> Option<String> {
    static DESKTOP_INDEX: OnceLock<HashMap<String, String>> = OnceLock::new();
    let index = DESKTOP_INDEX.get_or_init(|| {
        let mut map = HashMap::new();
        let mut dirs = vec![PathBuf::from("/usr/share/applications")];
        if let Some(xdg_data) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            dirs.push(PathBuf::from(xdg_data).join("applications"));
        } else if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            dirs.push(
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("applications"),
            );
        }
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&p) else {
                    continue;
                };
                if let Some((bin, name)) = extract_desktop_entry_name(&raw) {
                    map.entry(bin).or_insert(name);
                }
            }
        }
        map
    });

    let base = Path::new(exe_path)
        .file_name()
        .and_then(|n| n.to_str())?
        .to_ascii_lowercase();
    index.get(&base).cloned()
}
