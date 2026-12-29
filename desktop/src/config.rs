use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_CONTROLLER_HOST: &str = "127.0.0.1";
pub const DEFAULT_CONTROLLER_PORT: u16 = 9097;
pub const DEFAULT_CONTROLLER: &str = "127.0.0.1:9097";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClashApiConfig {
    pub host: String,
    pub port: u16,
    pub secret: String,
    pub allowed_loopback: bool,
    pub raw_controller: String,
    pub unix_socket: Option<PathBuf>,
}

impl ClashApiConfig {
    pub fn display_addr(&self) -> String {
        if let Some(sock) = &self.unix_socket {
            return format!("unix:{}", sock.display());
        }
        if !self.allowed_loopback && !self.raw_controller.is_empty() {
            return self.raw_controller.clone();
        }
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn host_header(&self) -> String {
        if self.unix_socket.is_some() {
            return "localhost".to_string();
        }
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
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

#[allow(dead_code)]
fn resolve_macos_bundle_parent(exe_path: &Path) -> Option<PathBuf> {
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

fn portable_anchor_dir() -> PathBuf {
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

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub db_path: PathBuf,
    pub is_portable: bool,
    pub minimized: bool,
    pub self_test: bool,
    pub quit: bool,
}

impl LaunchOptions {
    pub fn from_env() -> Self {
        let args: Vec<String> = env::args().collect();
        let env_db = env::var("CLASH_STATS_DB").ok();
        let data_base_dir = default_installed_data_base_dir();
        let exe_dir = portable_anchor_dir();
        Self::parse(&args, env_db.as_deref(), &exe_dir, data_base_dir.as_deref())
    }

    pub fn parse(
        args: &[String],
        env_db: Option<&str>,
        exe_dir: &Path,
        local_app_data: Option<&Path>,
    ) -> Self {
        let mut db_override: Option<PathBuf> = None;
        let mut minimized = false;
        let mut self_test = false;
        let mut quit = false;

        let mut i = 1usize;
        while i < args.len() {
            match args[i].as_str() {
                "--db" => {
                    if let Some(next) = args.get(i + 1) {
                        if !next.trim().is_empty() {
                            db_override = Some(PathBuf::from(next));
                        }
                        i += 1;
                    }
                }
                val if val.starts_with("--db=") => {
                    let path = val.trim_start_matches("--db=").trim();
                    if !path.is_empty() {
                        db_override = Some(PathBuf::from(path));
                    }
                }
                "--minimized" => minimized = true,
                "--self-test" => self_test = true,
                "--quit" => quit = true,
                _ => {}
            }
            i += 1;
        }

        let has_portable_marker = exe_dir.join(".portable").exists();
        let has_local_db = exe_dir.join("traffic.db").exists();

        let (db_path, is_portable) = if let Some(explicit) = db_override.or_else(|| {
            env_db
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        }) {
            let inside_exe_dir = explicit.parent().map(|p| p == exe_dir).unwrap_or(false);
            (explicit, has_portable_marker || inside_exe_dir)
        } else if has_portable_marker || has_local_db {
            (exe_dir.join("traffic.db"), true)
        } else if let Some(lad) = local_app_data.filter(|p| !p.as_os_str().is_empty()) {
            (lad.join("ClashTrafficStats").join("traffic.db"), false)
        } else {
            (exe_dir.join("traffic.db"), true)
        };

        Self {
            db_path,
            is_portable,
            minimized,
            self_test,
            quit,
        }
    }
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

pub fn default_clash_verge_dir() -> PathBuf {
    if let Some(explicit) = env::var_os("CLASH_VERGE_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(explicit);
    }
    let candidates = clash_verge_candidate_dirs();
    for dir in &candidates {
        if dir.join("clash-verge.yaml").exists() || dir.join("config.yaml").exists() {
            return dir.clone();
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("."))
}

fn parse_yaml_scalar(raw: &str) -> String {
    let val = raw.trim();
    if val.is_empty() {
        return String::new();
    }
    let bytes = val.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            || (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"'))
    {
        return val[1..val.len() - 1].trim().to_string();
    }
    // Strip inline YAML comments preceded by whitespace
    let mut prev_ws = false;
    for (idx, ch) in val.char_indices() {
        if ch == '#' && prev_ws {
            return val[..idx].trim().to_string();
        }
        prev_ws = ch.is_whitespace();
    }
    val.to_string()
}

fn extract_top_level_fields(yaml_path: &Path) -> (String, String, String) {
    let mut controller = String::new();
    let mut controller_unix = String::new();
    let mut secret = String::new();
    let Ok(content) = fs::read_to_string(yaml_path) else {
        return (controller, controller_unix, secret);
    };

    for line in content.lines() {
        // Ignore indented lines; we only want top-level keys
        if line.starts_with(' ') || line.starts_with('\t') || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "external-controller" => controller = parse_yaml_scalar(rest),
            "external-controller-unix" => controller_unix = parse_yaml_scalar(rest),
            "secret" => secret = parse_yaml_scalar(rest),
            _ => {}
        }
    }
    (controller, controller_unix, secret)
}

#[allow(dead_code)]
fn is_safe_unix_socket_path(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s == "/" || !s.starts_with('/') || s.contains('\0') {
        return false;
    }
    !s.split('/').any(|seg| seg == "..")
}

fn split_host_port(controller: &str) -> Option<(String, u16)> {
    let s = controller.trim();
    if s.is_empty() {
        return None;
    }

    let (host, port_str) = if let Some(after_bracket) = s.strip_prefix('[') {
        let (h, rest) = after_bracket.split_once(']')?;
        let p = rest.strip_prefix(':')?;
        (h.trim().to_string(), p.trim())
    } else if let Some(p) = s.strip_prefix(':') {
        (DEFAULT_CONTROLLER_HOST.to_string(), p.trim())
    } else {
        let (h, p) = s.rsplit_once(':')?;
        (h.trim().to_string(), p.trim())
    };

    if host.is_empty() || port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let port: u16 = port_str.parse().ok()?;
    if port == 0 {
        return None;
    }
    Some((host, port))
}

fn is_loopback_host(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    )
}

pub fn read_clash_api_config(verge_dir: &Path) -> ClashApiConfig {
    let (ctrl_v, unix_v, sec_v) = extract_top_level_fields(&verge_dir.join("clash-verge.yaml"));
    let (ctrl_c, unix_c, sec_c) = extract_top_level_fields(&verge_dir.join("config.yaml"));

    let (raw_controller, secret) = if !ctrl_v.is_empty() {
        (ctrl_v, sec_v)
    } else if !ctrl_c.is_empty() {
        let s = if !sec_c.is_empty() { sec_c } else { sec_v };
        (ctrl_c, s)
    } else {
        let s = if !sec_v.is_empty() { sec_v } else { sec_c };
        #[cfg(unix)]
        {
            let raw_unix = if !unix_v.is_empty() { unix_v } else { unix_c };
            if !raw_unix.is_empty() {
                let allowed_loopback = is_safe_unix_socket_path(&raw_unix);
                let raw_display = format!("unix:{raw_unix}");
                return ClashApiConfig {
                    host: "localhost".to_string(),
                    port: 0,
                    secret: s,
                    allowed_loopback,
                    raw_controller: raw_display,
                    unix_socket: allowed_loopback.then(|| PathBuf::from(&raw_unix)),
                };
            }
        }
        #[cfg(not(unix))]
        let _ = (unix_v, unix_c);
        return ClashApiConfig {
            host: DEFAULT_CONTROLLER_HOST.to_string(),
            port: DEFAULT_CONTROLLER_PORT,
            secret: s,
            allowed_loopback: true,
            raw_controller: DEFAULT_CONTROLLER.to_string(),
            unix_socket: None,
        };
    };

    match split_host_port(&raw_controller) {
        Some((host, port)) => {
            let allowed_loopback = is_loopback_host(&host);
            ClashApiConfig {
                host,
                port,
                secret,
                allowed_loopback,
                raw_controller,
                unix_socket: None,
            }
        }
        None => ClashApiConfig {
            host: String::new(),
            port: 0,
            secret,
            allowed_loopback: false,
            raw_controller,
            unix_socket: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "clash-stats-cfg-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_valid_clash_verge_yaml_with_comments() {
        let dir = make_temp_dir("valid");
        fs::write(
            dir.join("clash-verge.yaml"),
            "external-controller: 127.0.0.1:9123 # local api\nsecret: 'my-secret'\n  nested:\n    external-controller: 0.0.0.0:9999\n",
        )
        .unwrap();

        let cfg = read_clash_api_config(&dir);
        let _ = fs::remove_dir_all(&dir);

        assert!(cfg.allowed_loopback);
        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 9123);
        assert_eq!(cfg.secret, "my-secret");
    }

    #[test]
    fn falls_back_to_config_yaml_and_parses_ipv6_and_short_port() {
        let dir = make_temp_dir("fallback");
        fs::write(
            dir.join("clash-verge.yaml"),
            "external-controller: ''\nsecret: 'ignored'\n",
        )
        .unwrap();
        fs::write(
            dir.join("config.yaml"),
            "external-controller: \"[::1]:9098\"\nsecret: \"abc\"\n",
        )
        .unwrap();

        let cfg = read_clash_api_config(&dir);
        assert!(cfg.allowed_loopback);
        assert_eq!(cfg.host, "::1");
        assert_eq!(cfg.port, 9098);
        assert_eq!(cfg.secret, "abc");

        fs::write(dir.join("config.yaml"), "external-controller: ':9099'\n").unwrap();
        let cfg2 = read_clash_api_config(&dir);
        let _ = fs::remove_dir_all(&dir);

        assert!(cfg2.allowed_loopback);
        assert_eq!(cfg2.host, "127.0.0.1");
        assert_eq!(cfg2.port, 9099);
    }

    #[test]
    fn defaults_when_no_yaml_controller_present() {
        let dir = make_temp_dir("empty");
        let cfg = read_clash_api_config(&dir);
        let _ = fs::remove_dir_all(&dir);

        assert!(cfg.allowed_loopback);
        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 9097);
    }

    #[test]
    fn rejects_non_loopback_and_malformed_controllers() {
        let dir = make_temp_dir("reject");
        for bad in [
            "0.0.0.0:9097",
            "192.168.1.10:9097",
            "example.com:9097",
            "127.0.0.1:99999",
            "127.0.0.1:0",
            "not-a-host-port",
        ] {
            fs::write(
                dir.join("clash-verge.yaml"),
                format!("external-controller: '{bad}'\nsecret: 's'\n"),
            )
            .unwrap();
            let cfg = read_clash_api_config(&dir);
            assert!(
                !cfg.allowed_loopback,
                "expected controller {bad:?} to be rejected"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_launch_options_priority() {
        let exe_dir = make_temp_dir("exe_opt");
        let lad = make_temp_dir("lad_opt");
        let args = vec!["app.exe".into(), "--minimized".into()];
        let opt = LaunchOptions::parse(&args, Some("env.db"), &exe_dir, Some(&lad));
        assert_eq!(opt.db_path, PathBuf::from("env.db"));
        assert!(opt.minimized);
        assert!(!opt.self_test);
        assert!(!opt.quit);

        let args2 = vec![
            "app.exe".into(),
            "--db".into(),
            "cli.db".into(),
            "--self-test".into(),
            "--quit".into(),
        ];
        let opt2 = LaunchOptions::parse(&args2, Some("env.db"), &exe_dir, Some(&lad));
        assert_eq!(opt2.db_path, PathBuf::from("cli.db"));
        assert!(opt2.self_test);
        assert!(opt2.quit);

        // Installed mode default (no .portable, no local traffic.db)
        let installed = LaunchOptions::parse(&["app.exe".into()], None, &exe_dir, Some(&lad));
        assert!(!installed.is_portable);
        assert_eq!(
            installed.db_path,
            lad.join("ClashTrafficStats").join("traffic.db")
        );

        // Portable mode via .portable marker
        fs::write(exe_dir.join(".portable"), "").unwrap();
        let portable = LaunchOptions::parse(&["app.exe".into()], None, &exe_dir, Some(&lad));
        assert!(portable.is_portable);
        assert_eq!(portable.db_path, exe_dir.join("traffic.db"));
        let _ = fs::remove_file(exe_dir.join(".portable"));

        // Existing local traffic.db keeps portable behavior for backwards compatibility
        fs::write(exe_dir.join("traffic.db"), "").unwrap();
        let legacy = LaunchOptions::parse(&["app.exe".into()], None, &exe_dir, Some(&lad));
        assert!(legacy.is_portable);
        assert_eq!(legacy.db_path, exe_dir.join("traffic.db"));

        // No LOCALAPPDATA fallback -> exe_dir
        let no_lad = LaunchOptions::parse(&["app.exe".into()], None, &exe_dir, None);
        assert!(no_lad.is_portable);
        assert_eq!(no_lad.db_path, exe_dir.join("traffic.db"));

        let _ = fs::remove_dir_all(&exe_dir);
        let _ = fs::remove_dir_all(&lad);
    }

    #[test]
    fn validates_unix_socket_paths_and_macos_bundle_parent() {
        assert!(is_safe_unix_socket_path("/tmp/verge-mihomo.sock"));
        assert!(is_safe_unix_socket_path("/var/run/clash/mihomo.sock"));
        assert!(!is_safe_unix_socket_path(""));
        assert!(!is_safe_unix_socket_path("/"));
        assert!(!is_safe_unix_socket_path("relative/mihomo.sock"));
        assert!(!is_safe_unix_socket_path("/tmp/../etc/passwd"));
        assert!(!is_safe_unix_socket_path("/tmp/bad\0.sock"));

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

    #[cfg(unix)]
    #[test]
    fn reads_external_controller_unix_when_tcp_is_empty() {
        let dir = make_temp_dir("unix_sock");
        fs::write(
            dir.join("clash-verge.yaml"),
            "external-controller: ''\nexternal-controller-unix: /tmp/verge-mihomo.sock\nsecret: 'u-sec'\n",
        )
        .unwrap();

        let cfg = read_clash_api_config(&dir);
        assert!(cfg.allowed_loopback);
        assert_eq!(
            cfg.unix_socket,
            Some(PathBuf::from("/tmp/verge-mihomo.sock"))
        );
        assert_eq!(cfg.secret, "u-sec");
        assert_eq!(cfg.host_header(), "localhost");
        assert_eq!(cfg.display_addr(), "unix:/tmp/verge-mihomo.sock");

        fs::write(
            dir.join("clash-verge.yaml"),
            "external-controller-unix: /tmp/../bad.sock\n",
        )
        .unwrap();
        let bad = read_clash_api_config(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert!(!bad.allowed_loopback);
        assert!(bad.unix_socket.is_none());
    }
}
