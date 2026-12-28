use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, BUTTON_TEXT, Build, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4,
    ON_PRIMARY, TEXT, WARNING, body, body_muted, bordered, display, focus_ring, gap_x, gap_y,
    label, label_small, live_dot, note, part, small, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    vec![
        (
            "widgets_page",
            gap_y(20.0).max_width(1560.0).pad([24.0, 24.0, 24.0, 24.0]),
        ),
        (
            "widgets_page_small",
            gap_y(20.0).max_width(1560.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        (
            "widgets_login",
            display(26.0, 700).leading(1.15).color(TEXT),
        ),
        ("widgets_head", gap_y(4.0)),
        ("widgets_subtitle", body_muted().lines(4)),
        ("widgets_columns", gap_x(20.0)),
        ("widgets_column", gap_y(20.0)),
        (
            "widgets_url_text",
            small().family("Liberation Mono").color(TEXT),
        ),
        (
            "widgets_preview",
            bordered()
                .radius(12.0)
                .fill(LAYER_0)
                .line_dash([3.0, 3.0])
                .pad([16.0, 16.0, 16.0, 16.0])
                .clip(true),
        ),
        ("widgets_muted_small", note().lines(3)),
        (
            "widgets_muted",
            part().size(18.0).weight(600).leading(1.5556).color(LAYER_4),
        ),
        ("widgets_warning", small().lines(4).color(WARNING)),
        ("widgets_check_row", gap_x(12.0).hit(44.0)),
        ("widgets_check_row:focus", focus_ring()),
        (
            "widgets_check",
            square(16.0)
                .radius(3.0)
                .fill(LAYER_2)
                .line(LAYER_4)
                .line_width(1.0),
        ),
        ("widgets_check_on", square(16.0).radius(3.0).fill(c.primary)),
        ("widgets_check_icon", square(12.0).color(ON_PRIMARY)),
        ("widgets_check_label", body().lines(3)),
        ("widgets_labelled", gap_y(12.0)),
        (
            "widgets_section",
            gap_y(12.0)
                .pad([16.0, 0.0, 0.0, 0.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("widgets_section_title", note().weight(600).tracking(0.025)),
        ("widgets_accounts", gap_y(8.0)),
        (
            "widgets_connect",
            part()
                .height(36.0)
                .radius(18.0)
                .fill(BUTTON_NEUTRAL.alpha(0.2))
                .color(BUTTON_TEXT.alpha(0.2)),
        ),
        ("widgets_connect_text", label()),
        (
            "widgets_connect_small",
            part()
                .height(34.0)
                .radius(17.0)
                .fill(BUTTON_NEUTRAL.alpha(0.2))
                .color(BUTTON_TEXT.alpha(0.2)),
        ),
        ("widgets_connect_small_text", label_small()),
        ("widgets_channel", gap_x(8.0)),
        (
            "widgets_channel_connect",
            part()
                .height(32.0)
                .pad([0.0, 12.0, 0.0, 12.0])
                .radius(16.0)
                .fill(BUTTON_NEUTRAL.alpha(0.2))
                .color(BUTTON_TEXT.alpha(0.2)),
        ),
        ("widgets_channel_connect_text", label()),
        (
            "widgets_channel_connect_small",
            part()
                .height(26.0)
                .pad([0.0, 12.0, 0.0, 12.0])
                .radius(13.0)
                .fill(BUTTON_NEUTRAL.alpha(0.2))
                .color(BUTTON_TEXT.alpha(0.2)),
        ),
        ("widgets_channel_connect_small_text", label_small()),
        (
            "widgets_alert",
            gap_x(16.0)
                .max_width(560.0)
                .radius(16.0)
                .fill(LAYER_1)
                .line(c.primary.alpha(0.4))
                .line_width(1.0)
                .pad([12.0, 24.0, 12.0, 12.0]),
        ),
        (
            "widgets_alert_face",
            square(56.0).radius(28.0).line(c.primary).line_width(2.0),
        ),
        ("widgets_alert_body", gap_x(0.0)),
        ("widgets_alert_kicker", gap_x(6.0)),
        ("widgets_alert_icon", square(14.0).color(c.primary)),
        (
            "widgets_alert_label",
            part()
                .size(12.0)
                .weight(600)
                .leading(1.3333)
                .tracking(0.025)
                .color(c.primary),
        ),
        ("widgets_alert_line", gap_x(6.0)),
        (
            "widgets_alert_title",
            display(24.0, 800).leading(1.25).lines(3).color(TEXT),
        ),
        (
            "widgets_alert_amount",
            display(24.0, 800).leading(1.25).color(c.primary),
        ),
        (
            "widgets_overlay",
            bordered()
                .radius(16.0)
                .fill(LAYER_1)
                .pad([12.0, 20.0, 12.0, 20.0])
                .gap([8.0, 12.0]),
        ),
        ("widgets_overlay_label", note().weight(600)),
        (
            "widgets_overlay_text",
            part().size(18.0).weight(600).leading(1.5556).color(TEXT),
        ),
        (
            "widgets_overlay_count",
            display(24.0, 800).leading(1.3333).tabular(true).color(TEXT),
        ),
        ("widgets_live_dot", live_dot(c.primary)),
        (
            "widgets_zapper",
            gap_x(8.0)
                .pad([4.0, 12.0, 4.0, 4.0])
                .radius(16.0)
                .fill(LAYER_2),
        ),
        ("widgets_zapper_face", square(24.0).radius(12.0)),
        ("widgets_zapper_text", body().tabular(true)),
    ]
}
