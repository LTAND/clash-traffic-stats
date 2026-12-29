use std::fmt;

use serde::Deserialize;

pub const REPO_WEB_PREFIX: &str = "https://github.com/LTAND/clash-traffic-stats/";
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
pub struct ReleaseInfo {
    pub version: SemVer,
    pub tag: String,
    pub html_url: String,
    pub published_at: String,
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
    Failed(String),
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

    let path_only = suffix
        .split(['?', '#'])
        .next()
        .unwrap_or(suffix);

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

    if latest > current {
        Ok(UpdateOutcome::UpdateAvailable(ReleaseInfo {
            version: latest,
            tag: resp.tag_name,
            html_url: resp.html_url,
            published_at: resp.published_at,
        }))
    } else {
        Ok(UpdateOutcome::UpToDate { current, latest })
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
    use std::time::Duration;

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
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn last_win32_error() -> UpdateError {
    // SAFETY: GetLastError has no preconditions.
    let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
    UpdateError::Network(err)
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

    let ua = to_wide(&format!("clash-traffic-stats/{current_version}"));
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

    let host = to_wide(API_HOST);
    // SAFETY: session.0 is valid and host is NUL-terminated UTF-16.
    let connect_raw =
        unsafe { WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0) };
    if connect_raw.is_null() {
        return Err(last_win32_error());
    }
    let connect = WinHttpHandle(connect_raw);

    let verb = to_wide("GET");
    let path = to_wide(API_LATEST_RELEASE_PATH);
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
        to_wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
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
                assert_eq!(info.version, SemVer { major: 0, minor: 2, patch: 0 });
                assert_eq!(info.tag, "v0.2.0");
                assert_eq!(
                    info.html_url,
                    "https://github.com/LTAND/clash-traffic-stats/releases/tag/v0.2.0"
                );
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
                current: SemVer { major: 0, minor: 1, patch: 0 },
                latest: SemVer { major: 0, minor: 1, patch: 0 },
            }
        );

        assert_eq!(
            parse_latest_release_json(same_json, "0.2.0").unwrap(),
            UpdateOutcome::UpToDate {
                current: SemVer { major: 0, minor: 2, patch: 0 },
                latest: SemVer { major: 0, minor: 1, patch: 0 },
            }
        );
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
                matches!(validate_github_url(bad_url), Err(UpdateError::DisallowedUrl(_))),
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
}
