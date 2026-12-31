use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::{IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::app_catalog::has_builtin_label;
use crate::db::{PendingBatch, TrafficBytes};
use crate::platform::read_app_display_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainKind {
    Proxy,
    Direct,
    Reject,
}

/// Zero-copy `Cow<'a, str>` wrapper whose `Visitor` truly borrows `&'de str` from JSON slices
/// (unlike std's `Deserialize for Cow<str>`, which allocates `String` unless `#[serde(borrow)]` is generated).
struct BorrowedCowStr<'a>(Cow<'a, str>);

impl<'de: 'a, 'a> Deserialize<'de> for BorrowedCowStr<'a> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct CowStrVisitor<'a>(PhantomData<&'a ()>);

        impl<'de: 'a, 'a> Visitor<'de> for CowStrVisitor<'a> {
            type Value = BorrowedCowStr<'a>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedCowStr(Cow::Borrowed(v)))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedCowStr(Cow::Owned(v.to_owned())))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(BorrowedCowStr(Cow::Owned(v)))
            }
        }

        deserializer.deserialize_str(CowStrVisitor(PhantomData))
    }
}

/// Extracts only element `[0]` of `"chains": [...]` while skipping remaining chain hops via `IgnoredAny`,
/// eliminating `Vec<String>` and intermediate hop `String` allocations on every active connection.
#[derive(Debug, Default)]
pub struct FirstChain<'a>(Option<Cow<'a, str>>);

impl<'a> FirstChain<'a> {
    #[inline]
    pub fn as_deref(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for FirstChain<'a> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct FirstChainVisitor<'a>(PhantomData<&'a ()>);

        impl<'de: 'a, 'a> Visitor<'de> for FirstChainVisitor<'a> {
            type Value = FirstChain<'a>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a chains array or null")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let first = seq
                    .next_element::<BorrowedCowStr<'a>>()?
                    .map(|b| b.0);
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(FirstChain(first))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(FirstChain(None))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(FirstChain(None))
            }
        }

        deserializer.deserialize_any(FirstChainVisitor(PhantomData))
    }
}

#[derive(Debug, Deserialize)]
pub struct BorrowedConnectionsPayload<'a> {
    #[serde(default, borrow)]
    pub connections: Option<Vec<BorrowedConnectionItem<'a>>>,
}

#[derive(Debug, Deserialize)]
pub struct BorrowedConnectionItem<'a> {
    #[serde(default, borrow)]
    pub id: Cow<'a, str>,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default, borrow)]
    pub chains: FirstChain<'a>,
    #[serde(default, borrow)]
    pub metadata: BorrowedConnectionMetadata<'a>,
}

#[derive(Debug, Default, Deserialize)]
pub struct BorrowedConnectionMetadata<'a> {
    #[serde(default, borrow)]
    pub process: Cow<'a, str>,
    #[serde(default, borrow, rename = "processPath")]
    pub process_path: Cow<'a, str>,
    #[serde(default, borrow)]
    pub host: Cow<'a, str>,
    #[serde(default, borrow, rename = "destinationIP")]
    pub destination_ip: Cow<'a, str>,
}

#[inline]
pub fn extract_app_name_str<'a>(process: &'a str, process_path: &'a str) -> &'a str {
    let proc_name = process.trim();
    if !proc_name.is_empty() {
        return proc_name;
    }
    let path = process_path.trim();
    if !path.is_empty()
        && let Some(base) = path.rsplit(['/', '\\']).next()
        && !base.is_empty()
    {
        return base;
    }
    "System / Unknown"
}

#[inline]
fn with_extracted_host<R>(raw_host: &str, raw_ip: &str, f: impl FnOnce(&str) -> R) -> R {
    let host = raw_host.trim();
    if !host.is_empty() {
        if host.bytes().all(|b| !b.is_ascii_uppercase()) {
            return f(host);
        }
        if host.len() <= 256 {
            let mut buf = [0u8; 256];
            for (dst, src) in buf[..host.len()].iter_mut().zip(host.bytes()) {
                *dst = src.to_ascii_lowercase();
            }
            if let Ok(low) = std::str::from_utf8(&buf[..host.len()]) {
                return f(low);
            }
        }
        let owned = host.to_ascii_lowercase();
        return f(&owned);
    }
    let ip = raw_ip.trim();
    if !ip.is_empty() {
        return f(ip);
    }
    f("(unknown)")
}

