use std::env;
#[cfg(any(test, unix))]
use std::path::Path;
use std::path::PathBuf;

#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod linux;

#[cfg(any(test, target_os = "macos"))]
pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(any(test, target_os = "macos"))]
pub fn xml_unescape(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

pub fn default_installed_data_base_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            })
    }
}

#[cfg(any(test, target_os = "macos"))]
pub fn resolve_macos_bundle_parent(exe_path: &Path) -> Option<PathBuf> {
    let macos_dir = exe_path.parent()?;
    if macos_dir.file_name()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()? != "Contents" {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    let ext = app_dir.extension()?.to_str()?;
    if !ext.eq_ignore_ascii_case("app") {
        return None;
    }
    app_dir.parent().map(Path::to_path_buf)
}

pub fn portable_anchor_dir() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(appimage) = env::var_os("APPIMAGE").filter(|v| !v.is_empty())
        && let Some(parent) = Path::new(&appimage).parent()
        && !parent.as_os_str().is_empty()
    {
        return parent.to_path_buf();
    }

    if let Ok(exe_path) = env::current_exe() {
        #[cfg(target_os = "macos")]
        if let Some(bundle_parent) = resolve_macos_bundle_parent(&exe_path) {
            return bundle_parent;
        }
        if let Some(parent) = exe_path.parent() {
            return parent.to_path_buf();
        }
    }

    PathBuf::from(".")
}

pub fn clash_verge_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        if let Some(appdata) = env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            dirs.push(PathBuf::from(appdata).join("io.github.clash-verge-rev.clash-verge-rev"));
        }
        if let Some(home) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            let h = PathBuf::from(home);
            dirs.push(h.join(".config").join("clash-verge-rev"));
            dirs.push(h.join(".config").join("clash-verge"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
            let h = PathBuf::from(home);
            let app_support = h.join("Library").join("Application Support");
            dirs.push(app_support.join("io.github.clash-verge-rev.clash-verge-rev"));
            dirs.push(h.join(".config").join("io.github.clash-verge-rev.clash-verge-rev"));
            dirs.push(h.join(".config").join("clash-verge-rev"));
            dirs.push(h.join(".config").join("clash-verge"));
            dirs.push(app_support.join("clash-verge"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let data_home = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            });
        let config_home = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            });
        if let Some(dh) = data_home {
            dirs.push(dh.join("io.github.clash-verge-rev.clash-verge-rev"));
        }
        if let Some(ch) = config_home {
            dirs.push(ch.join("io.github.clash-verge-rev.clash-verge-rev"));
            dirs.push(ch.join("clash-verge-rev"));
            dirs.push(ch.join("clash-verge"));
        }
    }
    dirs
}

pub fn ui_font_family() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Microsoft YaHei"
    }
    #[cfg(target_os = "macos")]
    {
        ".AppleSystemUIFont"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "Noto Sans CJK SC"
    }
}

#[cfg(any(test, target_os = "macos"))]
pub fn extract_plist_bundle_name(plist_xml: &str) -> Option<String> {
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        let marker = format!("<key>{key}</key>");
        let Some(idx) = plist_xml.find(&marker) else {
            continue;
        };
        let after = plist_xml[idx + marker.len()..].trim_start();
        let Some(rest) = after.strip_prefix("<string>") else {
            continue;
        };
        let Some(end) = rest.find("</string>") else {
            continue;
        };
        let val = xml_unescape(rest[..end].trim());
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.chars().take(80).collect());
        }
    }
    None
}

