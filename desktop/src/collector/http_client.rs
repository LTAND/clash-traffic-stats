use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;

use crate::config::ClashApiConfig;

use super::tracker::TrafficTracker;

const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
const READER_CAPACITY: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;
const RETAINED_BODY_CAP: usize = 4 * 1024 * 1024;
const SHRINK_TARGET_CAP: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    SecurityBlocked(String),
    Unauthorized(u16),
    HttpStatus(u16),
    AddressResolve(String),
    ConnectFailed(String),
    #[cfg(unix)]
    UnixSocketConnect { path: String, err: String },
    RequestWrite(String),
    ResponseRead(String),
    ConnectionClosed,
    InvalidHttp(&'static str),
    ResponseTooLarge,
    JsonParse(String),
}

enum ControllerStream {
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
}

impl std::io::Read for ControllerStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.read(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
    }
}

impl Write for ControllerStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.write(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Tcp(s) => s.flush(),
            #[cfg(unix)]
            Self::Unix(s) => s.flush(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ControllerTarget {
    Tcp(String, u16),
    #[cfg(unix)]
    Unix(PathBuf),
}

/// Persistent HTTP/1.1 keep-alive client with reusable request, header-line, and body byte buffers.
pub struct HttpKeepAliveClient {
    conn: Option<(ControllerTarget, BufReader<ControllerStream>)>,
    cached_req_key: Option<(String, String)>,
    req_buf: Vec<u8>,
    line_buf: Vec<u8>,
    body_buf: Vec<u8>,
}

impl Default for HttpKeepAliveClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpKeepAliveClient {
    pub fn new() -> Self {
        Self {
            conn: None,
            cached_req_key: None,
            req_buf: Vec::with_capacity(256),
            line_buf: Vec::with_capacity(256),
            body_buf: Vec::with_capacity(64 * 1024),
        }
    }

    pub fn close(&mut self) {
        self.conn = None;
    }

    fn configure_tcp(stream: TcpStream) -> BufReader<ControllerStream> {
        let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
        let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
        let _ = stream.set_nodelay(true);
        BufReader::with_capacity(READER_CAPACITY, ControllerStream::Tcp(stream))
    }

    fn connect_tcp(host: &str, port: u16) -> Result<BufReader<ControllerStream>, FetchError> {
        // Fast-path IP literals (127.0.0.1 / ::1) without invoking OS DNS resolver getaddrinfo.
        if let Ok(ip) = host.parse::<IpAddr>() {
            let addr = SocketAddr::new(ip, port);
            return TcpStream::connect_timeout(&addr, HTTP_TIMEOUT)
                .map(Self::configure_tcp)
                .map_err(|e| FetchError::ConnectFailed(e.to_string()));
        }

        let addrs: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|e| FetchError::AddressResolve(e.to_string()))?
            .collect();
        let mut last_err = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, HTTP_TIMEOUT) {
                Ok(stream) => return Ok(Self::configure_tcp(stream)),
                Err(e) => last_err = Some(e),
            }
        }
        Err(FetchError::ConnectFailed(
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "no address".to_string()),
        ))
    }

    #[cfg(unix)]
    fn connect_unix(path: &std::path::Path) -> Result<BufReader<ControllerStream>, FetchError> {
        let stream = std::os::unix::net::UnixStream::connect(path).map_err(|e| {
            FetchError::UnixSocketConnect {
                path: path.display().to_string(),
                err: e.to_string(),
            }
        })?;
        let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
        let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
        Ok(BufReader::with_capacity(
            READER_CAPACITY,
            ControllerStream::Unix(stream),
        ))
    }

    fn ensure_request_bytes(&mut self, cfg: &ClashApiConfig) {
        let host_hdr = cfg.host_header();
        let up_to_date = matches!(
            self.cached_req_key.as_ref(),
            Some((h, s)) if h == &host_hdr && s == &cfg.secret
        );
        if up_to_date {
            return;
        }
        self.req_buf.clear();
        self.req_buf.extend_from_slice(b"GET /connections HTTP/1.1\r\nHost: ");
        self.req_buf.extend_from_slice(host_hdr.as_bytes());
        self.req_buf.extend_from_slice(b"\r\nConnection: keep-alive\r\n");
        if !cfg.secret.is_empty() {
            self.req_buf.extend_from_slice(b"Authorization: Bearer ");
            self.req_buf.extend_from_slice(cfg.secret.as_bytes());
            self.req_buf.extend_from_slice(b"\r\n");
        }
        self.req_buf.extend_from_slice(b"\r\n");
        self.cached_req_key = Some((host_hdr, cfg.secret.clone()));
    }

    fn matches_target(&self, cfg: &ClashApiConfig) -> bool {
        let Some((cur, _)) = self.conn.as_ref() else {
            return false;
        };
        #[cfg(unix)]
        if let Some(sock) = &cfg.unix_socket {
            return matches!(cur, ControllerTarget::Unix(p) if p == sock);
        }
        matches!(cur, ControllerTarget::Tcp(h, p) if h == &cfg.host && *p == cfg.port)
    }

    /// Fetches `/connections` into the client's reusable byte buffer without per-poll body allocation.
    pub fn fetch_connections_bytes(
        &mut self,
        cfg: &ClashApiConfig,
    ) -> Result<&[u8], FetchError> {
        if !cfg.allowed_loopback {
            self.close();
            return Err(FetchError::SecurityBlocked(cfg.display_addr()));
        }

        if !self.matches_target(cfg) {
            #[cfg(unix)]
            let (target, reader) = if let Some(sock) = &cfg.unix_socket {
                (ControllerTarget::Unix(sock.clone()), Self::connect_unix(sock)?)
            } else {
                (
                    ControllerTarget::Tcp(cfg.host.clone(), cfg.port),
                    Self::connect_tcp(&cfg.host, cfg.port)?,
                )
            };
            #[cfg(not(unix))]
            let (target, reader) = (
                ControllerTarget::Tcp(cfg.host.clone(), cfg.port),
                Self::connect_tcp(&cfg.host, cfg.port)?,
            );
            self.conn = Some((target, reader));
        }

        self.ensure_request_bytes(cfg);

        {
            let reader = &mut self.conn.as_mut().expect("connected").1;
            if let Err(e) = reader
                .get_mut()
                .write_all(&self.req_buf)
                .and_then(|_| reader.get_mut().flush())
            {
                self.close();
                return Err(FetchError::RequestWrite(e.to_string()));
            }
        }

        if self.body_buf.capacity() > RETAINED_BODY_CAP {
            self.body_buf.clear();
            self.body_buf.shrink_to(SHRINK_TARGET_CAP);
        }

        let read_res = {
            let reader = &mut self.conn.as_mut().expect("connected").1;
            read_http_response_into(reader, &mut self.line_buf, &mut self.body_buf)
        };

        match read_res {
            Ok((status, keep_alive)) => {
                if !keep_alive {
                    self.close();
                }
                if status == 401 || status == 403 {
                    return Err(FetchError::Unauthorized(status));
                }
                if status != 200 {
                    return Err(FetchError::HttpStatus(status));
                }
                Ok(&self.body_buf)
            }
            Err(e) => {
                self.close();
                Err(e)
            }
        }
    }

    /// End-to-end zero-copy poll + borrowed JSON snapshot ingestion into `TrafficTracker`.
    pub fn fetch_and_track(
        &mut self,
        cfg: &ClashApiConfig,
        tracker: &mut TrafficTracker,
        day: &str,
    ) -> Result<usize, FetchError> {
        let body = self.fetch_connections_bytes(cfg)?;
        tracker
            .process_snapshot_bytes(body, day)
            .map_err(FetchError::JsonParse)
    }
}

