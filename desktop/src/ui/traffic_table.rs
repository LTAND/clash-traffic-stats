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

use crate::db::TrafficBytes;
use crate::i18n::Lang;

use super::format::{clash_app_direct_rule, clash_host_rule, format_bytes};
use super::table_model::{
    compute_column_widths, expand_all_state, FlatRow, SortKey, TableView, TrafficFilter,
    MAIN_ROW_HEIGHT, SUB_ROW_HEIGHT,
};
use super::TrafficDashboardView;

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