#[inline]
pub fn classify_chain_leaf(first: Option<&str>) -> ChainKind {
    let Some(raw) = first else {
        return ChainKind::Direct;
    };
    let leaf = raw.trim();
    if leaf.len() >= 6 && leaf.as_bytes()[..6].eq_ignore_ascii_case(b"REJECT") {
        ChainKind::Reject
    } else if leaf.eq_ignore_ascii_case("DIRECT")
        || leaf.eq_ignore_ascii_case("COMPATIBLE")
        || leaf.eq_ignore_ascii_case("PASS")
    {
        ChainKind::Direct
    } else {
        ChainKind::Proxy
    }
}

struct SeenConn {
    upload: u64,
    download: u64,
    seen_gen: u64,
}

pub struct TrafficTracker {
    seeded: bool,
    snapshot_gen: u64,
    seen_conns: HashMap<Box<str>, SeenConn>,
    pub pending: PendingBatch,
    checked_apps: HashSet<String>,
}

impl TrafficTracker {
    pub fn new(existing_meta_apps: impl IntoIterator<Item = String>) -> Self {
        Self {
            seeded: false,
            snapshot_gen: 0,
            seen_conns: HashMap::new(),
            pending: PendingBatch::default(),
            checked_apps: existing_meta_apps.into_iter().collect(),
        }
    }

    pub fn reset_stream(&mut self) {
        self.seeded = false;
        self.seen_conns.clear();
    }

    fn maybe_record_meta(&mut self, app: &str, raw_process_path: &str) {
        if app == "System / Unknown" || self.checked_apps.contains(app) {
            return;
        }
        let path = raw_process_path.trim();
        if path.is_empty() {
            return;
        }
        self.checked_apps.insert(app.to_string());
        // Skip disk / PE / Info.plist / .desktop probing when already in the built-in bilingual catalog.
        if has_builtin_label(app) {
            return;
        }
        if let Some(desc) = read_app_display_name(path)
            && !desc.eq_ignore_ascii_case(app)
            && desc.to_lowercase() != app.to_lowercase()
        {
            self.pending.meta.insert(app.to_string(), desc);
        }
    }

    pub fn process_snapshot_bytes(
        &mut self,
        json_bytes: &[u8],
        day: &str,
    ) -> Result<usize, String> {
        let payload = serde_json::from_slice::<BorrowedConnectionsPayload<'_>>(json_bytes)
            .map_err(|e| e.to_string())?;
        Ok(self.process_borrowed_snapshot(&payload, day))
    }

    pub fn process_borrowed_snapshot(
        &mut self,
        payload: &BorrowedConnectionsPayload<'_>,
        day: &str,
    ) -> usize {
        let conns = payload.connections.as_deref().unwrap_or(&[]);
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        let cur_gen = self.snapshot_gen;

        if !self.seeded {
            self.seen_conns.clear();
            self.seen_conns.reserve(conns.len());
            for conn in conns {
                let id = conn.id.as_ref();
                if id.is_empty() {
                    continue;
                }
                self.seen_conns.insert(
                    Box::from(id),
                    SeenConn {
                        upload: conn.upload,
                        download: conn.download,
                        seen_gen: cur_gen,
                    },
                );
                let app =
                    extract_app_name_str(&conn.metadata.process, &conn.metadata.process_path);
                self.maybe_record_meta(app, &conn.metadata.process_path);
            }
            self.seeded = true;
            return conns.len();
        }

        let mut active_unique = 0usize;
        for conn in conns {
            let id = conn.id.as_ref();
            if id.is_empty() {
                continue;
            }

            let (du, dd) = if let Some(prev) = self.seen_conns.get_mut(id) {
                if prev.seen_gen != cur_gen {
                    active_unique += 1;
                }
                let du = conn.upload.saturating_sub(prev.upload);
                let dd = conn.download.saturating_sub(prev.download);
                prev.upload = conn.upload;
                prev.download = conn.download;
                prev.seen_gen = cur_gen;
                // Fast-path idle keep-alive sockets (~90%+ of active connections) with zero string work.
                if du == 0 && dd == 0 {
                    continue;
                }
                (du, dd)
            } else {
                active_unique += 1;
                self.seen_conns.insert(
                    Box::from(id),
                    SeenConn {
                        upload: conn.upload,
                        download: conn.download,
                        seen_gen: cur_gen,
                    },
                );
                let app =
                    extract_app_name_str(&conn.metadata.process, &conn.metadata.process_path);
                self.maybe_record_meta(app, &conn.metadata.process_path);
                if conn.upload == 0 && conn.download == 0 {
                    continue;
                }
                (conn.upload, conn.download)
            };

            let kind = classify_chain_leaf(conn.chains.as_deref());
            if kind == ChainKind::Reject {
                continue;
            }

            let delta = match kind {
                ChainKind::Direct => TrafficBytes {
                    proxy_up: 0,
                    proxy_down: 0,
                    direct_up: du,
                    direct_down: dd,
                },
                ChainKind::Proxy => TrafficBytes {
                    proxy_up: du,
                    proxy_down: dd,
                    direct_up: 0,
                    direct_down: 0,
                },
                ChainKind::Reject => unreachable!(),
            };

            let app = extract_app_name_str(&conn.metadata.process, &conn.metadata.process_path);
            with_extracted_host(&conn.metadata.host, &conn.metadata.destination_ip, |host| {
                self.pending.record_connection_delta(day, app, host, delta);
            });
        }

        // Lazily sweep closed connections to avoid rebuilding or rehashing `seen_conns` every 2s.
        if self.seen_conns.len() > active_unique.saturating_add(64)
            || ((cur_gen & 15 == 0) && self.seen_conns.len() > active_unique)
        {
            self.seen_conns.retain(|_, v| v.seen_gen == cur_gen);
        }

        conns.len()
    }

