use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Deserialize;

pub const REPO_WEB_PREFIX: &str = "https://github.com/LTAND/clash-traffic-stats/";
pub const REPO_DOWNLOAD_PREFIX: &str =
    "https://github.com/LTAND/clash-traffic-stats/releases/download/";
#[cfg(test)]
pub const RELEASES_PAGE_URL: &str = "https://github.com/LTAND/clash-traffic-stats/releases";
pub const ISSUES_PAGE_URL: &str =
    "https://github.com/LTAND/clash-traffic-stats/issues/new/choose";

#[cfg(windows)]
const API_HOST: &str = "api.github.com";
#[cfg(windows)]
const API_LATEST_RELEASE_PATH: &str = "/repos/LTAND/clash-traffic-stats/releases/latest";
#[cfg(unix)]
const API_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/LTAND/clash-traffic-stats/releases/latest";
#[cfg(any(windows, unix))]
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_CHECKSUMS_BYTES: usize = 64 * 1024;
const MAX_ASSET_BYTES: u64 = 128 * 1024 * 1024;
#[cfg(any(windows, unix))]
const MAX_REDIRECT_HOPS: usize = 5;
const PROGRESS_EMIT_BYTES: u64 = 128 * 1024;
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: SemVer,
    pub tag: String,
    pub html_url: String,
    pub published_at: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeKind {
    WindowsInstaller,
    WindowsPortableZip,
    MacOsDmg,
    LinuxPortableTarGz,
    LinuxDeb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeProgress {
    Downloading { downloaded: u64, total: u64 },
    Verifying,
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpgradeAction {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    QuitApp,
    #[cfg_attr(windows, allow(dead_code))]
    OpenedPackage(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    UpToDate { current: SemVer, latest: SemVer },
    UpdateAvailable(ReleaseInfo),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateCheckState {
    #[default]
    Idle,
    Checking,
    UpToDate { latest: SemVer },
    UpdateAvailable(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: u64,
    },
    Verifying(ReleaseInfo),
    Installing(ReleaseInfo),
    OpenedPackage {
        info: ReleaseInfo,
        path: String,
    },
    Failed {
        message: String,
        retry_info: Option<ReleaseInfo>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Network(u32),
    HttpStatus(u32),
    RateLimited(u32),
    NoPublishedRelease,
    ResponseTooLarge,
    InvalidJson(String),
    InvalidVersion(String),
    InvalidRelease(String),
    DisallowedUrl(String),
    AssetNotFound(String),
    ChecksumMissing(String),
    ChecksumMismatch,
    RedirectLimitExceeded,
    Io(String),
    LaunchFailed(String),
    UnsupportedPlatform,
}

#[derive(Debug, Deserialize)]
struct ReleaseAssetResponse {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct LatestReleaseResponse {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<ReleaseAssetResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpsUrl {
    pub host: String,
    pub port: u16,
    pub path_and_query: String,
}

pub fn parse_semver(raw: &str) -> Result<SemVer, UpdateError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(UpdateError::InvalidVersion(raw.to_string()));
    }

    let without_prefix = if let Some(rest) = trimmed.strip_prefix('v') {
        rest
    } else if let Some(rest) = trimmed.strip_prefix('V') {
        rest
    } else {
        trimmed
    };

    let mut parts = without_prefix.split('.');
    let Some(major_s) = parts.next() else {
        return Err(UpdateError::InvalidVersion(raw.to_string()));
    };
    let Some(minor_s) = parts.next() else {
        return Err(UpdateError::InvalidVersion(raw.to_string()));
    };
    let Some(patch_s) = parts.next() else {
        return Err(UpdateError::InvalidVersion(raw.to_string()));
    };
    if parts.next().is_some() {
        return Err(UpdateError::InvalidVersion(raw.to_string()));
    }

    let parse_part = |s: &str| -> Option<u64> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<u64>().ok()
    };

    match (parse_part(major_s), parse_part(minor_s), parse_part(patch_s)) {
        (Some(major), Some(minor), Some(patch)) => Ok(SemVer {
            major,
            minor,
            patch,
        }),
        _ => Err(UpdateError::InvalidVersion(raw.to_string())),
    }
}

pub fn validate_github_url(url: &str) -> Result<(), UpdateError> {
    if url.is_empty()
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.contains('\\')
        || url.contains('@')
    {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }

    let Some(suffix) = url.strip_prefix(REPO_WEB_PREFIX) else {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    };

    let path_only = suffix.split(['?', '#']).next().unwrap_or(suffix);

    if path_only.split('/').any(|seg| seg == "..") {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }

    let allowed = path_only == "releases"
        || path_only.starts_with("releases/")
        || path_only == "issues"
        || path_only.starts_with("issues/");

    if !allowed {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }

    Ok(())
}

pub fn validate_release_url(url: &str) -> Result<(), UpdateError> {
    validate_github_url(url)?;
    let suffix = url
        .strip_prefix(REPO_WEB_PREFIX)
        .ok_or_else(|| UpdateError::DisallowedUrl(url.to_string()))?;
    let path_only = suffix.split(['?', '#']).next().unwrap_or(suffix);
    if path_only == "releases" || path_only.starts_with("releases/") {
        Ok(())
    } else {
        Err(UpdateError::DisallowedUrl(url.to_string()))
    }
}

pub fn validate_release_download_url(url: &str) -> Result<(), UpdateError> {
    if url.is_empty()
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.contains('\\')
        || url.contains('@')
    {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }
    let Some(suffix) = url.strip_prefix(REPO_DOWNLOAD_PREFIX) else {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    };
    let path_only = suffix.split(['?', '#']).next().unwrap_or(suffix);
    if path_only.is_empty() || path_only.split('/').any(|seg| seg == ".." || seg.is_empty()) {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }
    Ok(())
}

pub fn sanitize_asset_filename(name: &str) -> Result<&str, UpdateError> {
    if name.is_empty()
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.chars().any(|c| c.is_control())
    {
        return Err(UpdateError::InvalidRelease(name.to_string()));
    }
    Ok(name)
}

fn is_valid_hostname_label(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_allowed_download_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "github.com" || lower == "api.github.com" {
        return true;
    }
    if let Some(sub) = lower.strip_suffix(".githubusercontent.com") {
        return !sub.is_empty() && sub.split('.').all(is_valid_hostname_label);
    }
    false
}

pub fn parse_https_url(url: &str) -> Result<ParsedHttpsUrl, UpdateError> {
    if url.is_empty()
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.contains('\\')
        || url.contains('@')
    {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    };
    let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    // Drop URL fragment before sending over HTTP.
    let path_and_query = path_and_query
        .split('#')
        .next()
        .unwrap_or(path_and_query);
    let path_and_query = if path_and_query.is_empty() {
        "/"
    } else if path_and_query.starts_with('?') {
        // Normalize query-only path to "/?<query>" below.
        path_and_query
    } else {
        path_and_query
    };
    let normalized_path = if path_and_query.starts_with('?') {
        format!("/{path_and_query}")
    } else {
        path_and_query.to_string()
    };

    let path_only = normalized_path
        .split('?')
        .next()
        .unwrap_or(&normalized_path);
    if path_only.split('/').any(|seg| seg == "..") {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }

    let (host, port) = match authority.split_once(':') {
        Some((h, p_str)) => {
            let port = p_str
                .parse::<u16>()
                .ok()
                .filter(|&p| p > 0)
                .ok_or_else(|| UpdateError::DisallowedUrl(url.to_string()))?;
            (h, port)
        }
        None => (authority, 443u16),
    };

    if host.is_empty() || !host.split('.').all(is_valid_hostname_label) {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }

    Ok(ParsedHttpsUrl {
        host: host.to_string(),
        port,
        path_and_query: normalized_path,
    })
}

pub fn validate_download_hop_url(url: &str) -> Result<ParsedHttpsUrl, UpdateError> {
    let parsed = parse_https_url(url)?;
    if !is_allowed_download_host(&parsed.host) {
        return Err(UpdateError::DisallowedUrl(url.to_string()));
    }
    Ok(parsed)
}

#[cfg(any(windows, test))]
fn resolve_redirect_url(base: &ParsedHttpsUrl, location: &str) -> Result<String, UpdateError> {
    let loc = location.trim();
    if loc.starts_with("https://") {
        return Ok(loc.to_string());
    }
    if loc.starts_with('/') && !loc.starts_with("//") {
        if base.port == 443 {
            return Ok(format!("https://{}{loc}", base.host));
        }
        return Ok(format!("https://{}:{}{loc}", base.host, base.port));
    }
    Err(UpdateError::DisallowedUrl(loc.to_string()))
}

pub fn parse_latest_release_json(
    body: &str,
    current_version: &str,
) -> Result<UpdateOutcome, UpdateError> {
    let resp: LatestReleaseResponse = serde_json::from_str(body)
        .map_err(|e| UpdateError::InvalidJson(e.to_string()))?;

    if resp.draft || resp.prerelease {
        return Err(UpdateError::InvalidRelease(resp.tag_name));
    }

    validate_release_url(&resp.html_url)?;

    let current = parse_semver(current_version)?;
    let latest = parse_semver(&resp.tag_name)?;

    let assets = resp
        .assets
        .into_iter()
        .filter_map(|a| {
            let name = sanitize_asset_filename(&a.name).ok()?.to_string();
            validate_release_download_url(&a.browser_download_url).ok()?;
            Some(ReleaseAsset {
                name,
                download_url: a.browser_download_url,
                size: a.size,
            })
        })
        .collect();

    if latest > current {
        Ok(UpdateOutcome::UpdateAvailable(ReleaseInfo {
            version: latest,
            tag: resp.tag_name,
            html_url: resp.html_url,
            published_at: resp.published_at,
            assets,
        }))
    } else {
        Ok(UpdateOutcome::UpToDate { current, latest })
    }
}

pub fn expected_upgrade_asset(
    version: SemVer,
    is_portable: bool,
    os: &str,
    arch: &str,
) -> Option<(String, UpgradeKind)> {
    match (os, arch, is_portable) {
        ("windows", "x86_64", false) => Some((
            format!("ClashTrafficStats-v{version}-windows-x64-setup.exe"),
            UpgradeKind::WindowsInstaller,
        )),
        ("windows", "x86_64", true) => Some((
            format!("ClashTrafficStats-v{version}-windows-x64-portable.zip"),
            UpgradeKind::WindowsPortableZip,
        )),
        ("macos", "aarch64", _) => Some((
            format!("ClashTrafficStats-v{version}-macos-arm64.dmg"),
            UpgradeKind::MacOsDmg,
        )),
        ("macos", "x86_64", _) => Some((
            format!("ClashTrafficStats-v{version}-macos-x64.dmg"),
            UpgradeKind::MacOsDmg,
        )),
        ("linux", "x86_64", true) => Some((
            format!("ClashTrafficStats-v{version}-linux-x64-portable.tar.gz"),
            UpgradeKind::LinuxPortableTarGz,
        )),
        ("linux", "x86_64", false) => Some((
            format!("ClashTrafficStats-v{version}-linux-x64.deb"),
            UpgradeKind::LinuxDeb,
        )),
        _ => None,
    }
}

pub fn select_upgrade_asset<'a>(
    info: &'a ReleaseInfo,
    is_portable: bool,
    os: &str,
    arch: &str,
) -> Result<(&'a ReleaseAsset, UpgradeKind), UpdateError> {
    let (expected_name, kind) = expected_upgrade_asset(info.version, is_portable, os, arch)
        .ok_or(UpdateError::UnsupportedPlatform)?;
    let asset = info
        .assets
        .iter()
        .find(|a| a.name == expected_name)
        .ok_or(UpdateError::AssetNotFound(expected_name))?;
    Ok((asset, kind))
}

pub fn find_checksums_asset(info: &ReleaseInfo) -> Option<&ReleaseAsset> {
    info.assets.iter().find(|a| a.name == "SHA256SUMS.txt")
}

/// Parses GNU `sha256sum`, macOS `shasum -a 256`, and PowerShell `package_windows.ps1` manifests.
pub fn parse_sha256sums(content: &str, asset_name: &str) -> Option<String> {
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash_raw) = parts.next() else {
            continue;
        };
        let Some(file_raw) = parts.next() else {
            continue;
        };
        if parts.next().is_some() {
            continue;
        }
        if hash_raw.len() != 64 || !hash_raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let file_name = file_raw.strip_prefix('*').unwrap_or(file_raw);
        let file_name = file_name.strip_prefix("./").unwrap_or(file_name);
        if file_name == asset_name {
            return Some(hash_raw.to_ascii_lowercase());
        }
    }
    None
}

/// Minimal pure-Rust streaming SHA-256 implementation (FIPS 180-4) with zero dependencies.
#[derive(Clone)]
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().enumerate().take(16) {
            let off = i * 4;
            *word =
                u32::from_be_bytes([block[off], block[off + 1], block[off + 2], block[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            let block = self.buf;
            Self::compress(&mut self.state, &block);
            self.buf_len = 0;
            data = &data[need..];
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.state, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            Self::compress(&mut self.state, &block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.state, &block);

        let mut out = String::with_capacity(64);
        for word in self.state {
            use fmt::Write as _;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

pub fn build_diagnostic_info(
    app_version: &str,
    is_portable: bool,
    collector_phase: &str,
) -> String {
    let mode = if is_portable { "Portable" } else { "Installed" };
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    format!(
        "App Version: v{app_version}\nRun Mode: {mode}\nOS: {os} ({arch})\nCollector Phase: {collector_phase}"
    )
}

#[cfg(windows)]
pub fn check_latest_release(current_version: &str) -> Result<UpdateOutcome, UpdateError> {
    let body = fetch_latest_release_json(current_version)?;
    parse_latest_release_json(&body, current_version)
}

#[cfg(unix)]
pub fn check_latest_release(current_version: &str) -> Result<UpdateOutcome, UpdateError> {
    use std::io::Read;

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .user_agent(format!("clash-traffic-stats/{current_version}"))
        .build()
        .map_err(|_| UpdateError::Network(1))?;

    let resp = client
        .get(API_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .map_err(|e| {
            let code = if e.is_timeout() {
                408
            } else if e.is_connect() {
                10061
            } else {
                2
            };
            UpdateError::Network(code)
        })?;

    let status = resp.status().as_u16() as u32;
    if status == 404 {
        return Err(UpdateError::NoPublishedRelease);
    }
    if status == 403 || status == 429 {
        return Err(UpdateError::RateLimited(status));
    }
    if status != 200 {
        return Err(UpdateError::HttpStatus(status));
    }

    let mut buf = Vec::new();
    resp.take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| UpdateError::Network(3))?;
    if buf.len() > MAX_RESPONSE_BYTES {
        return Err(UpdateError::ResponseTooLarge);
    }
    let body = String::from_utf8(buf).map_err(|e| UpdateError::InvalidJson(e.to_string()))?;
    parse_latest_release_json(&body, current_version)
}

#[cfg(not(any(windows, unix)))]
pub fn check_latest_release(_current_version: &str) -> Result<UpdateOutcome, UpdateError> {
    Err(UpdateError::Network(0))
}

#[cfg(windows)]
struct WinHttpHandle(*mut core::ffi::c_void);

#[cfg(windows)]
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 is a valid WinHTTP handle owned by this wrapper.
            unsafe {
                windows_sys::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
use crate::platform::windows::to_wide_null;

#[cfg(windows)]
fn last_win32_error() -> UpdateError {
    // SAFETY: GetLastError has no preconditions.
    let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
    UpdateError::Network(err)
}

#[cfg(windows)]
fn query_winhttp_string_header(
    request: *mut core::ffi::c_void,
    query: u32,
) -> Option<String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, GetLastError};
    use windows_sys::Win32::Networking::WinHttp::WinHttpQueryHeaders;

    let mut buf_bytes: u32 = 0;
    // SAFETY: Passing null buffer queries the required byte length.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            query,
            ptr::null(),
            ptr::null_mut(),
            &mut buf_bytes,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        if err != ERROR_INSUFFICIENT_BUFFER || buf_bytes == 0 {
            return None;
        }
    }
    let word_count = (buf_bytes as usize).div_ceil(2);
    let mut wide = vec![0u16; word_count];
    // SAFETY: wide buffer has at least buf_bytes capacity and proper u16 alignment.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            query,
            ptr::null(),
            wide.as_mut_ptr().cast(),
            &mut buf_bytes,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    let actual_words = (buf_bytes as usize / 2).min(wide.len());
    let slice = &wide[..actual_words];
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16(&slice[..end]).ok()
}

#[cfg(windows)]
fn fetch_latest_release_json(current_version: &str) -> Result<String, UpdateError> {
    use std::ptr;
    use windows_sys::Win32::Networking::WinHttp::{
        INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };

    let ua = to_wide_null(&format!("clash-traffic-stats/{current_version}"));
    // SAFETY: ua is NUL-terminated UTF-16 and lives across the call.
    let session_raw = unsafe {
        WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if session_raw.is_null() {
        return Err(last_win32_error());
    }
    let session = WinHttpHandle(session_raw);

    // SAFETY: session.0 is valid. Timeouts: resolve/connect/send 6s, receive 8s.
    let ok = unsafe { WinHttpSetTimeouts(session.0, 6000, 6000, 6000, 8000) };
    if ok == 0 {
        return Err(last_win32_error());
    }

    let host = to_wide_null(API_HOST);
    // SAFETY: session.0 is valid and host is NUL-terminated UTF-16.
    let connect_raw =
        unsafe { WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) };
    if connect_raw.is_null() {
        return Err(last_win32_error());
    }
    let connect = WinHttpHandle(connect_raw);

    let verb = to_wide_null("GET");
    let path = to_wide_null(API_LATEST_RELEASE_PATH);
    // SAFETY: connect.0 is valid; verb and path are NUL-terminated UTF-16.
    let request_raw = unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request_raw.is_null() {
        return Err(last_win32_error());
    }
    let request = WinHttpHandle(request_raw);

    let headers =
        to_wide_null("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    let headers_len = headers.len().saturating_sub(1) as u32;
    // SAFETY: request.0 is valid; headers stays alive and headers_len excludes trailing NUL.
    let ok = unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            headers_len,
            ptr::null(),
            0,
            0,
            0,
        )
    };
    if ok == 0 {
        return Err(last_win32_error());
    }

    // SAFETY: request.0 is valid after successful send.
    let ok = unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) };
    if ok == 0 {
        return Err(last_win32_error());
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: status_code buffer is properly aligned and sized for a u32.
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&mut status_code as *mut u32).cast(),
            &mut status_len,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(last_win32_error());
    }

    match status_code {
        200 => {}
        404 => return Err(UpdateError::NoPublishedRelease),
        403 | 429 => return Err(UpdateError::RateLimited(status_code)),
        other => return Err(UpdateError::HttpStatus(other)),
    }

    let mut buf: Vec<u8> = Vec::new();
    loop {
        let mut available: u32 = 0;
        // SAFETY: request.0 is valid.
        let ok = unsafe { WinHttpQueryDataAvailable(request.0, &mut available) };
        if ok == 0 {
            return Err(last_win32_error());
        }
        if available == 0 {
            break;
        }
        let next_len = buf.len().saturating_add(available as usize);
        if next_len > MAX_RESPONSE_BYTES {
            return Err(UpdateError::ResponseTooLarge);
        }

        let start = buf.len();
        buf.resize(next_len, 0);
        let mut read: u32 = 0;
        // SAFETY: slice &mut buf[start..] has capacity `available`.
        let ok = unsafe {
            WinHttpReadData(
                request.0,
                buf[start..].as_mut_ptr().cast(),
                available,
                &mut read,
            )
        };
        if ok == 0 {
            return Err(last_win32_error());
        }
        buf.truncate(start + read as usize);
        if read == 0 {
            break;
        }
    }

    String::from_utf8(buf).map_err(|e| UpdateError::InvalidJson(e.to_string()))
}

