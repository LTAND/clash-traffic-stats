use std::cmp::Ordering;
use std::collections::HashSet;

use gpui_kit::{px, size, Pixels, Size};

use crate::db::{DashboardSnapshot, TrafficBytes};

pub const MAIN_ROW_HEIGHT: f32 = 50.0;
pub const SUB_ROW_HEIGHT: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableView {
    #[default]
    App,
    Domain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrafficFilter {
    #[default]
    All,
    ProxyOnly,
    DirectOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    Name,
    #[default]
    Proxy,
    Direct,
    Total,
}

#[derive(Debug, Clone)]
pub enum FlatRow {
    App {
        rank: usize,
        app: String,
        label: String,
        traffic: TrafficBytes,
        domain_count: usize,
        expanded: bool,
    },
    AppDomain {
        host: String,
        traffic: TrafficBytes,
        is_last: bool,
    },
    Domain {
        rank: usize,
        host: String,
        apps_label: String,
        traffic: TrafficBytes,
    },
}

pub fn row_height(row: &FlatRow) -> f32 {
    match row {
        FlatRow::AppDomain { .. } => SUB_ROW_HEIGHT,
        FlatRow::App { .. } | FlatRow::Domain { .. } => MAIN_ROW_HEIGHT,
    }
}

pub fn build_row_sizes(rows: &[FlatRow]) -> Vec<Size<Pixels>> {
    rows.iter()
        .map(|row| size(px(0.), px(row_height(row))))
        .collect()
}

pub fn expand_all_state(rows: &[FlatRow]) -> (usize, bool) {
    let mut expandable_count = 0usize;
    let mut expanded_count = 0usize;
    for row in rows {
        if let FlatRow::App {
            domain_count,
            expanded,
            ..
        } = row
            && *domain_count > 0
        {
            expandable_count += 1;
            if *expanded {
                expanded_count += 1;
            }
        }
    }
    (
        expandable_count,
        expandable_count > 0 && expanded_count == expandable_count,
    )
}

pub fn apply_toggle_expand_all(rows: &[FlatRow], expanded_apps: &mut HashSet<String>) -> bool {
    let (expandable_count, all_expanded) = expand_all_state(rows);
    if expandable_count == 0 {
        return false;
    }
    if all_expanded {
        expanded_apps.clear();
    } else {
        for row in rows {
            if let FlatRow::App {
                app, domain_count, ..
            } = row
                && *domain_count > 0
            {
                expanded_apps.insert(app.clone());
            }
        }
    }
    true
}

fn matches_filter(tb: &TrafficBytes, filter: TrafficFilter) -> bool {
    match filter {
        TrafficFilter::All => true,
        TrafficFilter::ProxyOnly => tb.proxy_total() > 0,
        TrafficFilter::DirectOnly => tb.proxy_total() == 0 && tb.direct_total() > 0,
    }
}

fn cmp_traffic(
    a_name: &str,
    a_tb: &TrafficBytes,
    b_name: &str,
    b_tb: &TrafficBytes,
    key: SortKey,
    desc: bool,
) -> Ordering {
    let ord = match key {
        SortKey::Name => a_name.to_lowercase().cmp(&b_name.to_lowercase()),
        SortKey::Proxy => a_tb
            .proxy_total()
            .cmp(&b_tb.proxy_total())
            .then_with(|| a_tb.total().cmp(&b_tb.total())),
        SortKey::Direct => a_tb
            .direct_total()
            .cmp(&b_tb.direct_total())
            .then_with(|| a_tb.total().cmp(&b_tb.total())),
        SortKey::Total => a_tb
            .total()
            .cmp(&b_tb.total())
            .then_with(|| a_tb.proxy_total().cmp(&b_tb.proxy_total())),
    };
    if desc {
        ord.reverse()
    } else {
        ord
    }
}

pub fn build_flat_rows(
    snapshot: &DashboardSnapshot,
    view: TableView,
    filter: TrafficFilter,
    search_query: &str,
    sort_key: SortKey,
    sort_desc: bool,
    expanded_apps: &HashSet<String>,
) -> Vec<FlatRow> {
    let query = search_query.trim().to_lowercase();
    let mut out = Vec::new();

    match view {
        TableView::App => {
            let mut apps: Vec<_> = snapshot
                .apps
                .iter()
                .filter(|r| matches_filter(&r.traffic, filter))
                .filter(|r| {
                    if query.is_empty() {
                        return true;
                    }
                    r.label.to_lowercase().contains(&query)
                        || r.app.to_lowercase().contains(&query)
                        || r.domains
                            .iter()
                            .any(|d| d.host.to_lowercase().contains(&query))
                })
                .collect();
            apps.sort_by(|a, b| {
                cmp_traffic(&a.label, &a.traffic, &b.label, &b.traffic, sort_key, sort_desc)
            });

            for (idx, row) in apps.into_iter().enumerate() {
                let expanded = !row.domains.is_empty() && expanded_apps.contains(&row.app);
                out.push(FlatRow::App {
                    rank: idx + 1,
                    app: row.app.clone(),
                    label: row.label.clone(),
                    traffic: row.traffic,
                    domain_count: row.domains.len(),
                    expanded,
                });
                if expanded {
                    let count = row.domains.len();
                    for (d_ix, d) in row.domains.iter().enumerate() {
                        out.push(FlatRow::AppDomain {
                            host: d.host.clone(),
                            traffic: d.traffic,
                            is_last: d_ix + 1 == count,
                        });
                    }
                }
            }
        }
        TableView::Domain => {
            let mut doms: Vec<_> = snapshot
                .domains
                .iter()
                .filter(|r| matches_filter(&r.traffic, filter))
                .filter(|r| {
                    if query.is_empty() {
                        return true;
                    }
                    r.host.to_lowercase().contains(&query)
                        || r.apps.iter().any(|a| a.to_lowercase().contains(&query))
                        || r.raw_apps.iter().any(|a| a.to_lowercase().contains(&query))
                })
                .collect();
            doms.sort_by(|a, b| {
                cmp_traffic(&a.host, &a.traffic, &b.host, &b.traffic, sort_key, sort_desc)
            });
            for (idx, row) in doms.into_iter().enumerate() {
                out.push(FlatRow::Domain {
                    rank: idx + 1,
                    host: row.host.clone(),
                    apps_label: row.apps.join(" / "),
                    traffic: row.traffic,
                });
            }
        }
    }

    out
}

pub fn compute_column_widths(avail_w: f32) -> [f32; 7] {
    let w = avail_w.max(820.0);
    let extra = (w - 820.0).max(0.0);
    let c0 = 44.0;
    let c2 = (110.0 + extra * 0.12).min(210.0);
    let c3 = (110.0 + extra * 0.12).min(210.0);
    let c4 = (84.0 + extra * 0.08).min(165.0);
    let c5 = (116.0 + extra * 0.12).min(220.0);
    let c6 = (156.0 + extra * 0.06).min(210.0);
    let c1 = (w - (c0 + c2 + c3 + c4 + c5 + c6)).max(200.0);
    [c0, c1, c2, c3, c4, c5, c6]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::db::{AppRow, DomainRow, GlobalDomainRow, KpiSummary};

    fn sample_snapshot() -> DashboardSnapshot {
        let proxy_tb = TrafficBytes {
            proxy_up: 10,
            proxy_down: 90,
            direct_up: 0,
            direct_down: 0,
        };
        let direct_tb = TrafficBytes {
            proxy_up: 0,
            proxy_down: 0,
            direct_up: 5,
            direct_down: 45,
        };
        DashboardSnapshot {
            start_day: "2026-12-27".into(),
            end_day: "2026-12-27".into(),
            kpi: KpiSummary::default(),
            daily_series: Vec::new(),
            chart_truncated_to_90d: false,
            app_meta: HashMap::new(),
            apps: vec![
                AppRow {
                    app: "chrome.exe".into(),
                    label: "Google Chrome 浏览器".into(),
                    traffic: proxy_tb,
                    domains: vec![
                        DomainRow {
                            host: "github.com".into(),
                            traffic: proxy_tb,
                        },
                        DomainRow {
                            host: "api.openai.com".into(),
                            traffic: TrafficBytes {
                                proxy_up: 1,
                                proxy_down: 2,
                                direct_up: 0,
                                direct_down: 0,
                            },
                        },
                    ],
                },
                AppRow {
                    app: "Weixin.exe".into(),
                    label: "微信".into(),
                    traffic: direct_tb,
                    domains: Vec::new(),
                },
            ],
            domains: vec![GlobalDomainRow {
                host: "github.com".into(),
                traffic: proxy_tb,
                raw_apps: vec!["chrome.exe".into()],
                apps: vec!["Google Chrome 浏览器".into()],
            }],
        }
    }

    #[test]
    fn flattens_expanded_domains_only_for_expanded_apps() {
        let snap = sample_snapshot();
        let empty = HashSet::new();

        let rows = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &empty,
        );
        assert_eq!(rows.len(), 2);
        assert!(matches!(&rows[0], FlatRow::App { app, .. } if app == "chrome.exe"));

        let mut expanded = HashSet::new();
        expanded.insert("chrome.exe".to_string());
        let rows2 = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(rows2.len(), 4);
        assert!(matches!(
            &rows2[1],
            FlatRow::AppDomain { host, is_last: false, .. } if host == "github.com"
        ));
        assert!(matches!(
            &rows2[2],
            FlatRow::AppDomain { host, is_last: true, .. } if host == "api.openai.com"
        ));
        assert!(matches!(&rows2[3], FlatRow::App { app, .. } if app == "Weixin.exe"));
    }

    #[test]
    fn filters_and_searches_reject_non_matching_rows() {
        let snap = sample_snapshot();
        let expanded = HashSet::new();

        let direct_only = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::DirectOnly,
            "",
            SortKey::Direct,
            true,
            &expanded,
        );
        assert_eq!(direct_only.len(), 1);
        assert!(matches!(&direct_only[0], FlatRow::App { app, .. } if app == "Weixin.exe"));

        let by_domain_search = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "openai",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(by_domain_search.len(), 1);
        assert!(matches!(&by_domain_search[0], FlatRow::App { app, .. } if app == "chrome.exe"));

        let no_match = build_flat_rows(
            &snap,
            TableView::Domain,
            TrafficFilter::DirectOnly,
            "nope",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert!(no_match.is_empty());
    }

    #[test]
    fn column_widths_fill_viewport_without_right_gap() {
        for avail in [820.0_f32, 1070.0, 1870.0] {
            let widths = compute_column_widths(avail);
            let sum: f32 = widths.iter().sum();
            assert!(
                (sum - avail).abs() < 0.5,
                "expected sum {sum} to equal {avail} (widths={widths:?})"
            );
            assert!(widths[1] >= 200.0);
        }

        let clamped = compute_column_widths(300.0);
        let clamped_sum: f32 = clamped.iter().sum();
        assert!(clamped_sum >= 820.0);
    }

    #[test]
    fn row_sizes_distinguish_main_and_sub_rows() {
        const { assert!(SUB_ROW_HEIGHT < MAIN_ROW_HEIGHT); }
        assert!(build_row_sizes(&[]).is_empty());

        let snap = sample_snapshot();
        let mut expanded = HashSet::new();
        expanded.insert("chrome.exe".to_string());
        let app_rows = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        let sizes = build_row_sizes(&app_rows);
        assert_eq!(sizes.len(), 4);
        assert_eq!(sizes[0].height, px(MAIN_ROW_HEIGHT));
        assert_eq!(sizes[1].height, px(SUB_ROW_HEIGHT));
        assert_eq!(sizes[2].height, px(SUB_ROW_HEIGHT));
        assert_eq!(sizes[3].height, px(MAIN_ROW_HEIGHT));

        let dom_rows = build_flat_rows(
            &snap,
            TableView::Domain,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        let dom_sizes = build_row_sizes(&dom_rows);
        assert_eq!(dom_sizes.len(), 1);
        assert_eq!(dom_sizes[0].height, px(MAIN_ROW_HEIGHT));
    }

    #[test]
    fn toggle_expand_all_expands_collapses_and_ignores_non_expandable() {
        let mut expanded = HashSet::new();
        assert_eq!(expand_all_state(&[]), (0, false));
        assert!(!apply_toggle_expand_all(&[], &mut expanded));
        assert!(expanded.is_empty());

        let mut snap = sample_snapshot();
        snap.apps.push(AppRow {
            app: "edge.exe".into(),
            label: "Microsoft Edge".into(),
            traffic: TrafficBytes {
                proxy_up: 3,
                proxy_down: 7,
                direct_up: 0,
                direct_down: 0,
            },
            domains: vec![DomainRow {
                host: "bing.com".into(),
                traffic: TrafficBytes {
                    proxy_up: 3,
                    proxy_down: 7,
                    direct_up: 0,
                    direct_down: 0,
                },
            }],
        });

        let dom_rows = build_flat_rows(
            &snap,
            TableView::Domain,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&dom_rows), (0, false));
        assert!(!apply_toggle_expand_all(&dom_rows, &mut expanded));
        assert!(expanded.is_empty());

        let rows = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&rows), (2, false));
        assert!(apply_toggle_expand_all(&rows, &mut expanded));
        assert!(expanded.contains("chrome.exe"));
        assert!(expanded.contains("edge.exe"));
        assert!(!expanded.contains("Weixin.exe"));

        let rows_expanded = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&rows_expanded), (2, true));
        assert!(apply_toggle_expand_all(&rows_expanded, &mut expanded));
        assert!(expanded.is_empty());

        expanded.insert("chrome.exe".to_string());
        let rows_partial = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&rows_partial), (2, false));
        assert!(apply_toggle_expand_all(&rows_partial, &mut expanded));
        assert_eq!(expanded.len(), 2);
        let rows_full = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&rows_full), (2, true));
        assert!(apply_toggle_expand_all(&rows_full, &mut expanded));
        assert!(expanded.is_empty());

        let direct_only = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::DirectOnly,
            "",
            SortKey::Direct,
            true,
            &expanded,
        );
        assert_eq!(expand_all_state(&direct_only), (0, false));
        assert!(!apply_toggle_expand_all(&direct_only, &mut expanded));
        assert!(expanded.is_empty());
    }
}
