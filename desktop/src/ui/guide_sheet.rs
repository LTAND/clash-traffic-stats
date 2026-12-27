use std::path::PathBuf;

use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::*;

use crate::i18n::Lang;

const LOGO_SVG: &[u8] = include_bytes!("../../assets/logo.svg");

fn guide_section(
    card_bg: Hsla,
    border: Hsla,
    fg: Hsla,
    muted_fg: Hsla,
    title: &'static str,
    body: &'static str,
    extra: Option<AnyElement>,
) -> impl IntoElement {
    let mut card = v_flex()
        .w_full()
        .p_3()
        .gap_1p5()
        .rounded_lg()
        .bg(card_bg)
        .border_1()
        .border_color(border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .line_height(px(18.))
                .text_color(muted_fg)
                .child(body),
        );
    if let Some(el) = extra {
        card = card.child(el);
    }
    card
}

pub(super) fn open_usage_guide(
    lang: Lang,
    db_path: PathBuf,
    is_portable: bool,
    controller: String,
    window: &mut Window,
    cx: &mut App,
) {
    let db_path_text = db_path.display().to_string();
    let version = env!("CARGO_PKG_VERSION");

    window.open_sheet(cx, move |sheet, _window, cx| {
        let t = lang.texts();
        let theme = cx.theme();
        let card_bg = theme.secondary.opacity(0.5);
        let border = theme.border;
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let proxy_color = theme.blue;
        let direct_color = theme.green;
        let db_for_copy = db_path_text.clone();
        let db_display = db_path_text.clone();
        let ctrl_display = controller.clone();

        let title = h_flex()
            .items_center()
            .gap_2()
            .child(Icon::default().data(LOGO_SVG).size(px(20.)))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(t.guide_title))
            .child(
                Tag::secondary()
                    .rounded_full()
                    .xsmall()
                    .child(format!("v{version}")),
            );

        let s1_extra = h_flex()
            .mt_1()
            .items_center()
            .gap_2()
            .text_xs()
            .child(div().text_color(muted_fg).child(t.guide_s1_controller_label))
            .child(Tag::info().outline().xsmall().child(ctrl_display));

        let s2_extra = h_flex()
            .mt_1()
            .items_center()
            .gap_4()
            .text_xs()
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(proxy_color))
                    .child(div().text_color(fg).child(t.proxy_short)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(direct_color))
                    .child(div().text_color(fg).child(t.direct_short)),
            );

        let mode_tag = if is_portable {
            Tag::success().outline().xsmall().child(t.guide_mode_portable)
        } else {
            Tag::info().outline().xsmall().child(t.guide_mode_installed)
        };

        let s4_extra = v_flex()
            .mt_1()
            .gap_1p5()
            .child(h_flex().items_center().gap_2().child(mode_tag))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .bg(theme.table)
                    .border_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(fg)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(db_display),
                    )
                    .child(
                        Button::new("guide-copy-db-path")
                            .outline()
                            .xsmall()
                            .icon(IconName::Copy)
                            .label(t.guide_copy_db_path)
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    db_for_copy.clone(),
                                ));
                                window.push_notification(
                                    Notification::success(lang.format_copied(&db_for_copy)),
                                    cx,
                                );
                            }),
                    ),
            );

        sheet.size(px(460.)).title(title).child(
            v_flex()
                .w_full()
                .gap_3()
                .pb_4()
                .child(guide_section(
                    card_bg,
                    border,
                    fg,
                    muted_fg,
                    t.guide_s1_title,
                    t.guide_s1_body,
                    Some(s1_extra.into_any_element()),
                ))
                .child(guide_section(
                    card_bg,
                    border,
                    fg,
                    muted_fg,
                    t.guide_s2_title,
                    t.guide_s2_body,
                    Some(s2_extra.into_any_element()),
                ))
                .child(guide_section(
                    card_bg,
                    border,
                    fg,
                    muted_fg,
                    t.guide_s3_title,
                    t.guide_s3_body,
                    None,
                ))
                .child(guide_section(
                    card_bg,
                    border,
                    fg,
                    muted_fg,
                    t.guide_s4_title,
                    t.guide_s4_body,
                    Some(s4_extra.into_any_element()),
                ))
                .child(guide_section(
                    card_bg,
                    border,
                    fg,
                    muted_fg,
                    t.guide_s5_title,
                    t.guide_s5_body,
                    None,
                )),
        )
    });
}