type ChunkCallback<'a> = &'a mut dyn FnMut(&[u8], u64) -> Result<(), UpdateError>;

#[cfg(windows)]
fn download_https_stream(
    url: &str,
    current_version: &str,
    max_bytes: u64,
    on_chunk: ChunkCallback<'_>,
) -> Result<(), UpdateError> {
    use std::ptr;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_CONTENT_LENGTH,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };

    let ua = to_wide_null(&format!("clash-traffic-stats/{current_version}"));
    // SAFETY: ua is NUL-terminated UTF-16 and lives across the call.
    let session_raw = unsafe {
        WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if session_raw.is_null() {
        return Err(last_win32_error());
    }
    let session = WinHttpHandle(session_raw);

    // SAFETY: session.0 is valid. Timeouts: resolve/connect/send 10s, receive 30s.
    let ok = unsafe { WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 30_000) };
    if ok == 0 {
        return Err(last_win32_error());
    }

    let mut current_url = url.to_string();
    let verb = to_wide_null("GET");
    let headers = to_wide_null("Accept: application/octet-stream\r\n");
    let headers_len = headers.len().saturating_sub(1) as u32;

    for hop in 0..=MAX_REDIRECT_HOPS {
        let parsed = validate_download_hop_url(&current_url)?;
        let host = to_wide_null(&parsed.host);
        // SAFETY: session.0 is valid and host is NUL-terminated UTF-16.
        let connect_raw = unsafe { WinHttpConnect(session.0, host.as_ptr(), parsed.port, 0) };
        if connect_raw.is_null() {
            return Err(last_win32_error());
        }
        let connect = WinHttpHandle(connect_raw);

        let path = to_wide_null(&parsed.path_and_query);
        // SAFETY: connect.0 is valid; verb and path are NUL-terminated UTF-16.
        let request_raw = unsafe {
            WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                path.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        };
        if request_raw.is_null() {
            return Err(last_win32_error());
        }
        let request = WinHttpHandle(request_raw);

        let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        // SAFETY: redirect_policy is a valid u32 living across the call.
        let ok = unsafe {
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&redirect_policy as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if ok == 0 {
            return Err(last_win32_error());
        }

        // SAFETY: request.0 is valid; headers stays alive and excludes trailing NUL.
        let ok = unsafe {
            WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                headers_len,
                ptr::null(),
                0,
                0,
                0,
            )
        };
        if ok == 0 {
            return Err(last_win32_error());
        }

        // SAFETY: request.0 is valid after successful send.
        let ok = unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) };
        if ok == 0 {
            return Err(last_win32_error());
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        // SAFETY: status_code is properly aligned and sized for a u32.
        let ok = unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                (&mut status_code as *mut u32).cast(),
                &mut status_len,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(last_win32_error());
        }

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            if hop == MAX_REDIRECT_HOPS {
                return Err(UpdateError::RedirectLimitExceeded);
            }
            let location = query_winhttp_string_header(request.0, WINHTTP_QUERY_LOCATION)
                .ok_or_else(|| UpdateError::DisallowedUrl(String::new()))?;
            current_url = resolve_redirect_url(&parsed, &location)?;
            continue;
        }

        match status_code {
            200 => {}
            404 => return Err(UpdateError::NoPublishedRelease),
            403 | 429 => return Err(UpdateError::RateLimited(status_code)),
            other => return Err(UpdateError::HttpStatus(other)),
        }

        let content_length = query_winhttp_string_header(request.0, WINHTTP_QUERY_CONTENT_LENGTH)
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if content_length > max_bytes {
            return Err(UpdateError::ResponseTooLarge);
        }

        let mut chunk = vec![0u8; 32 * 1024];
        let mut total_read: u64 = 0;
        loop {
            let mut read: u32 = 0;
            // SAFETY: chunk has length 32 KiB and is valid for writing.
            let ok = unsafe {
                WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                )
            };
            if ok == 0 {
                return Err(last_win32_error());
            }
            if read == 0 {
                break;
            }
            total_read = total_read.saturating_add(read as u64);
            if total_read > max_bytes {
                return Err(UpdateError::ResponseTooLarge);
            }
            on_chunk(&chunk[..read as usize], content_length)?;
        }
        return Ok(());
    }

    Err(UpdateError::RedirectLimitExceeded)
}