#[inline]
fn strip_crlf(line: &[u8]) -> &[u8] {
    let without_lf = line.strip_suffix(b"\n").unwrap_or(line);
    without_lf.strip_suffix(b"\r").unwrap_or(without_lf)
}

#[inline]
fn contains_ascii_case_insensitive(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    haystack
        .windows(needle_lower.len())
        .any(|w| w.eq_ignore_ascii_case(needle_lower))
}

fn parse_ascii_usize(bytes: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(bytes.trim_ascii()).ok()?;
    s.parse::<usize>().ok()
}

fn parse_ascii_hex_usize(bytes: &[u8]) -> Option<usize> {
    let s = std::str::from_utf8(bytes.trim_ascii()).ok()?;
    usize::from_str_radix(s, 16).ok()
}

pub(crate) fn read_http_response_into<R: BufRead>(
    reader: &mut R,
    line_buf: &mut Vec<u8>,
    body_buf: &mut Vec<u8>,
) -> Result<(u16, bool), FetchError> {
    line_buf.clear();
    let n = reader
        .read_until(b'\n', line_buf)
        .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
    if n == 0 {
        return Err(FetchError::ConnectionClosed);
    }

    let status_raw = strip_crlf(line_buf).trim_ascii();
    let mut parts = status_raw.split(|b| b.is_ascii_whitespace()).filter(|p| !p.is_empty());
    let proto = parts
        .next()
        .ok_or(FetchError::InvalidHttp("missing HTTP version"))?;
    let status_tok = parts
        .next()
        .ok_or(FetchError::InvalidHttp("missing status code"))?;
    let status: u16 = std::str::from_utf8(status_tok)
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or(FetchError::InvalidHttp("invalid status code"))?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut keep_alive = !proto.starts_with(b"HTTP/1.0");

    loop {
        line_buf.clear();
        let bytes = reader
            .read_until(b'\n', line_buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        if bytes == 0 {
            return Err(FetchError::InvalidHttp("truncated headers"));
        }
        let trimmed = strip_crlf(line_buf);
        if trimmed.is_empty() {
            break;
        }
        if let Some(colon_pos) = trimmed.iter().position(|&b| b == b':') {
            let name = trimmed[..colon_pos].trim_ascii();
            let val = trimmed[colon_pos + 1..].trim_ascii();
            if name.eq_ignore_ascii_case(b"content-length") {
                content_length = parse_ascii_usize(val);
            } else if name.eq_ignore_ascii_case(b"transfer-encoding") {
                chunked |= contains_ascii_case_insensitive(val, b"chunked");
            } else if name.eq_ignore_ascii_case(b"connection") {
                if contains_ascii_case_insensitive(val, b"close") {
                    keep_alive = false;
                } else if contains_ascii_case_insensitive(val, b"keep-alive") {
                    keep_alive = true;
                }
            }
        }
    }

    body_buf.clear();
    if chunked {
        read_chunked_body_into(reader, line_buf, body_buf)?;
    } else if let Some(len) = content_length {
        if len > MAX_BODY_BYTES {
            return Err(FetchError::ResponseTooLarge);
        }
        body_buf.resize(len, 0);
        reader
            .read_exact(body_buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
    } else {
        keep_alive = false;
        reader
            .read_to_end(body_buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        if body_buf.len() > MAX_BODY_BYTES {
            body_buf.clear();
            return Err(FetchError::ResponseTooLarge);
        }
    }

    Ok((status, keep_alive))
}

fn read_chunked_body_into<R: BufRead>(
    reader: &mut R,
    line_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
) -> Result<(), FetchError> {
    loop {
        line_buf.clear();
        let n = reader
            .read_until(b'\n', line_buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        if n == 0 {
            return Err(FetchError::InvalidHttp("truncated chunk"));
        }
        let raw = strip_crlf(line_buf).trim_ascii();
        let hex_part = raw.split(|&b| b == b';').next().unwrap_or(raw).trim_ascii();
        let chunk_len = parse_ascii_hex_usize(hex_part)
            .ok_or(FetchError::InvalidHttp("invalid chunk size"))?;
        if chunk_len == 0 {
            loop {
                line_buf.clear();
                let r = reader
                    .read_until(b'\n', line_buf)
                    .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
                if r == 0 || strip_crlf(line_buf).is_empty() {
                    break;
                }
            }
            break;
        }
        if out.len().saturating_add(chunk_len) > MAX_BODY_BYTES {
            out.clear();
            return Err(FetchError::ResponseTooLarge);
        }
        let start = out.len();
        out.resize(start + chunk_len, 0);
        reader
            .read_exact(&mut out[start..])
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        let mut crlf = [0u8; 2];
        let _ = reader.read_exact(&mut crlf);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn read_http_response<R: BufRead>(
    reader: &mut R,
) -> Result<(u16, Vec<u8>, bool), FetchError> {
    let mut line_buf = Vec::new();
    let mut body_buf = Vec::new();
    let (status, keep_alive) = read_http_response_into(reader, &mut line_buf, &mut body_buf)?;
    Ok((status, body_buf, keep_alive))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_content_length_and_chunked_responses() {
        let fixed =
            "HTTP/1.1 200 OK\r\nContent-Length: 18\r\nConnection: keep-alive\r\n\r\n{\"connections\":[]}";
        let (st, body, ka) = read_http_response(&mut Cursor::new(fixed.as_bytes())).unwrap();
        assert_eq!(st, 200);
        assert!(ka);
        assert_eq!(body, br#"{"connections":[]}"#);

        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7\r\n{\"conne\r\nb\r\nctions\":[]}\r\n0\r\n\r\n";
        let (st2, body2, ka2) = read_http_response(&mut Cursor::new(&chunked[..])).unwrap();
        assert_eq!(st2, 200);
        assert!(ka2);
        assert_eq!(body2, br#"{"connections":[]}"#);
    }

    #[test]
    fn blocks_non_loopback_before_connecting() {
        let mut client = HttpKeepAliveClient::new();
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let cfg = ClashApiConfig {
            host: "192.168.1.99".to_string(),
            port: 9097,
            secret: String::new(),
            allowed_loopback: false,
            raw_controller: "192.168.1.99:9097".to_string(),
            unix_socket: None,
        };
        assert!(matches!(
            client.fetch_and_track(&cfg, &mut tracker, "2026-12-30"),
            Err(FetchError::SecurityBlocked(_))
        ));
    }

    #[test]
    fn reports_http_401_and_malformed_json_explicitly() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = thread::spawn(move || {
            for resp in [
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot-json!",
            ] {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                s.write_all(resp.as_bytes()).unwrap();
            }
        });

        let cfg = ClashApiConfig {
            host: "127.0.0.1".to_string(),
            port,
            secret: "wrong".to_string(),
            allowed_loopback: true,
            raw_controller: format!("127.0.0.1:{port}"),
            unix_socket: None,
        };
        let mut client = HttpKeepAliveClient::new();
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        assert!(matches!(
            client.fetch_and_track(&cfg, &mut tracker, "2026-12-30"),
            Err(FetchError::Unauthorized(401))
        ));
        assert!(matches!(
            client.fetch_and_track(&cfg, &mut tracker, "2026-12-30"),
            Err(FetchError::JsonParse(_))
        ));
        t.join().unwrap();
    }
}
