use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use jiff::ZonedDateTime;

use crate::config::ClashApiConfig;
use crate::db::{flush_pending, format_date, init_db, query_dashboard, today_local_date, TimeRange};
use crate::i18n::Lang;

use super::http_client::HttpKeepAliveClient;
use super::tracker::TrafficTracker;

/// Headless end-to-end verification against a local ephemeral mock server and temp SQLite DB.
pub fn run_self_test() -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();

    let snap1 = r#"{"connections":[
        {"id":"c1","upload":1000,"download":5000,"chains":["JP-HY2","Proxy"],"metadata":{"process":"chrome.exe","host":"API.Example.com"}},
        {"id":"c2","upload":200,"download":300,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"mmbiz.qpic.cn"}}
    ]}"#;
    let snap2 = r#"{"connections":[
        {"id":"c1","upload":1500,"download":7000,"chains":["JP-HY2","Proxy"],"metadata":{"process":"chrome.exe","host":"API.Example.com"}},
        {"id":"c2","upload":450,"download":900,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"mmbiz.qpic.cn"}},
        {"id":"c3","upload":100,"download":400,"chains":["SG-A","Auto"],"metadata":{"process":"chrome.exe","host":"api.example.com"}},
        {"id":"c4","upload":999,"download":8888,"chains":["REJECT"],"metadata":{"process":"ad.exe","host":"ad.example.com"}},
        {"id":"c5","upload":50,"download":150,"chains":["JP-HY2","Proxy"],"metadata":{"process":"","processPath":"C:\\Apps\\tool.exe","destinationIP":"1.2.3.4"}}
    ]}"#;

    let server_thread = thread::spawn(move || -> Vec<String> {
        let mut auths = Vec::new();
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        for body in [snap1, snap2] {
            let mut line = String::new();
            let mut auth = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 {
                    return auths;
                }
                if line.to_ascii_lowercase().starts_with("authorization:") {
                    auth = line.split_once(':').unwrap().1.trim().to_string();
                }
                if line == "\r\n" || line == "\n" {
                    break;
                }
            }
            auths.push(auth);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
            stream.flush().unwrap();
        }
        auths
    });

    let cfg = ClashApiConfig {
        host: "127.0.0.1".to_string(),
        port,
        secret: "self-test-secret".to_string(),
        allowed_loopback: true,
        raw_controller: format!("127.0.0.1:{port}"),
        unix_socket: None,
    };

    let tmp_db = std::env::temp_dir().join(format!(
        "clash-gpui-selftest-{}-{}.db",
        std::process::id(),
        ZonedDateTime::now().timestamp().as_nanosecond()
    ));

    let result = (|| -> Result<(), String> {
        let mut db = init_db(&tmp_db).map_err(|e| format!("init_db failed: {e}"))?;
        let mut http = HttpKeepAliveClient::new();
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let today = today_local_date();
        let today_iso = format_date(today);

        let p1 = http
            .fetch_connections(&cfg)
            .map_err(|e| format!("fetch 1 failed: {e:?}"))?;
        tracker.process_snapshot(&p1, &today_iso);

        let p2 = http
            .fetch_connections(&cfg)
            .map_err(|e| format!("fetch 2 failed: {e:?}"))?;
        tracker.process_snapshot(&p2, &today_iso);

        flush_pending(&mut db, &mut tracker.pending)
            .map_err(|e| format!("flush failed: {e}"))?;

        let snap = query_dashboard(&db, TimeRange::Today, today, Lang::Zh)
            .map_err(|e| format!("query failed: {e}"))?;

        if snap.kpi.proxy_up != 650 || snap.kpi.proxy_down != 2550 {
            return Err(format!(
                "unexpected proxy bytes: up={} down={}",
                snap.kpi.proxy_up, snap.kpi.proxy_down
            ));
        }
        if snap.kpi.direct_up != 250 || snap.kpi.direct_down != 600 {
            return Err(format!(
                "unexpected direct bytes: up={} down={}",
                snap.kpi.direct_up, snap.kpi.direct_down
            ));
        }
        if snap.domains.iter().any(|d| d.host == "ad.example.com") {
            return Err("REJECT host leaked into SQLite!".to_string());
        }
        if snap.kpi.active_apps != 3 {
            return Err(format!("expected 3 active apps, got {}", snap.kpi.active_apps));
        }
        Ok(())
    })();

    let _ = std::fs::remove_file(&tmp_db);
    let _ = std::fs::remove_file(tmp_db.with_extension("db-wal"));
    let _ = std::fs::remove_file(tmp_db.with_extension("db-shm"));

    let auths = server_thread.join().map_err(|_| "mock server panicked".to_string())?;
    if auths != vec!["Bearer self-test-secret", "Bearer self-test-secret"] {
        return Err(format!("unexpected auth headers: {auths:?}"));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_test_end_to_end_passes() {
        run_self_test().unwrap();
    }
}