#[cfg(unix)]
fn download_https_stream(
    url: &str,
    current_version: &str,
    max_bytes: u64,
    on_chunk: ChunkCallback<'_>,
) -> Result<(), UpdateError> {
    use std::io::Read;

    validate_download_hop_url(url)?;

    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECT_HOPS {
            return attempt.error(std::io::Error::other("too many redirects"));
        }
        if validate_download_hop_url(attempt.url().as_str()).is_ok() {
            attempt.follow()
        } else {
            attempt.error(std::io::Error::other("disallowed redirect host"))
        }
    });

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .redirect(policy)
        .user_agent(format!("clash-traffic-stats/{current_version}"))
        .build()
        .map_err(|_| UpdateError::Network(1))?;

    let mut resp = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("too many redirects") {
                UpdateError::RedirectLimitExceeded
            } else if msg.contains("disallowed redirect host") {
                UpdateError::DisallowedUrl(msg)
            } else if e.is_timeout() {
                UpdateError::Network(408)
            } else if e.is_connect() {
                UpdateError::Network(10061)
            } else {
                UpdateError::Network(2)
            }
        })?;

    let status = resp.status().as_u16() as u32;
    match status {
        200 => {}
        404 => return Err(UpdateError::NoPublishedRelease),
        403 | 429 => return Err(UpdateError::RateLimited(status)),
        other => return Err(UpdateError::HttpStatus(other)),
    }

    let content_length = resp.content_length().unwrap_or(0);
    if content_length > max_bytes {
        return Err(UpdateError::ResponseTooLarge);
    }

    let mut chunk = vec![0u8; 32 * 1024];
    let mut total_read: u64 = 0;
    loop {
        let read = resp.read(&mut chunk).map_err(|_| UpdateError::Network(3))?;
        if read == 0 {
            break;
        }
        total_read = total_read.saturating_add(read as u64);
        if total_read > max_bytes {
            return Err(UpdateError::ResponseTooLarge);
        }
        on_chunk(&chunk[..read], content_length)?;
    }
    Ok(())
}

