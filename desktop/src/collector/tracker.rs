use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::db::{PendingBatch, TrafficBytes};
use crate::platform::read_app_display_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainKind {
    Proxy,
    Direct,
    Reject,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionsPayload {
    #[serde(default)]
    pub connections: Option<Vec<ConnectionItem>>,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub chains: Vec<String>,
    #[serde(default)]
    pub metadata: ConnectionMetadata,
}

#[derive(Debug, Default, Deserialize)]
pub struct ConnectionMetadata {
    #[serde(default)]
    pub process: String,
    #[serde(default, rename = "processPath")]
    pub process_path: String,
    #[serde(default)]
    pub host: String,
    #[serde(default, rename = "destinationIP")]
    pub destination_ip: String,
}

pub fn extract_app_name(meta: &ConnectionMetadata) -> String {
    let proc_name = meta.process.trim();
    if !proc_name.is_empty() {
        return proc_name.to_string();
    }
    let path = meta.process_path.trim();
    if !path.is_empty()
        && let Some(base) = path.rsplit(['/', '\\']).next()
        && !base.is_empty()
    {
        return base.to_string();
    }
    "System / Unknown".to_string()
}

pub fn extract_host(meta: &ConnectionMetadata) -> String {
    let host = meta.host.trim().to_ascii_lowercase();
    if !host.is_empty() {
        return host;
    }
    let ip = meta.destination_ip.trim();
    if !ip.is_empty() {
        return ip.to_string();
    }
    "(unknown)".to_string()
}

pub fn classify_chain(chains: &[String]) -> ChainKind {
    let Some(first) = chains.first() else {
        return ChainKind::Direct;
    };
    let leaf = first.trim().to_ascii_uppercase();
    if leaf.starts_with("REJECT") {
        ChainKind::Reject
    } else if matches!(leaf.as_str(), "DIRECT" | "COMPATIBLE" | "PASS") {
        ChainKind::Direct
    } else {
        ChainKind::Proxy
    }
}

pub struct TrafficTracker {
    seeded: bool,
    seen_conns: HashMap<String, (u64, u64)>,
    pub pending: PendingBatch,
    checked_apps: HashSet<String>,
}

impl TrafficTracker {
    pub fn new(existing_meta_apps: impl IntoIterator<Item = String>) -> Self {
        Self {
            seeded: false,
            seen_conns: HashMap::new(),
            pending: PendingBatch::default(),
            checked_apps: existing_meta_apps.into_iter().collect(),
        }
    }

    pub fn reset_stream(&mut self) {
        self.seeded = false;
        self.seen_conns.clear();
    }

    fn maybe_record_meta(&mut self, app: &str, meta: &ConnectionMetadata) {
        if app == "System / Unknown" || self.checked_apps.contains(app) {
            return;
        }
        let path = meta.process_path.trim();
        if path.is_empty() {
            return;
        }
        self.checked_apps.insert(app.to_string());
        if let Some(desc) = read_app_display_name(path)
            && desc.to_lowercase() != app.to_lowercase()
        {
            self.pending.meta.insert(app.to_string(), desc);
        }
    }

    pub fn process_snapshot(&mut self, payload: &ConnectionsPayload, day: &str) -> usize {
        let conns = payload.connections.as_deref().unwrap_or(&[]);
        let mut next_seen: HashMap<String, (u64, u64)> = HashMap::with_capacity(conns.len());

        if !self.seeded {
            for conn in conns {
                if conn.id.is_empty() {
                    continue;
                }
                next_seen.insert(conn.id.clone(), (conn.upload, conn.download));
                let app = extract_app_name(&conn.metadata);
                self.maybe_record_meta(&app, &conn.metadata);
            }
            self.seen_conns = next_seen;
            self.seeded = true;
            return conns.len();
        }

        for conn in conns {
            if conn.id.is_empty() {
                continue;
            }
            let (du, dd) = match self.seen_conns.get(&conn.id) {
                None => (conn.upload, conn.download),
                Some(&(prev_u, prev_d)) => (
                    conn.upload.saturating_sub(prev_u),
                    conn.download.saturating_sub(prev_d),
                ),
            };
            next_seen.insert(conn.id.clone(), (conn.upload, conn.download));

            let app = extract_app_name(&conn.metadata);
            self.maybe_record_meta(&app, &conn.metadata);

            if du == 0 && dd == 0 {
                continue;
            }

            let kind = classify_chain(&conn.chains);
            if kind == ChainKind::Reject {
                continue;
            }

            let host = extract_host(&conn.metadata);
            let app_entry = self
                .pending
                .apps
                .entry((day.to_string(), app.clone()))
                .or_default();
            let dom_entry = self
                .pending
                .domains
                .entry((day.to_string(), app, host))
                .or_default();

            match kind {
                ChainKind::Direct => {
                    app_entry.direct_up = app_entry.direct_up.saturating_add(du);
                    app_entry.direct_down = app_entry.direct_down.saturating_add(dd);
                    dom_entry.direct_up = dom_entry.direct_up.saturating_add(du);
                    dom_entry.direct_down = dom_entry.direct_down.saturating_add(dd);
                }
                ChainKind::Proxy => {
                    app_entry.proxy_up = app_entry.proxy_up.saturating_add(du);
                    app_entry.proxy_down = app_entry.proxy_down.saturating_add(dd);
                    dom_entry.proxy_up = dom_entry.proxy_up.saturating_add(du);
                    dom_entry.proxy_down = dom_entry.proxy_down.saturating_add(dd);
                }
                ChainKind::Reject => {}
            }
        }

        self.seen_conns = next_seen;
        conns.len()
    }

    pub fn pending_today_totals(&self, today: &str) -> TrafficBytes {
        let mut total = TrafficBytes::default();
        for ((day, _), tb) in &self.pending.apps {
            if day == today {
                total.add_assign(tb);
            }
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_deltas_without_double_counting_and_skips_reject() {
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let p1: ConnectionsPayload = serde_json::from_str(
            r#"{"connections":[
                {"id":"a","upload":100,"download":500,"chains":["JP"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
                {"id":"b","upload":50,"download":50,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}}
            ]}"#,
        )
        .unwrap();
        tracker.process_snapshot(&p1, "2026-05-13");
        assert!(tracker.pending.is_empty(), "initial seed must not count prior bytes");

        let p2: ConnectionsPayload = serde_json::from_str(
            r#"{"connections":[
                {"id":"a","upload":180,"download":400,"chains":["JP"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
                {"id":"b","upload":80,"download":90,"chains":["COMPATIBLE"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}},
                {"id":"r","upload":999,"download":999,"chains":["REJECT-DROP"],"metadata":{"process":"ad.exe","host":"tracker.test"}}
            ]}"#,
        )
        .unwrap();
        tracker.process_snapshot(&p2, "2026-05-13");

        let chrome = tracker
            .pending
            .apps
            .get(&("2026-05-13".into(), "chrome.exe".into()))
            .unwrap();
        assert_eq!(chrome.proxy_up, 80);
        assert_eq!(chrome.proxy_down, 0);

        let wx = tracker
            .pending
            .apps
            .get(&("2026-05-13".into(), "Weixin.exe".into()))
            .unwrap();
        assert_eq!(wx.direct_up, 30);
        assert_eq!(wx.direct_down, 40);

        let pending_sum = tracker.pending_today_totals("2026-05-13");
        assert_eq!(pending_sum.proxy_up, 80);
        assert_eq!(pending_sum.direct_up, 30);
        assert_eq!(pending_sum.direct_down, 40);

        assert!(
            !tracker
                .pending
                .apps
                .contains_key(&("2026-05-13".into(), "ad.exe".into()))
        );
    }

    #[test]
    fn extracts_app_names_across_windows_and_unix_paths() {
        let win = ConnectionMetadata {
            process: String::new(),
            process_path: r"C:\Apps\Demo\demo.exe".to_string(),
            ..Default::default()
        };
        assert_eq!(extract_app_name(&win), "demo.exe");

        let unix = ConnectionMetadata {
            process: String::new(),
            process_path: "/Applications/Demo.app/Contents/MacOS/demo-bin".to_string(),
            ..Default::default()
        };
        assert_eq!(extract_app_name(&unix), "demo-bin");
    }
}