#[cfg(any(test, target_os = "linux"))]
fn tokenize_desktop_exec(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quote: Option<char> = None;
    let mut escaped = false;

    for ch in raw.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = in_quote {
            if ch == q {
                in_quote = None;
            } else {
                cur.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
            continue;
        }
        if ch.is_whitespace() {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

#[cfg(any(test, target_os = "linux"))]
fn resolve_exec_binary(exec_val: &str) -> Option<String> {
    let tokens = tokenize_desktop_exec(exec_val);
    let mut i = 0usize;
    while let Some(tok) = tokens.get(i) {
        let base = tok.rsplit('/').next().unwrap_or(tok.as_str()).to_ascii_lowercase();
        if base == "env" {
            i += 1;
            // Skip `env` flags like `-i`, `-S`, `-u VAR`
            while let Some(opt) = tokens.get(i) {
                if opt == "-u" || opt == "--unset" || opt == "-C" {
                    i += 2;
                } else if opt == "--" {
                    i += 1;
                    break;
                } else if opt.starts_with('-') || (opt.contains('=') && !opt.starts_with('/')) {
                    i += 1;
                } else {
                    break;
                }
            }
            continue;
        }
        if tok.contains('=') && !tok.starts_with('/') {
            i += 1;
            continue;
        }
        if matches!(
            base.as_str(),
            "sh" | "bash"
                | "dash"
                | "zsh"
                | "fish"
                | "flatpak"
                | "snap"
                | "xdg-open"
                | "python"
                | "python3"
                | "node"
                | "java"
                | "wine"
                | "wine64"
        ) {
            return None;
        }
        return (!base.is_empty()).then_some(base);
    }
    None
}

#[cfg(any(test, target_os = "linux"))]
pub fn extract_desktop_entry_name(desktop_ini: &str) -> Option<(String, String)> {
    let mut in_main = false;
    let mut exec_bin: Option<String> = None;
    let mut name_default: Option<String> = None;
    let mut name_zh_fallback: Option<String> = None;

    for raw in desktop_ini.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if in_main {
                break;
            }
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        if val.is_empty() {
            continue;
        }
        match key {
            "Exec" => exec_bin = resolve_exec_binary(val),
            "Name" => name_default = Some(val.chars().take(80).collect()),
            "Name[zh_CN]" | "Name[zh]" if name_zh_fallback.is_none() => {
                name_zh_fallback = Some(val.chars().take(80).collect());
            }
            _ => {}
        }
    }

    let bin = exec_bin?;
    let name = name_default.or(name_zh_fallback)?;
    Some((bin, name))
}

pub fn read_app_display_name(exe_path: &str) -> Option<String> {
    #[cfg(windows)]
    {
        windows::read_pe_description(exe_path)
    }
    #[cfg(target_os = "macos")]
    {
        macos::read_bundle_display_name(exe_path)
    }
    #[cfg(target_os = "linux")]
    {
        linux::read_desktop_display_name(exe_path)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = exe_path;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_for_missing_binary() {
        assert_eq!(read_app_display_name("Z:\\definitely\\missing\\nope.exe"), None);
        assert_eq!(read_app_display_name(""), None);
    }

    #[test]
    fn macos_plist_unescapes_xml_entities() {
        let plist = r#"<dict><key>CFBundleName</key><string>ShortApp</string><key>CFBundleDisplayName</key><string>Tools &amp; Utilities</string></dict>"#;
        assert_eq!(
            extract_plist_bundle_name(plist),
            Some("Tools & Utilities".to_string())
        );

        let fallback = r#"<dict><key>CFBundleName</key><string>My&apos;s App</string></dict>"#;
        assert_eq!(
            extract_plist_bundle_name(fallback),
            Some("My's App".to_string())
        );
    }

    #[test]
    fn linux_desktop_entry_skips_env_and_rejects_generic_wrappers() {
        let simple = "[Desktop Entry]\nName=Demo App\nName[zh_CN]=示例应用\nExec=/usr/bin/demo-app %U\n[Desktop Action New]\nName=New Window\n";
        assert_eq!(
            extract_desktop_entry_name(simple),
            Some(("demo-app".to_string(), "Demo App".to_string()))
        );

        let with_env = "[Desktop Entry]\nName=Custom App\nExec=env FOO=1 BAR=baz /opt/custom/my-app %F\n";
        assert_eq!(
            extract_desktop_entry_name(with_env),
            Some(("my-app".to_string(), "Custom App".to_string()))
        );

        let quoted = "[Desktop Entry]\nName=Space App\nExec=\"/opt/My Apps/space-app\" --flag\n";
        assert_eq!(
            extract_desktop_entry_name(quoted),
            Some(("space-app".to_string(), "Space App".to_string()))
        );

        let zh_only = "[Desktop Entry]\nName[zh_CN]=仅中文应用\nExec=/usr/bin/zh-only\n";
        assert_eq!(
            extract_desktop_entry_name(zh_only),
            Some(("zh-only".to_string(), "仅中文应用".to_string()))
        );

        for wrapped in [
            "[Desktop Entry]\nName=Flatpak App\nExec=/usr/bin/flatpak run org.example.App\n",
            "[Desktop Entry]\nName=Shell Script\nExec=sh -c '/opt/app/run'\n",
            "[Desktop Entry]\nName=Python Tool\nExec=python3 /opt/tool.py\n",
        ] {
            assert_eq!(
                extract_desktop_entry_name(wrapped),
                None,
                "expected wrapper entry to be rejected: {wrapped}"
            );
        }
    }

    #[test]
    fn resolves_macos_bundle_parent_correctly() {
        let bundle_exe = Path::new("/Applications/Clash Traffic Stats.app/Contents/MacOS/clash-traffic-stats-desktop");
        assert_eq!(
            resolve_macos_bundle_parent(bundle_exe),
            Some(PathBuf::from("/Applications"))
        );
        assert_eq!(
            resolve_macos_bundle_parent(Path::new("/usr/bin/clash-traffic-stats")),
            None
        );
    }
}