#[cfg(not(any(windows, unix)))]
fn download_https_stream(
    _url: &str,
    _current_version: &str,
    _max_bytes: u64,
    _on_chunk: ChunkCallback<'_>,
) -> Result<(), UpdateError> {
    Err(UpdateError::UnsupportedPlatform)
}

#[cfg(windows)]
fn build_windows_portable_script() -> &'static str {
    r#"param(
    [Parameter(Mandatory=$true)][string]$ZipPath,
    [Parameter(Mandatory=$true)][string]$TargetExe,
    [Parameter(Mandatory=$true)][int]$ParentPid
)
$ErrorActionPreference = 'Stop'
$targetDir = Split-Path -Parent $TargetExe
$stageDir = Join-Path ([System.IO.Path]::GetTempPath()) ("cts-upd-" + [guid]::NewGuid().ToString("N"))
$bakExe = "$TargetExe.bak"

try {
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue)) { break }
        Start-Sleep -Milliseconds 150
    }
    if (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue) {
        Start-Sleep -Milliseconds 500
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
    [System.IO.Compression.ZipFile]::ExtractToDirectory($ZipPath, $stageDir)

    $newExe = Join-Path $stageDir 'ClashTrafficStats.exe'
    if (-not (Test-Path $newExe)) {
        $found = Get-ChildItem -Path $stageDir -Filter 'ClashTrafficStats.exe' -Recurse | Select-Object -First 1
        if (-not $found) { throw 'Missing ClashTrafficStats.exe inside update zip' }
        $newExe = $found.FullName
        $stageRoot = Split-Path -Parent $newExe
    } else {
        $stageRoot = $stageDir
    }

    $movedOld = $false
    if (Test-Path $TargetExe) {
        if (Test-Path $bakExe) { Remove-Item -Force $bakExe }
        Move-Item -Path $TargetExe -Destination $bakExe -Force
        $movedOld = $true
    }
    try {
        Copy-Item -Path $newExe -Destination $TargetExe -Force
    } catch {
        if ($movedOld -and (Test-Path $bakExe)) {
            Move-Item -Path $bakExe -Destination $TargetExe -Force
        }
        throw
    }

    foreach ($doc in @('README.md', 'README_EN.md', 'CHANGELOG.md')) {
        $srcDoc = Join-Path $stageRoot $doc
        if (Test-Path $srcDoc) {
            Copy-Item -Path $srcDoc -Destination (Join-Path $targetDir $doc) -Force
        }
    }
    if (Test-Path $bakExe) { Remove-Item -Force $bakExe -ErrorAction SilentlyContinue }
    Start-Process -FilePath $TargetExe -WorkingDirectory $targetDir
} finally {
    Remove-Item -Path $stageDir -Recurse -Force -ErrorAction SilentlyContinue
}
"#
}