    #[inline]
    pub fn pending_today_totals(&self, today: &str) -> TrafficBytes {
        self.pending.day_totals(today)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_deltas_without_double_counting_and_skips_reject() {
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let p1 = br#"{"connections":[
            {"id":"a","upload":100,"download":500,"chains":["JP","Auto","Proxy"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
            {"id":"b","upload":50,"download":50,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}}
        ]}"#;
        tracker.process_snapshot_bytes(p1, "2026-05-13").unwrap();
        assert!(
            tracker.pending.is_empty(),
            "initial seed must not count prior bytes"
        );

        let p2 = br#"{"connections":[
            {"id":"a","upload":180,"download":400,"chains":["JP","Auto","Proxy"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
            {"id":"b","upload":80,"download":90,"chains":["COMPATIBLE"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}},
            {"id":"r","upload":999,"download":999,"chains":["REJECT-DROP"],"metadata":{"process":"ad.exe","host":"tracker.test"}}
        ]}"#;
        tracker.process_snapshot_bytes(p2, "2026-05-13").unwrap();

        let chrome = tracker.pending.get_app("2026-05-13", "chrome.exe").unwrap();
        assert_eq!(chrome.proxy_up, 80);
        assert_eq!(chrome.proxy_down, 0);

        let wx = tracker.pending.get_app("2026-05-13", "Weixin.exe").unwrap();
        assert_eq!(wx.direct_up, 30);
        assert_eq!(wx.direct_down, 40);

        let pending_sum = tracker.pending_today_totals("2026-05-13");
        assert_eq!(pending_sum.proxy_up, 80);
        assert_eq!(pending_sum.direct_up, 30);
        assert_eq!(pending_sum.direct_down, 40);

        assert!(tracker.pending.get_app("2026-05-13", "ad.exe").is_none());
    }

    #[test]
    fn extracts_app_names_and_handles_escaped_windows_paths_and_sweeps_churn() {
        assert_eq!(
            extract_app_name_str("", r"C:\Apps\Demo\demo.exe"),
            "demo.exe"
        );
        assert_eq!(
            extract_app_name_str("", "/Applications/Demo.app/Contents/MacOS/demo-bin"),
            "demo-bin"
        );
        assert_eq!(extract_app_name_str("", ""), "System / Unknown");

        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        // Seed with escaped backslash path and null connections check
        tracker
            .process_snapshot_bytes(br#"{"connections":null}"#, "2026-05-13")
            .unwrap();
        let snap = br#"{"connections":[
            {"id":"w1","upload":10,"download":20,"chains":["Proxy"],"metadata":{"process":"","processPath":"C:\\Program Files\\Custom\\tool.exe","destinationIP":"1.1.1.1"}}
        ]}"#;
        tracker.process_snapshot_bytes(snap, "2026-05-13").unwrap();
        let tool = tracker.pending.get_app("2026-05-13", "tool.exe").unwrap();
        assert_eq!(tool.proxy_up, 10);
        assert_eq!(tool.proxy_down, 20);

        // Advance 16 empty ticks to trigger lazy compaction of closed connection IDs
        for _ in 0..16 {
            tracker
                .process_snapshot_bytes(br#"{"connections":[]}"#, "2026-05-13")
                .unwrap();
        }
        assert_eq!(tracker.seen_conns.len(), 0);
    }
}
