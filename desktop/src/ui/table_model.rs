use std::cmp::Ordering;
use std::collections::HashSet;

use gpui_kit::{px, size, Pixels, SharedString, Size};

use crate::db::{DashboardSnapshot, TrafficBytes};
use crate::i18n::Lang;

use super::format::{clash_app_direct_rule, clash_host_rule, format_bytes};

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
pub struct PreparedMetrics {
    pub proxy_total: SharedString,
    pub proxy_sub: SharedString,
    pub direct_total: SharedString,
    pub direct_sub: SharedString,
    pub total: SharedString,
    pub ratio_label: SharedString,
    pub proxy_pct: f32,
    pub direct_pct: f32,
    pub has_traffic: bool,
}

impl PreparedMetrics {
    pub fn from_traffic(tb: &TrafficBytes, lang: Lang) -> Self {
        let proxy_bytes = tb.proxy_total();
        let direct_bytes = tb.direct_total();
        let total_bytes = proxy_bytes.saturating_add(direct_bytes);
        let proxy_pct = if total_bytes == 0 {
            0.0
        } else {
            (proxy_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0)
        };
        let direct_pct = if total_bytes == 0 {
            0.0
        } else {
            1.0 - proxy_pct
        };
        Self {
            proxy_total: SharedString::from(format_bytes(proxy_bytes)),
            proxy_sub: SharedString::from(format!(
                "↓{} ↑{}",
                format_bytes(tb.proxy_down),
                format_bytes(tb.proxy_up)
            )),
            direct_total: SharedString::from(format_bytes(direct_bytes)),
            direct_sub: SharedString::from(format!(
                "↓{} ↑{}",
                format_bytes(tb.direct_down),
                format_bytes(tb.direct_up)
            )),
            total: SharedString::from(format_bytes(total_bytes)),
            ratio_label: SharedString::from(lang.format_ratio_proxy(if total_bytes == 0 {
                0.0
            } else {
                proxy_pct * 100.0
            })),
            proxy_pct,
            direct_pct,
            has_traffic: total_bytes > 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PreparedHostRules {
    pub direct_rule: Option<SharedString>,
    pub reject_rule: Option<SharedString>,
    pub direct_btn_id: SharedString,
    pub reject_btn_id: SharedString,
}

impl PreparedHostRules {
    fn for_host(row_ix: usize, host: &str) -> Self {
        Self {
            direct_rule: clash_host_rule(host, "DIRECT").map(SharedString::from),
            reject_rule: clash_host_rule(host, "REJECT").map(SharedString::from),
            direct_btn_id: SharedString::from(format!("cd-d-{row_ix}")),
            reject_btn_id: SharedString::from(format!("cd-r-{row_ix}")),
        }
    }
}

#[derive(Debug, Clone)]
pub enum FlatRow {
    App {
        rank_text: SharedString,
        app: SharedString,
        label: SharedString,
        show_raw: bool,
        domain_count: usize,
        domain_badge: Option<SharedString>,
        expanded: bool,
        metrics: PreparedMetrics,
        direct_rule: Option<SharedString>,
        copy_btn_id: SharedString,
    },
    AppDomain {
        host: SharedString,
        is_last: bool,
        proxy_total: SharedString,
        direct_total: SharedString,
        total: SharedString,
        rules: PreparedHostRules,
    },
    Domain {
        rank_text: SharedString,
        host: SharedString,
        apps_label: SharedString,
        metrics: PreparedMetrics,
        rules: PreparedHostRules,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct TableParams<'a> {
    pub view: TableView,
    pub filter: TrafficFilter,
    pub search_query: &'a str,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    pub expanded_apps: &'a HashSet<String>,
    pub lang: Lang,
}

pub struct PreparedTable {
    pub rows: Vec<FlatRow>,
    pub row_sizes: Vec<Size<Pixels>>,
    pub expandable_count: usize,
    pub all_expanded: bool,
}

#[inline]
pub fn row_height(row: &FlatRow) -> f32 {
    match row {
        FlatRow::AppDomain { .. } => SUB_ROW_HEIGHT,
        FlatRow::App { .. } | FlatRow::Domain { .. } => MAIN_ROW_HEIGHT,
    }
}

pub fn build_row_sizes(rows: &[FlatRow]) -> Vec<Size<Pixels>> {
    let mut sizes = Vec::with_capacity(rows.len());
    for row in rows {
        sizes.push(size(px(0.), px(row_height(row))));
    }
    sizes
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
                expanded_apps.insert(app.to_string());
            }
        }
    }
    true
}

#[inline]
fn matches_filter(tb: &TrafficBytes, filter: TrafficFilter) -> bool {
    match filter {
        TrafficFilter::All => true,
        TrafficFilter::ProxyOnly => tb.proxy_total() > 0,
        TrafficFilter::DirectOnly => tb.proxy_total() == 0 && tb.direct_total() > 0,
    }
}

/// Zero-allocation comparator operating on pre-lowercased name keys.
#[inline]
fn cmp_traffic_prelowered(
    (a_name_lower, a_tie_lower, a_tb): (&str, &str, &TrafficBytes),
    (b_name_lower, b_tie_lower, b_tb): (&str, &str, &TrafficBytes),
    key: SortKey,
    desc: bool,
) -> Ordering {
    let ord = match key {
        SortKey::Name => a_name_lower
            .cmp(b_name_lower)
            .then_with(|| a_tie_lower.cmp(b_tie_lower)),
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

pub fn build_prepared_table(
    snapshot: &DashboardSnapshot,
    params: TableParams<'_>,
) -> PreparedTable {
    let query = params.search_query.trim().to_lowercase();
    let has_query = !query.is_empty();
    let mut rows = Vec::new();

    match params.view {
        TableView::App => {
            let mut apps: Vec<_> = snapshot
                .apps
                .iter()
                .filter(|r| matches_filter(&r.traffic, params.filter))
                .filter(|r| {
                    if !has_query {
                        return true;
                    }
                    r.label_lower.contains(&query)
                        || r.app_lower.contains(&query)
                        || r.domains.iter().any(|d| d.host.contains(&query))
                })
                .collect();
            apps.sort_by(|a, b| {
                cmp_traffic_prelowered(
                    (&a.label_lower, &a.app_lower, &a.traffic),
                    (&b.label_lower, &b.app_lower, &b.traffic),
                    params.sort_key,
                    params.sort_desc,
                )
            });

            rows.reserve(apps.len());
            for (idx, row) in apps.into_iter().enumerate() {
                let dom_count = row.domains.len();
                let has_domains = dom_count > 0;
                let expanded = has_domains && params.expanded_apps.contains(&row.app);
                let out_ix = rows.len();

                rows.push(FlatRow::App {
                    rank_text: SharedString::from((idx + 1).to_string()),
                    app: SharedString::from(row.app.clone()),
                    label: SharedString::from(row.label.clone()),
                    show_raw: row.label != row.app,
                    domain_count: dom_count,
                    domain_badge: has_domains
                        .then(|| SharedString::from(params.lang.format_domain_count(dom_count))),
                    expanded,
                    metrics: PreparedMetrics::from_traffic(&row.traffic, params.lang),
                    direct_rule: clash_app_direct_rule(&row.app).map(SharedString::from),
                    copy_btn_id: SharedString::from(format!("copy-app-{out_ix}")),
                });

                if expanded {
                    rows.reserve(dom_count);
                    for (d_ix, d) in row.domains.iter().enumerate() {
                        let sub_ix = rows.len();
                        rows.push(FlatRow::AppDomain {
                            host: SharedString::from(d.host.clone()),
                            is_last: d_ix + 1 == dom_count,
                            proxy_total: SharedString::from(format_bytes(d.traffic.proxy_total())),
                            direct_total: SharedString::from(format_bytes(
                                d.traffic.direct_total(),
                            )),
                            total: SharedString::from(format_bytes(d.traffic.total())),
                            rules: PreparedHostRules::for_host(sub_ix, &d.host),
                        });
                    }
                }
            }
        }
        TableView::Domain => {
            let mut doms: Vec<_> = snapshot
                .domains
                .iter()
                .filter(|r| matches_filter(&r.traffic, params.filter))
                .filter(|r| {
                    if !has_query {
                        return true;
                    }
                    r.host.contains(&query) || r.apps_search_lower.contains(&query)
                })
                .collect();
            doms.sort_by(|a, b| {
                cmp_traffic_prelowered(
                    (&a.host, "", &a.traffic),
                    (&b.host, "", &b.traffic),
                    params.sort_key,
                    params.sort_desc,
                )
            });

            rows.reserve(doms.len());
            for (idx, row) in doms.into_iter().enumerate() {
                let out_ix = rows.len();
                rows.push(FlatRow::Domain {
                    rank_text: SharedString::from((idx + 1).to_string()),
                    host: SharedString::from(row.host.clone()),
                    apps_label: SharedString::from(row.apps_joined.clone()),
                    metrics: PreparedMetrics::from_traffic(&row.traffic, params.lang),
                    rules: PreparedHostRules::for_host(out_ix, &row.host),
                });
            }
        }
    }

    let row_sizes = build_row_sizes(&rows);
    let (expandable_count, all_expanded) = expand_all_state(&rows);
    PreparedTable {
        rows,
        row_sizes,
        expandable_count,
        all_expanded,
    }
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

    fn build_flat_rows(
        snapshot: &DashboardSnapshot,
        view: TableView,
        filter: TrafficFilter,
        search_query: &str,
        sort_key: SortKey,
        sort_desc: bool,
        expanded_apps: &HashSet<String>,
    ) -> Vec<FlatRow> {
        build_prepared_table(
            snapshot,
            TableParams {
                view,
                filter,
                search_query,
                sort_key,
                sort_desc,
                expanded_apps,
                lang: Lang::Zh,
            },
        )
        .rows
    }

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
                AppRow::new(
                    "chrome.exe".into(),
                    "Google Chrome 浏览器".into(),
                    proxy_tb,
                    vec![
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
                ),
                AppRow::new("Weixin.exe".into(), "微信".into(), direct_tb, Vec::new()),
            ],
            domains: vec![GlobalDomainRow::new(
                "github.com".into(),
                proxy_tb,
                vec!["chrome.exe".into()],
                vec!["Google Chrome 浏览器".into()],
            )],
            lang: Lang::Zh,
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
        assert!(matches!(&rows[0], FlatRow::App { app, .. } if app.as_ref() == "chrome.exe"));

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
            FlatRow::AppDomain { host, is_last: false, .. } if host.as_ref() == "github.com"
        ));
        assert!(matches!(
            &rows2[2],
            FlatRow::AppDomain { host, is_last: true, .. } if host.as_ref() == "api.openai.com"
        ));
        assert!(matches!(&rows2[3], FlatRow::App { app, .. } if app.as_ref() == "Weixin.exe"));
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
        assert!(
            matches!(&direct_only[0], FlatRow::App { app, .. } if app.as_ref() == "Weixin.exe")
        );

        let by_domain_search = build_flat_rows(
            &snap,
            TableView::App,
            TrafficFilter::All,
            "OpenAI",
            SortKey::Proxy,
            true,
            &expanded,
        );
        assert_eq!(by_domain_search.len(), 1);
        assert!(
            matches!(&by_domain_search[0], FlatRow::App { app, .. } if app.as_ref() == "chrome.exe")
        );

        let global_by_raw_app = build_flat_rows(
            &snap,
            TableView::Domain,
            TrafficFilter::All,
            "CHROME.EXE",
            SortKey::Name,
            false,
            &expanded,
        );
        assert_eq!(global_by_raw_app.len(), 1);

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
        const {
            assert!(SUB_ROW_HEIGHT < MAIN_ROW_HEIGHT);
        }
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
        snap.apps.push(AppRow::new(
            "edge.exe".into(),
            "Microsoft Edge".into(),
            TrafficBytes {
                proxy_up: 3,
                proxy_down: 7,
                direct_up: 0,
                direct_down: 0,
            },
            vec![DomainRow {
                host: "bing.com".into(),
                traffic: TrafficBytes {
                    proxy_up: 3,
                    proxy_down: 7,
                    direct_up: 0,
                    direct_down: 0,
                },
            }],
        ));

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