#[cfg(target_os = "linux")]
fn find_extracted_binary(dir: &Path, target_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.file_name().and_then(|n| n.to_str()) == Some(target_name)
        {
            return Some(path);
        }
        if path.is_dir()
            && let Some(found) = find_extracted_binary(&path, target_name)
        {
            return Some(found);
        }
    }
    None
}

fn apply_downloaded_package(final_path: &Path, kind: UpgradeKind) -> Result<UpgradeAction, UpdateError> {
    match kind {
        #[cfg(windows)]
        UpgradeKind::WindowsInstaller => {
            Command::new(final_path)
                .spawn()
                .map_err(|e| UpdateError::LaunchFailed(e.to_string()))?;
            Ok(UpgradeAction::QuitApp)
        }
        #[cfg(windows)]
        UpgradeKind::WindowsPortableZip => {
            use std::os::windows::process::CommandExt;

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let current_exe =
                std::env::current_exe().map_err(|e| UpdateError::Io(e.to_string()))?;
            let script_path = final_path
                .parent()
                .ok_or_else(|| UpdateError::Io("missing update directory".to_string()))?
                .join("apply-portable-update.ps1");
            fs::write(&script_path, build_windows_portable_script().as_bytes())
                .map_err(|e| UpdateError::Io(e.to_string()))?;

            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(&script_path)
                .arg("-ZipPath")
                .arg(final_path)
                .arg("-TargetExe")
                .arg(&current_exe)
                .arg("-ParentPid")
                .arg(std::process::id().to_string())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| UpdateError::LaunchFailed(e.to_string()))?;
            Ok(UpgradeAction::QuitApp)
        }
        #[cfg(target_os = "macos")]
        UpgradeKind::MacOsDmg => {
            Command::new("open")
                .arg(final_path)
                .spawn()
                .map_err(|e| UpdateError::LaunchFailed(e.to_string()))?;
            Ok(UpgradeAction::OpenedPackage(final_path.to_path_buf()))
        }
        #[cfg(target_os = "linux")]
        UpgradeKind::LinuxPortableTarGz => {
            use std::os::unix::fs::PermissionsExt;

            let update_dir = final_path
                .parent()
                .ok_or_else(|| UpdateError::Io("missing update directory".to_string()))?;
            let stage_dir = update_dir.join(format!("extract-{}", std::process::id()));
            let _ = fs::remove_dir_all(&stage_dir);
            fs::create_dir_all(&stage_dir).map_err(|e| UpdateError::Io(e.to_string()))?;

            let status = Command::new("tar")
                .args(["-xzf"])
                .arg(final_path)
                .arg("-C")
                .arg(&stage_dir)
                .status()
                .map_err(|e| {
                    let _ = fs::remove_dir_all(&stage_dir);
                    UpdateError::LaunchFailed(e.to_string())
                })?;
            if !status.success() {
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(UpdateError::LaunchFailed(format!("tar exited with {status}")));
            }

            let Some(new_bin) = find_extracted_binary(&stage_dir, "clash-traffic-stats") else {
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(UpdateError::AssetNotFound("clash-traffic-stats".to_string()));
            };

            let current_exe = std::env::current_exe().map_err(|e| {
                let _ = fs::remove_dir_all(&stage_dir);
                UpdateError::Io(e.to_string())
            })?;
            let sibling_new = current_exe.with_extension("new");
            if let Err(e) = fs::copy(&new_bin, &sibling_new) {
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(UpdateError::Io(e.to_string()));
            }
            if let Err(e) = fs::set_permissions(&sibling_new, fs::Permissions::from_mode(0o755)) {
                let _ = fs::remove_file(&sibling_new);
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(UpdateError::Io(e.to_string()));
            }
            if let Err(e) = fs::rename(&sibling_new, &current_exe) {
                let _ = fs::remove_file(&sibling_new);
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(UpdateError::Io(e.to_string()));
            }
            let _ = fs::remove_dir_all(&stage_dir);

            Command::new(&current_exe)
                .spawn()
                .map_err(|e| UpdateError::LaunchFailed(e.to_string()))?;
            Ok(UpgradeAction::QuitApp)
        }
        #[cfg(target_os = "linux")]
        UpgradeKind::LinuxDeb => {
            Command::new("xdg-open")
                .arg(final_path)
                .spawn()
                .map_err(|e| UpdateError::LaunchFailed(e.to_string()))?;
            Ok(UpgradeAction::OpenedPackage(final_path.to_path_buf()))
        }
        #[allow(unreachable_patterns)]
        _ => Err(UpdateError::UnsupportedPlatform),
    }
}

