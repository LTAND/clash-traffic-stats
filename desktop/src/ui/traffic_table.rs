use std::cmp::Ordering;
use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, Sizable, WindowExt, h_flex, v_flex, v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::db::{DashboardSnapshot, TrafficBytes};
use crate::i18n::Lang;

use super::format::{clash_app_direct_rule, clash_host_rule, format_bytes};
use super::{SortKey, TableView, TrafficDashboardView, TrafficFilter};

pub const MAIN_ROW_HEIGHT: f32 = 50.0;
pub const SUB_ROW_HEIGHT: f32 = 32.0;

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

pub fn build_row_sizes(rows: &[FlatRow]) -> Vec<gpui_kit::Size<Pixels>> {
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

fn render_traffic_cell(
    width: f32,
    color: Hsla,
    muted_fg: Hsla,
    total: u64,
    down: u64,
    up: u64,
) -> impl IntoElement {
    v_flex()
        .w(px(width))
        .flex_shrink_0()
        .px_2()
        .justify_center()
        .items_end()
        .gap(px(2.))
        .child(
            div()
                .text_sm()
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(format_bytes(total)),
        )
        .child(
            div()
                .text_size(px(10.5))
                .line_height(px(13.))
                .text_color(muted_fg)
                .child(format!("↓{} ↑{}", format_bytes(down), format_bytes(up))),
        )
}

#[derive(Clone, Copy)]
enum RuleButtonKind {
    Direct,
    Reject,
}

fn render_copy_rule_button(
    id: String,
    kind: RuleButtonKind,
    rule: String,
    lang: Lang,
    compact: bool,
) -> Button {
    let t = lang.texts();
    let btn = Button::new(SharedString::from(id));
    let (btn, label, tooltip, icon) = match kind {
        RuleButtonKind::Direct => (
            btn.outline(),
            t.btn_direct,
            t.tooltip_copy_host_direct,
            IconName::Copy,
        ),
        RuleButtonKind::Reject => (
            btn.danger().ghost(),
            t.btn_reject,
            t.tooltip_copy_host_reject,
            IconName::Ban,
        ),
    };
    let btn = if compact { btn.xsmall() } else { btn.small() };
    btn.icon(icon)
        .label(label)
        .tooltip(tooltip)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(rule.clone()));
            window.push_notification(Notification::success(lang.format_copied(&rule)), cx);
        })
}

fn render_host_rule_buttons(
    width: f32,
    row_ix: usize,
    host: &str,
    compact: bool,
    lang: Lang,
) -> impl IntoElement {
    h_flex()
        .w(px(width))
        .flex_shrink_0()
        .px_2()
        .items_center()
        .justify_end()
        .gap_1p5()
        .when_some(clash_host_rule(host, "DIRECT"), |b, rule| {
            b.child(render_copy_rule_button(
                format!("cd-d-{row_ix}"),
                RuleButtonKind::Direct,
                rule,
                lang,
                compact,
            ))
        })
        .when_some(clash_host_rule(host, "REJECT"), |b, rule| {
            b.child(render_copy_rule_button(
                format!("cd-r-{row_ix}"),
                RuleButtonKind::Reject,
                rule,
                lang,
                compact,
            ))
        })
}

