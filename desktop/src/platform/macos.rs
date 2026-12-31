use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use super::extract_plist_bundle_name;

const MAX_BUNDLE_CACHE_ENTRIES: usize = 512;

fn resolve_bundle_name_uncached(app_dir: &Path) -> Option<String> {
    let plist_path = app_dir.join("Contents").join("Info.plist");
    if let Ok(bytes) = std::fs::read(&plist_path) {
        let xml = if bytes.starts_with(b"bplist00") {
            Command::new("/usr/bin/plutil")
                .args(["-convert", "xml1", "-o", "-"])
                .arg(&plist_path)
                .output()
                .ok()
                .filter(|out| out.status.success())
                .and_then(|out| String::from_utf8(out.stdout).ok())
        } else {
            String::from_utf8(bytes).ok()
        };
        if let Some(content) = xml
            && let Some(name) = extract_plist_bundle_name(&content)
        {
            return Some(name);
        }
    }
    app_dir
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_bundle_display_name(exe_path: &str) -> Option<String> {
    if exe_path.is_empty() {
        return None;
    }
    let mut app_bundle: Option<&Path> = None;
    for anc in Path::new(exe_path).ancestors() {
        if anc
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            app_bundle = Some(anc);
        }
    }
    let app_dir = app_bundle?;

    static BUNDLE_CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<String>>>> = OnceLock::new();
    let cache = BUNDLE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(app_dir)
    {
        return cached.clone();
    }

    let resolved = resolve_bundle_name_uncached(app_dir);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_BUNDLE_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(app_dir.to_path_buf(), resolved.clone());
    }
    resolved
}