pub fn current_app_version() -> Cow<'static, str> {
    #[cfg(debug_assertions)]
    if let Ok(raw) = std::env::var("CTS_DEBUG_VERSION") {
        let trimmed = raw.trim();
        if parse_semver(trimmed).is_ok() {
            return Cow::Owned(trimmed.to_string());
        }
    }
    Cow::Borrowed(env!("CARGO_PKG_VERSION"))
}

fn download_and_verify_asset(
    info: &ReleaseInfo,
    current_version: &str,
    is_portable: bool,
    on_progress: &mut impl FnMut(UpgradeProgress),
) -> Result<(PathBuf, UpgradeKind), UpdateError> {
    let (asset, kind) = select_upgrade_asset(
        info,
        is_portable,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )?;
    let sums_asset = find_checksums_asset(info)
        .ok_or_else(|| UpdateError::ChecksumMissing("SHA256SUMS.txt".to_string()))?;

    let mut sums_bytes: Vec<u8> = Vec::new();
    download_https_stream(
        &sums_asset.download_url,
        current_version,
        MAX_CHECKSUMS_BYTES as u64,
        &mut |chunk, _| {
            sums_bytes.extend_from_slice(chunk);
            Ok(())
        },
    )?;
    let sums_text =
        String::from_utf8(sums_bytes).map_err(|e| UpdateError::InvalidJson(e.to_string()))?;
    let expected_hash = parse_sha256sums(&sums_text, &asset.name)
        .ok_or_else(|| UpdateError::ChecksumMissing(asset.name.clone()))?;

    let update_dir = std::env::temp_dir().join("clash-traffic-stats-updates");
    fs::create_dir_all(&update_dir).map_err(|e| UpdateError::Io(e.to_string()))?;
    let safe_name = sanitize_asset_filename(&asset.name)?;
    let part_path = update_dir.join(format!("{safe_name}.part"));
    let final_path = update_dir.join(safe_name);

    let mut file = File::create(&part_path).map_err(|e| UpdateError::Io(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut reported_total: u64 = asset.size;
    let mut last_emit_bytes: u64 = 0;
    let mut last_emit_time = Instant::now();
    let mut emitted_any = false;

    let dl_result = download_https_stream(
        &asset.download_url,
        current_version,
        MAX_ASSET_BYTES,
        &mut |chunk, content_len| {
            file.write_all(chunk)
                .map_err(|e| UpdateError::Io(e.to_string()))?;
            hasher.update(chunk);
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if content_len > 0 {
                reported_total = content_len;
            }
            if !emitted_any
                || downloaded.saturating_sub(last_emit_bytes) >= PROGRESS_EMIT_BYTES
                || last_emit_time.elapsed() >= PROGRESS_EMIT_INTERVAL
            {
                emitted_any = true;
                last_emit_bytes = downloaded;
                last_emit_time = Instant::now();
                on_progress(UpgradeProgress::Downloading {
                    downloaded,
                    total: reported_total,
                });
            }
            Ok(())
        },
    );

    if let Err(e) = dl_result {
        drop(file);
        let _ = fs::remove_file(&part_path);
        return Err(e);
    }

    if let Err(e) = file.flush() {
        drop(file);
        let _ = fs::remove_file(&part_path);
        return Err(UpdateError::Io(e.to_string()));
    }
    drop(file);

    on_progress(UpgradeProgress::Downloading {
        downloaded,
        total: reported_total.max(downloaded),
    });
    on_progress(UpgradeProgress::Verifying);

    let actual_hash = hasher.finalize_hex();
    if actual_hash != expected_hash {
        let _ = fs::remove_file(&part_path);
        return Err(UpdateError::ChecksumMismatch);
    }

    let _ = fs::remove_file(&final_path);
    fs::rename(&part_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        UpdateError::Io(e.to_string())
    })?;

    Ok((final_path, kind))
}

pub fn download_and_apply_upgrade(
    info: &ReleaseInfo,
    current_version: &str,
    is_portable: bool,
    mut on_progress: impl FnMut(UpgradeProgress),
) -> Result<UpgradeAction, UpdateError> {
    let (final_path, kind) =
        download_and_verify_asset(info, current_version, is_portable, &mut on_progress)?;
    on_progress(UpgradeProgress::Installing);
    apply_downloaded_package(&final_path, kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_semver_and_compares_correctly() {
        let v1 = parse_semver("0.1.0").unwrap();
        let v2 = parse_semver("v0.1.1").unwrap();
        let v3 = parse_semver("V0.2.0").unwrap();
        let v4 = parse_semver("  1.10.0  ").unwrap();

        assert_eq!(v1.to_string(), "0.1.0");
        assert_eq!(v2.to_string(), "0.1.1");
        assert_eq!(v3.to_string(), "0.2.0");
        assert_eq!(v4.to_string(), "1.10.0");
        assert!(v1 < v2);
        assert!(v2 < v3);
        assert!(v3 < v4);
    }

    #[test]
    fn rejects_invalid_or_prerelease_semver() {
        for bad in [
            "",
            "v",
            "0.1",
            "0.1.0.1",
            "v0.2.0-beta.1",
            "0.2.0+build.1",
            "vv0.1.0",
            "0.a.0",
            "-1.0.0",
            "1..0",
            "1.0.",
        ] {
            assert!(
                matches!(parse_semver(bad), Err(UpdateError::InvalidVersion(_))),
                "expected InvalidVersion for {bad:?}"
            );
        }
    }

    #[test]
    fn parses_release_json_positive_cases() {
        let newer_json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false,
            "published_at": "2026-05-01T12:00:00Z"
        }"#;
        match parse_latest_release_json(newer_json, "0.1.0").unwrap() {
            UpdateOutcome::UpdateAvailable(info) => {
                assert_eq!(
                    info.version,
                    SemVer {
                        major: 0,
                        minor: 2,
                        patch: 0
                    }
                );
                assert_eq!(info.tag, "v0.2.0");
                assert_eq!(
                    info.html_url,
                    "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0"
                );
                assert!(info.assets.is_empty());
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }

        let same_json = r#"{
            "tag_name": "v0.1.0",
            "html_url": "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.1.0"
        }"#;
        assert_eq!(
            parse_latest_release_json(same_json, "0.1.0").unwrap(),
            UpdateOutcome::UpToDate {
                current: SemVer {
                    major: 0,
                    minor: 1,
                    patch: 0
                },
                latest: SemVer {
                    major: 0,
                    minor: 1,
                    patch: 0
                },
            }
        );

        assert_eq!(
            parse_latest_release_json(same_json, "0.2.0").unwrap(),
            UpdateOutcome::UpToDate {
                current: SemVer {
                    major: 0,
                    minor: 2,
                    patch: 0
                },
                latest: SemVer {
                    major: 0,
                    minor: 1,
                    patch: 0
                },
            }
        );
    }

    #[test]
    fn parses_release_assets_and_filters_untrusted_urls() {
        let json = r#"{
            "tag_name": "v0.7.0",
            "html_url": "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.7.0",
            "assets": [
                {
                    "name": "ClashTrafficStats-v0.7.0-windows-x64-setup.exe",
                    "browser_download_url": "https://github.com/LTAND/clash-traffic-stats/releases/download/v0.7.0/ClashTrafficStats-v0.7.0-windows-x64-setup.exe",
                    "size": 1234567
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/LTAND/clash-traffic-stats/releases/download/v0.7.0/SHA256SUMS.txt",
                    "size": 512
                },
                {
                    "name": "../evil.exe",
                    "browser_download_url": "https://github.com/LTAND/clash-traffic-stats/releases/download/v0.7.0/evil.exe",
                    "size": 100
                },
                {
                    "name": "fake.exe",
                    "browser_download_url": "https://evil.example/fake.exe",
                    "size": 100
                }
            ]
        }"#;

        let UpdateOutcome::UpdateAvailable(info) =
            parse_latest_release_json(json, "0.6.2").unwrap()
        else {
            panic!("expected UpdateAvailable");
        };
        assert_eq!(info.assets.len(), 2);
        assert!(find_checksums_asset(&info).is_some());
        let (asset, kind) = select_upgrade_asset(&info, false, "windows", "x86_64").unwrap();
        assert_eq!(kind, UpgradeKind::WindowsInstaller);
        assert_eq!(asset.size, 1_234_567);
    }

    #[test]
    fn rejects_invalid_release_json_and_untrusted_payloads() {
        assert!(matches!(
            parse_latest_release_json("{not-json", "0.1.0"),
            Err(UpdateError::InvalidJson(_))
        ));
        assert!(matches!(
            parse_latest_release_json(
                r#"{"html_url":"https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0"}"#,
                "0.1.0"
            ),
            Err(UpdateError::InvalidJson(_))
        ));
        assert!(matches!(
            parse_latest_release_json(
                r#"{"tag_name":"v0.2.0","html_url":"https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0","draft":true}"#,
                "0.1.0"
            ),
            Err(UpdateError::InvalidRelease(_))
        ));
        assert!(matches!(
            parse_latest_release_json(
                r#"{"tag_name":"v0.2.0","html_url":"https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0","prerelease":true}"#,
                "0.1.0"
            ),
            Err(UpdateError::InvalidRelease(_))
        ));
        assert!(matches!(
            parse_latest_release_json(
                r#"{"tag_name":"v0.2.0-rc.1","html_url":"https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0-rc.1"}"#,
                "0.1.0"
            ),
            Err(UpdateError::InvalidVersion(_))
        ));
        for bad_url in [
            "https://evil.com/releases/v0.2.0",
            "https://github.com/other/repo/releases/tag/v0.2.0",
            "https://github.com/LTAND/clash-traffic-stats/issues/1",
        ] {
            let body = format!(r#"{{"tag_name":"v0.2.0","html_url":"{bad_url}"}}"#);
            assert!(
                matches!(
                    parse_latest_release_json(&body, "0.1.0"),
                    Err(UpdateError::DisallowedUrl(_))
                ),
                "expected DisallowedUrl for {bad_url:?}"
            );
        }
    }

    #[test]
    fn validates_github_url_allowlist() {
        for ok_url in [
            RELEASES_PAGE_URL,
            ISSUES_PAGE_URL,
            "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0",
            "https://github.com/LTAND/clash-traffic-stats/issues",
        ] {
            assert!(
                validate_github_url(ok_url).is_ok(),
                "expected valid url: {ok_url:?}"
            );
        }

        for bad_url in [
            "",
            "http://github.com/LTAND/clash-traffic-stats/releases",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "https://github.com/LTAND/clash-traffic-stats@evil.com/releases",
            "https://github.com/LTAND/clash-traffic-stats/releases/../../other/repo",
            "https://github.com/LTAND/clash-traffic-stats/releases & calc",
            "https://github.com/LTAND/clash-traffic-stats/releases\nfoo",
            "https://github.com/LTAND/clash-traffic-stats/releases\\..\\settings",
            "https://github.com/LTAND/clash-traffic-stats/settings",
            " https://github.com/LTAND/clash-traffic-stats/releases",
            "https://github.com/LTAND/clash-traffic-stats/releases-evil",
        ] {
            assert!(
                matches!(
                    validate_github_url(bad_url),
                    Err(UpdateError::DisallowedUrl(_))
                ),
                "expected DisallowedUrl for {bad_url:?}"
            );
        }

        assert!(validate_release_url(RELEASES_PAGE_URL).is_ok());
        assert!(matches!(
            validate_release_url(ISSUES_PAGE_URL),
            Err(UpdateError::DisallowedUrl(_))
        ));
    }

    #[test]
    fn validates_download_hop_urls_and_rejects_untrusted_redirects() {
        for ok in [
            "https://github.com/LTAND/clash-traffic-stats/releases/download/v0.6.2/app.exe",
            "https://api.github.com/repos/LTAND/clash-traffic-stats/releases/latest",
            "https://objects.githubusercontent.com/github-production-release-asset/123?token=abc",
            "https://release-assets.githubusercontent.com/file.zip#frag",
        ] {
            assert!(validate_download_hop_url(ok).is_ok(), "expected ok for {ok}");
        }

        for bad in [
            "http://github.com/LTAND/clash-traffic-stats/releases/download/v0.6.2/app.exe",
            "https://evil.com/app.exe",
            "https://github.com.evil.com/app.exe",
            "https://evilgithubusercontent.com/app.exe",
            "https://github.com@evil.com/app.exe",
            "https://objects.githubusercontent.com/a/../b",
            "https://objects.githubusercontent.com:bad/file",
        ] {
            assert!(
                matches!(
                    validate_download_hop_url(bad),
                    Err(UpdateError::DisallowedUrl(_))
                ),
                "expected DisallowedUrl for {bad}"
            );
        }

        let base = parse_https_url("https://github.com/a/b").unwrap();
        assert_eq!(
            resolve_redirect_url(&base, "/c/d?x=1").unwrap(),
            "https://github.com/c/d?x=1"
        );
        assert!(resolve_redirect_url(&base, "http://github.com/c").is_err());
        assert!(resolve_redirect_url(&base, "//evil.com/c").is_err());
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        let h_empty = Sha256::new().finalize_hex();
        assert_eq!(
            h_empty,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        let mut h_abc = Sha256::new();
        h_abc.update(b"abc");
        assert_eq!(
            h_abc.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let mut h_two_block = Sha256::new();
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        // Feed in small chunks to cover partial buffering and block rollover.
        h_two_block.update(&msg[..17]);
        h_two_block.update(&msg[17..]);
        assert_eq!(
            h_two_block.finalize_hex(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn parses_sha256sums_formats_and_rejects_invalid() {
        let upper = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
        let lower = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let content = format!(
            "\u{feff}{upper}  ClashTrafficStats-v0.6.2-windows-x64-setup.exe\n\
             {lower} *ClashTrafficStats-v0.6.2-windows-x64-portable.zip\n\
             {lower}  ./ClashTrafficStats-v0.6.2-macos-arm64.dmg\n\
             notahash  ClashTrafficStats-v0.6.2-linux-x64.deb\n"
        );

        assert_eq!(
            parse_sha256sums(&content, "ClashTrafficStats-v0.6.2-windows-x64-setup.exe").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            parse_sha256sums(&content, "ClashTrafficStats-v0.6.2-windows-x64-portable.zip")
                .as_deref(),
            Some(lower)
        );
        assert_eq!(
            parse_sha256sums(&content, "ClashTrafficStats-v0.6.2-macos-arm64.dmg").as_deref(),
            Some(lower)
        );
        assert_eq!(
            parse_sha256sums(&content, "ClashTrafficStats-v0.6.2-linux-x64.deb"),
            None
        );
        assert_eq!(parse_sha256sums(&content, "missing.exe"), None);
    }

    #[test]
    fn selects_expected_upgrade_asset_for_all_platforms_and_modes() {
        let v = SemVer {
            major: 0,
            minor: 6,
            patch: 2,
        };
        assert_eq!(
            expected_upgrade_asset(v, false, "windows", "x86_64"),
            Some((
                "ClashTrafficStats-v0.6.2-windows-x64-setup.exe".into(),
                UpgradeKind::WindowsInstaller
            ))
        );
        assert_eq!(
            expected_upgrade_asset(v, true, "windows", "x86_64"),
            Some((
                "ClashTrafficStats-v0.6.2-windows-x64-portable.zip".into(),
                UpgradeKind::WindowsPortableZip
            ))
        );
        assert_eq!(
            expected_upgrade_asset(v, false, "macos", "aarch64"),
            Some((
                "ClashTrafficStats-v0.6.2-macos-arm64.dmg".into(),
                UpgradeKind::MacOsDmg
            ))
        );
        assert_eq!(
            expected_upgrade_asset(v, true, "macos", "x86_64"),
            Some((
                "ClashTrafficStats-v0.6.2-macos-x64.dmg".into(),
                UpgradeKind::MacOsDmg
            ))
        );
        assert_eq!(
            expected_upgrade_asset(v, true, "linux", "x86_64"),
            Some((
                "ClashTrafficStats-v0.6.2-linux-x64-portable.tar.gz".into(),
                UpgradeKind::LinuxPortableTarGz
            ))
        );
        assert_eq!(
            expected_upgrade_asset(v, false, "linux", "x86_64"),
            Some((
                "ClashTrafficStats-v0.6.2-linux-x64.deb".into(),
                UpgradeKind::LinuxDeb
            ))
        );
        assert_eq!(expected_upgrade_asset(v, false, "freebsd", "x86_64"), None);
    }

    #[test]
    fn builds_sanitized_diagnostic_info_without_private_data() {
        let diag_portable = build_diagnostic_info("0.1.0", true, "Connected");
        assert!(diag_portable.contains("v0.1.0"));
        assert!(diag_portable.contains("Portable"));
        assert!(diag_portable.contains(std::env::consts::OS));
        assert!(diag_portable.contains(std::env::consts::ARCH));
        assert!(diag_portable.contains("Connected"));

        let diag_installed = build_diagnostic_info("0.1.0", false, "WaitingApi");
        assert!(diag_installed.contains("Installed"));
        assert!(diag_installed.contains("WaitingApi"));

        for text in [&diag_portable, &diag_installed] {
            assert!(!text.contains(":\\"));
            assert!(!text.contains("Users"));
            assert!(!text.contains("traffic.db"));
            assert!(!text.contains("127.0.0.1"));
            assert!(!text.contains("secret"));
        }
    }

    #[test]
    #[ignore = "live network test against published GitHub Release"]
    fn live_github_release_download_and_sha256_verify() {
        let outcome = check_latest_release("0.6.1").expect("check_latest_release failed");
        let UpdateOutcome::UpdateAvailable(info) = outcome else {
            panic!("expected UpdateAvailable for 0.6.1, got {outcome:?}");
        };
        assert!(
            info.version
                >= SemVer {
                    major: 0,
                    minor: 6,
                    patch: 2
                },
            "expected >= 0.6.2, got {}",
            info.version
        );

        let mut downloaded_events = 0usize;
        let mut saw_verifying = false;
        let mut last_total = 0u64;
        let (final_path, kind) =
            download_and_verify_asset(&info, "0.6.1", false, &mut |progress| match progress {
                UpgradeProgress::Downloading { total, .. } => {
                    downloaded_events += 1;
                    last_total = total;
                }
                UpgradeProgress::Verifying => saw_verifying = true,
                UpgradeProgress::Installing => {}
            })
            .expect("download_and_verify_asset failed");

        assert!(downloaded_events > 0, "expected download progress events");
        assert!(saw_verifying, "expected Verifying progress event");
        assert!(final_path.exists(), "expected verified package on disk");
        let meta = fs::metadata(&final_path).expect("stat verified package");
        println!(
            "live verified: tag={} kind={kind:?} file={} bytes={} content_total={} events={downloaded_events}",
            info.tag,
            final_path.file_name().unwrap_or_default().to_string_lossy(),
            meta.len(),
            last_total
        );
        let _ = fs::remove_file(&final_path);
    }
}