fn render_ratio_bar(
    lang: Lang,
    proxy_color: Hsla,
    direct_color: Hsla,
    track_bg: Hsla,
    muted_fg: Hsla,
    tb: &TrafficBytes,
) -> impl IntoElement {
    let total = tb.total();
    let proxy_pct = if total == 0 {
        0.0
    } else {
        (tb.proxy_total() as f32 / total as f32).clamp(0.0, 1.0)
    };
    let direct_pct = if total == 0 { 0.0 } else { 1.0 - proxy_pct };

    v_flex()
        .w_full()
        .max_w(px(180.))
        .gap_0p5()
        .items_end()
        .child(
            h_flex()
                .w_full()
                .h(px(6.))
                .rounded_full()
                .overflow_hidden()
                .bg(track_bg)
                .when(total > 0 && proxy_pct > 0.0, |this| {
                    this.child(
                        div()
                            .flex_basis(relative(proxy_pct))
                            .h_full()
                            .bg(proxy_color),
                    )
                })
                .when(total > 0 && direct_pct > 0.0, |this| {
                    this.child(
                        div()
                            .flex_basis(relative(direct_pct))
                            .h_full()
                            .bg(direct_color),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(muted_fg)
                .child(lang.format_ratio_proxy(if total == 0 {
                    0.0
                } else {
                    proxy_pct * 100.0
                })),
        )
}

impl TrafficDashboardView {
    fn render_sort_header(
        &self,
        id: &'static str,
        label: &'static str,
        key: SortKey,
        align_right: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let primary = theme.primary;
        let active = self.sort_key == key;
        let (icon_name, icon_color) = if active {
            if self.sort_desc {
                (IconName::SortDescending, primary)
            } else {
                (IconName::SortAscending, primary)
            }
        } else {
            (IconName::ChevronsUpDown, muted_fg.opacity(0.6))
        };

        h_flex()
            .id(id)
            .w_full()
            .h_full()
            .items_center()
            .gap_1()
            .when(align_right, |this| this.justify_end())
            .cursor_pointer()
            .hover(|s| s.text_color(fg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_sort(key, cx);
            }))
            .child(div().whitespace_nowrap().child(label))
            .child(Icon::new(icon_name).xsmall().text_color(icon_color))
    }

    fn render_table_header(
        &self,
        col_widths: [f32; 7],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.lang.texts();
        let theme = cx.theme();
        let head_bg = theme.table_head;
        let border = theme.border;
        let muted_fg = theme.muted_foreground;
        let name_label = if self.view == TableView::App {
            t.col_app
        } else {
            t.col_domain
        };

        h_flex()
            .flex_shrink_0()
            .w_full()
            .h(px(32.))
            .pr(px(12.))
            .items_center()
            .bg(head_bg)
            .border_t_1()
            .border_b_1()
            .border_color(border)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(muted_fg)
            .child(
                div()
                    .w(px(col_widths[0]))
                    .flex_shrink_0()
                    .px_2()
                    .child("#"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .h_full()
                    .px_2()
                    .overflow_hidden()
                    .child(self.render_sort_header("sort-name", name_label, SortKey::Name, false, cx)),
            )
            .child(
                div()
                    .w(px(col_widths[2]))
                    .flex_shrink_0()
                    .h_full()
                    .px_2()
                    .child(self.render_sort_header(
                        "sort-proxy",
                        t.col_proxy,
                        SortKey::Proxy,
                        true,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(col_widths[3]))
                    .flex_shrink_0()
                    .h_full()
                    .px_2()
                    .child(self.render_sort_header(
                        "sort-direct",
                        t.col_direct,
                        SortKey::Direct,
                        true,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(col_widths[4]))
                    .flex_shrink_0()
                    .h_full()
                    .px_2()
                    .child(self.render_sort_header(
                        "sort-total",
                        t.col_total,
                        SortKey::Total,
                        true,
                        cx,
                    )),
            )
            .child(
                div()
                    .w(px(col_widths[5]))
                    .flex_shrink_0()
                    .px_2()
                    .text_right()
                    .child(t.col_ratio),
            )
            .child(
                div()
                    .w(px(col_widths[6]))
                    .flex_shrink_0()
                    .px_2()
                    .text_right()
                    .child(t.col_actions),
            )
    }

    fn render_flat_row(
        &self,
        row_ix: usize,
        col_widths: [f32; 7],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lang = self.lang;
        let t = lang.texts();
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let proxy_color = theme.blue;
        let direct_color = theme.green;
        let track_bg = theme.secondary;
        let table_bg = theme.table;
        let table_hover = theme.table_hover;
        let border = theme.border;

        let row = self.flat_rows.get(row_ix)?;

        let el = match row {
            FlatRow::App {
                rank,
                app,
                label,
                traffic,
                domain_count,
                expanded,
            } => {
                let has_domains = *domain_count > 0;
                let app_click = app.clone();
                let show_raw = label != app;

                h_flex()
                    .id(("tr-app", row_ix))
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .h(px(MAIN_ROW_HEIGHT))
                    .pr(px(12.))
                    .items_center()
                    .bg(table_bg)
                    .hover(move |s| s.bg(table_hover))
                    .border_b_1()
                    .border_color(border)
                    .when(has_domains, |this| {
                        this.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_expand(&app_click, cx);
                        }))
                    })
                    .child(
                        div()
                            .w(px(col_widths[0]))
                            .flex_shrink_0()
                            .px_2()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(rank.to_string()),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(200.))
                            .h_full()
                            .px_2()
                            .overflow_hidden()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .w(px(14.))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .text_color(muted_fg)
                                    .when(has_domains, |this| {
                                        this.child(
                                            Icon::new(if *expanded {
                                                IconName::ChevronDown
                                            } else {
                                                IconName::ChevronRight
                                            })
                                            .xsmall(),
                                        )
                                    }),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .justify_center()
                                    .gap(px(2.))
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .min_w_0()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .text_sm()
                                                    .line_height(px(18.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(fg)
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .child(label.clone()),
                                            )
                                            .when(has_domains, |this| {
                                                this.child(
                                                    Tag::secondary()
                                                        .rounded_full()
                                                        .xsmall()
                                                        .child(lang.format_domain_count(*domain_count)),
                                                )
                                            }),
                                    )
                                    .when(show_raw, |this| {
                                        this.child(
                                            div()
                                                .w_full()
                                                .text_size(px(11.))
                                                .line_height(px(14.))
                                                .text_color(muted_fg)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(app.clone()),
                                        )
                                    }),
                            ),
                    )
                    .child(render_traffic_cell(
                        col_widths[2],
                        proxy_color,
                        muted_fg,
                        traffic.proxy_total(),
                        traffic.proxy_down,
                        traffic.proxy_up,
                    ))
                    .child(render_traffic_cell(
                        col_widths[3],
                        direct_color,
                        muted_fg,
                        traffic.direct_total(),
                        traffic.direct_down,
                        traffic.direct_up,
                    ))
                    .child(
                        div()
                            .w(px(col_widths[4]))
                            .flex_shrink_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_end()
                            .text_sm()
                            .text_color(fg)
                            .child(format_bytes(traffic.total())),
                    )
                    .child(
                        div()
                            .w(px(col_widths[5]))
                            .flex_shrink_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(render_ratio_bar(
                                lang,
                                proxy_color,
                                direct_color,
                                track_bg,
                                muted_fg,
                                traffic,
                            )),
                    )
                    .child(
                        h_flex()
                            .w(px(col_widths[6]))
                            .flex_shrink_0()
                            .px_2()
                            .items_center()
                            .justify_end()
                            .when_some(clash_app_direct_rule(app), |this, rule| {
                                this.child(
                                    Button::new(SharedString::from(format!("copy-app-{row_ix}")))
                                        .outline()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label(t.btn_direct_rule)
                                        .tooltip(t.tooltip_copy_app_direct)
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                rule.clone(),
                                            ));
                                            window.push_notification(
                                                Notification::success(lang.format_copied(&rule)),
                                                cx,
                                            );
                                        }),
                                )
                            }),
                    )
                    .into_any_element()
            }
            FlatRow::AppDomain {
                host,
                traffic,
                is_last,
            } => {
                let last = *is_last;
                h_flex()
                    .id(("tr-sub", row_ix))
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .h(px(SUB_ROW_HEIGHT))
                    .pr(px(12.))
                    .items_center()
                    .bg(table_bg)
                    .hover(move |s| s.bg(table_hover))
                    .border_b_1()
                    .border_color(if last { border } else { border.opacity(0.45) })
                    .child(div().w(px(col_widths[0])).flex_shrink_0().px_2())
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(200.))
                            .h_full()
                            .px_2()
                            .overflow_hidden()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .relative()
                                    .w(px(18.))
                                    .h_full()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(6.))
                                            .top_0()
                                            .when(!last, |t| t.bottom_0())
                                            .when(last, |t| t.h(px(16.5)))
                                            .w(px(1.5))
                                            .bg(border),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(6.))
                                            .top(px(15.))
                                            .w(px(10.))
                                            .h(px(1.5))
                                            .bg(border),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(fg)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(host.clone()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(col_widths[2]))
                            .flex_shrink_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_end()
                            .text_size(px(12.5))
                            .text_color(proxy_color)
                            .child(format_bytes(traffic.proxy_total())),
                    )
                    .child(
                        div()
                            .w(px(col_widths[3]))
                            .flex_shrink_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_end()
                            .text_size(px(12.5))
                            .text_color(direct_color)
                            .child(format_bytes(traffic.direct_total())),
                    )
                    .child(
                        div()
                            .w(px(col_widths[4]))
                            .flex_shrink_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_end()
                            .text_size(px(12.5))
                            .text_color(fg)
                            .child(format_bytes(traffic.total())),
                    )
                    .child(div().w(px(col_widths[5])).flex_shrink_0().px_2())
                    .child(render_host_rule_buttons(
                        col_widths[6],
                        row_ix,
                        host,
                        true,
                        lang,
                    ))
                    .into_any_element()
            }
            FlatRow::Domain {
                rank,
                host,
                apps_label,
                traffic,
            } => h_flex()
                .id(("tr-dom", row_ix))
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .h(px(MAIN_ROW_HEIGHT))
                .pr(px(12.))
                .items_center()
                .bg(table_bg)
                .hover(move |s| s.bg(table_hover))
                .border_b_1()
                .border_color(border)
                .child(
                    div()
                        .w(px(col_widths[0]))
                        .flex_shrink_0()
                        .px_2()
                        .text_xs()
                        .text_color(muted_fg)
                        .child(rank.to_string()),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(200.))
                        .h_full()
                        .px_2()
                        .overflow_hidden()
                        .justify_center()
                        .gap(px(2.))
                        .child(
                            div()
                                .w_full()
                                .text_sm()
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(host.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .text_color(muted_fg)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(apps_label.clone()),
                        ),
                )
                .child(render_traffic_cell(
                    col_widths[2],
                    proxy_color,
                    muted_fg,
                    traffic.proxy_total(),
                    traffic.proxy_down,
                    traffic.proxy_up,
                ))
                .child(render_traffic_cell(
                    col_widths[3],
                    direct_color,
                    muted_fg,
                    traffic.direct_total(),
                    traffic.direct_down,
                    traffic.direct_up,
                ))
                .child(
                    div()
                        .w(px(col_widths[4]))
                        .flex_shrink_0()
                        .px_2()
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_sm()
                        .text_color(fg)
                        .child(format_bytes(traffic.total())),
                )
                .child(
                    div()
                        .w(px(col_widths[5]))
                        .flex_shrink_0()
                        .px_2()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(render_ratio_bar(
                            lang,
                            proxy_color,
                            direct_color,
                            track_bg,
                            muted_fg,
                            traffic,
                        )),
                )
                .child(render_host_rule_buttons(
                    col_widths[6],
                    row_ix,
                    host,
                    false,
                    lang,
                ))
                .into_any_element(),
        };

        Some(el)
    }

    pub(super) fn render_traffic_table(
        &self,
        avail_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.lang.texts();
        let theme = cx.theme();
        let table_bg = theme.table;
        let border = theme.border;
        let muted_fg = theme.muted_foreground;
        let col_widths = compute_column_widths(avail_w);
        let (expandable_count, all_expanded) = expand_all_state(&self.flat_rows);

        let view_idx = match self.view {
            TableView::App => 0,
            TableView::Domain => 1,
        };
        let filter_idx = match self.filter {
            TrafficFilter::All => 0,
            TrafficFilter::ProxyOnly => 1,
            TrafficFilter::DirectOnly => 2,
        };
        let empty_msg = if self.view == TableView::App {
            t.empty_apps
        } else {
            t.empty_domains
        };

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .pt_2p5()
            .rounded_lg()
            .bg(table_bg)
            .border_1()
            .border_color(border)
            .child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .px_3()
                    .pb_2p5()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                TabBar::new("table-view-tabs")
                                    .segmented()
                                    .small()
                                    .selected_index(view_idx)
                                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                        let next = if *ix == 1 {
                                            TableView::Domain
                                        } else {
                                            TableView::App
                                        };
                                        this.set_view(next, cx);
                                    }))
                                    .child(Tab::new().label(t.tab_apps))
                                    .child(Tab::new().label(t.tab_domains)),
                            )
                            .when(self.view == TableView::App, |this| {
                                this.child(
                                    Button::new("btn-toggle-expand-all")
                                        .outline()
                                        .small()
                                        .disabled(expandable_count == 0)
                                        .icon(if all_expanded {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::ChevronDown
                                        })
                                        .label(if all_expanded {
                                            t.collapse_all
                                        } else {
                                            t.expand_all
                                        })
                                        .tooltip(if all_expanded {
                                            t.collapse_all_tooltip
                                        } else {
                                            t.expand_all_tooltip
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_expand_all(cx);
                                        })),
                                )
                            })
                            .child(if let Some(day) = self.selected_day.as_deref() {
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(self.lang.format_drill_scope(day)),
                                    )
                                    .child(
                                        Button::new("btn-clear-drill")
                                            .outline()
                                            .small()
                                            .icon(IconName::Close)
                                            .label(
                                                self.lang.format_clear_drill(
                                                    self.lang.range_label(self.range),
                                                ),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_drill_day(cx);
                                            })),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .text_color(muted_fg)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(if self.view == TableView::App {
                                        t.hint_app
                                    } else {
                                        t.hint_domain
                                    })
                                    .into_any_element()
                            }),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_2()
                            .child(
                                div().w(px(220.)).child(
                                    Input::new(&self.search_input)
                                        .small()
                                        .prefix(
                                            Icon::new(IconName::Search)
                                                .xsmall()
                                                .text_color(muted_fg),
                                        )
                                        .cleanable(true),
                                ),
                            )
                            .child(
                                TabBar::new("traffic-filter-tabs")
                                    .pill()
                                    .small()
                                    .selected_index(filter_idx)
                                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                        let next = match *ix {
                                            1 => TrafficFilter::ProxyOnly,
                                            2 => TrafficFilter::DirectOnly,
                                            _ => TrafficFilter::All,
                                        };
                                        this.set_filter(next, cx);
                                    }))
                                    .child(Tab::new().label(t.filter_all))
                                    .child(Tab::new().label(t.filter_proxy))
                                    .child(Tab::new().label(t.filter_direct)),
                            ),
                    ),
            )
            .child(self.render_table_header(col_widths, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when(self.flat_rows.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .size_full()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .text_color(muted_fg)
                                .child(Icon::new(IconName::Inbox).large())
                                .child(div().text_sm().child(empty_msg)),
                        )
                    })
                    .when(!self.flat_rows.is_empty(), |this| {
                        this.child(
                            v_virtual_list(
                                cx.entity().clone(),
                                "traffic-virtual-rows",
                                self.row_sizes.clone(),
                                move |this, visible_range, _window, cx| {
                                    visible_range
                                        .filter_map(|ix| this.render_flat_row(ix, col_widths, cx))
                                        .collect()
                                },
                            )
                            .track_scroll(&self.table_scroll_handle),
                        )
                        .child(Scrollbar::vertical(&self.table_scroll_handle))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                apps: vec!["Google Chrome 浏览器".into()],
            }],
        }
    }

    #[core::prelude::v1::test]
    fn flattens_expanded_domains_only_for_expanded_apps() {
        let snap = sample_snapshot();
        let empty = HashSet::new();

        // Unexpanded: only 2 app rows, no sub-rows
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

        // Expanded chrome.exe: 1 app + 2 sub-rows + 1 app = 4 rows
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

    #[core::prelude::v1::test]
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

    #[core::prelude::v1::test]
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

        // Negative / narrow inputs clamp safely to >= 820px total
        let clamped = compute_column_widths(300.0);
        let clamped_sum: f32 = clamped.iter().sum();
        assert!(clamped_sum >= 820.0);
    }

    #[core::prelude::v1::test]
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

    #[core::prelude::v1::test]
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

        // Domain view is never expandable.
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

        // App view: initial state has 2 expandable apps (chrome.exe, edge.exe); Weixin.exe has 0 domains.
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

        // Rebuilt rows are all expanded -> next toggle collapses everything.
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

        // Partial expansion -> toggle expands remaining app first, then clears all.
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

        // Filtering to DirectOnly leaves only Weixin.exe (0 domains) -> disabled / no-op.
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
