use std::path::Path;
use std::process::Command;

use super::extract_plist_bundle_name;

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
