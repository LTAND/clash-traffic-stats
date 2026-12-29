use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;

use crate::config::ClashApiConfig;
use super::tracker::ConnectionsPayload;

const HTTP_TIMEOUT: Duration = Duration::from_secs(3);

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

pub struct HttpKeepAliveClient {
    conn: Option<(ControllerTarget, BufReader<ControllerStream>)>,
}

impl HttpKeepAliveClient {
    pub fn new() -> Self {
        Self { conn: None }
    }

    pub fn close(&mut self) {
        self.conn = None;
    }

    fn connect_tcp(host: &str, port: u16) -> Result<BufReader<ControllerStream>, FetchError> {
        let addrs: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|e| FetchError::AddressResolve(e.to_string()))?
            .collect();
        let mut last_err = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, HTTP_TIMEOUT) {
                Ok(stream) => {
                    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
                    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
                    let _ = stream.set_nodelay(true);
                    return Ok(BufReader::new(ControllerStream::Tcp(stream)));
                }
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
        Ok(BufReader::new(ControllerStream::Unix(stream)))
    }

    pub fn fetch_connections(
        &mut self,
        cfg: &ClashApiConfig,
    ) -> Result<ConnectionsPayload, FetchError> {
        if !cfg.allowed_loopback {
            self.close();
            return Err(FetchError::SecurityBlocked(cfg.display_addr()));
        }

        #[cfg(unix)]
        let target = if let Some(sock) = &cfg.unix_socket {
            ControllerTarget::Unix(sock.clone())
        } else {
            ControllerTarget::Tcp(cfg.host.clone(), cfg.port)
        };
        #[cfg(not(unix))]
        let target = ControllerTarget::Tcp(cfg.host.clone(), cfg.port);

        let need_new = !matches!(self.conn.as_ref(), Some((cur, _)) if cur == &target);
        if need_new {
            let reader = match &target {
                ControllerTarget::Tcp(host, port) => Self::connect_tcp(host, *port)?,
                #[cfg(unix)]
                ControllerTarget::Unix(path) => Self::connect_unix(path)?,
            };
            self.conn = Some((target, reader));
        }

        let mut req = format!(
            "GET /connections HTTP/1.1\r\nHost: {}\r\nConnection: keep-alive\r\n",
            cfg.host_header()
        );
        if !cfg.secret.is_empty() {
            req.push_str(&format!("Authorization: Bearer {}\r\n", cfg.secret));
        }
        req.push_str("\r\n");

        let reader = &mut self.conn.as_mut().unwrap().1;
        if let Err(e) = reader
            .get_mut()
            .write_all(req.as_bytes())
            .and_then(|_| reader.get_mut().flush())
        {
            self.close();
            return Err(FetchError::RequestWrite(e.to_string()));
        }

        let result = read_http_response(reader);
        match result {
            Ok((status, body, keep_alive)) => {
                if !keep_alive {
                    self.close();
                }
                if status == 401 || status == 403 {
                    return Err(FetchError::Unauthorized(status));
                }
                if status != 200 {
                    return Err(FetchError::HttpStatus(status));
                }
                serde_json::from_slice::<ConnectionsPayload>(&body)
                    .map_err(|e| FetchError::JsonParse(e.to_string()))
            }
            Err(e) => {
                self.close();
                Err(e)
            }
        }
    }
}

pub(crate) fn read_http_response<R: BufRead>(
    reader: &mut R,
) -> Result<(u16, Vec<u8>, bool), FetchError> {
    let mut status_line = String::new();
    let n = reader
        .read_line(&mut status_line)
        .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
    if n == 0 {
        return Err(FetchError::ConnectionClosed);
    }
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .ok_or(FetchError::InvalidHttp("missing status code"))?
        .parse()
        .map_err(|_| FetchError::InvalidHttp("invalid status code"))?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut keep_alive = !status_line.starts_with("HTTP/1.0");

    loop {
        let mut line = String::new();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        if bytes == 0 {
            return Err(FetchError::InvalidHttp("truncated headers"));
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, val)) = trimmed.split_once(':') {
            let name_low = name.trim().to_ascii_lowercase();
            let val_trim = val.trim();
            match name_low.as_str() {
                "content-length" => {
                    content_length = val_trim.parse::<usize>().ok();
                }
                "transfer-encoding" => {
                    if val_trim.to_ascii_lowercase().contains("chunked") {
                        chunked = true;
                    }
                }
                "connection" => {
                    let v = val_trim.to_ascii_lowercase();
                    if v.contains("close") {
                        keep_alive = false;
                    } else if v.contains("keep-alive") {
                        keep_alive = true;
                    }
                }
                _ => {}
            }
        }
    }

    let body = if chunked {
        read_chunked_body(reader)?
    } else if let Some(len) = content_length {
        if len > 64 * 1024 * 1024 {
            return Err(FetchError::ResponseTooLarge);
        }
        let mut buf = vec![0u8; len];
        reader
            .read_exact(&mut buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        buf
    } else {
        keep_alive = false;
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        buf
    };

    Ok((status, body, keep_alive))
}

fn read_chunked_body<R: BufRead>(reader: &mut R) -> Result<Vec<u8>, FetchError> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        let n = reader
            .read_line(&mut size_line)
            .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
        if n == 0 {
            return Err(FetchError::InvalidHttp("truncated chunk"));
        }
        let size_hex = size_line
            .trim()
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(size_hex, 16)
            .map_err(|_| FetchError::InvalidHttp("invalid chunk size"))?;
        if chunk_len == 0 {
            loop {
                let mut tail = String::new();
                let r = reader
                    .read_line(&mut tail)
                    .map_err(|e| FetchError::ResponseRead(e.to_string()))?;
                if r == 0 || tail.trim_end_matches(&['\r', '\n'][..]).is_empty() {
                    break;
                }
            }
            break;
        }
        if out.len().saturating_add(chunk_len) > 64 * 1024 * 1024 {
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
    Ok(out)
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
        let cfg = ClashApiConfig {
            host: "192.168.1.99".to_string(),
            port: 9097,
            secret: String::new(),
            allowed_loopback: false,
            raw_controller: "192.168.1.99:9097".to_string(),
            unix_socket: None,
        };
        assert!(matches!(
            client.fetch_connections(&cfg),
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
        assert!(matches!(
            client.fetch_connections(&cfg),
            Err(FetchError::Unauthorized(401))
        ));
        assert!(matches!(
            client.fetch_connections(&cfg),
            Err(FetchError::JsonParse(_))
        ));
        t.join().unwrap();
    }
}
