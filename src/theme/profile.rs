use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, Build, LAYER_0, LAYER_1, LAYER_5, ON_PRIMARY, TEXT, body_medium, body_muted, bordered,
    dimmed, display, focus_ring, gap_x, gap_y, label, label_small, live_dot, note, part, prose,
    ruled, small, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let profile_name = display(48.0, 800)
        .leading(1.0)
        .tracking(-0.015)
        .lines(2)
        .color(TEXT);
    let profile_zap = gap_x(8.0)
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(12.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let profile_stat_value = display(30.0, 800)
        .leading(1.2)
        .tracking(-0.015)
        .tabular(true)
        .color(TEXT);
    vec![
        ("profile_banner", part().fill(LAYER_1).clip(true)),
        ("profile_banner_picture", part().fill(LAYER_1)),
        (
            "profile_banner_glow",
            part()
                .stops([
                    c.primary.alpha(0.25),
                    c.primary.alpha(0.04),
                    c.primary.alpha(0.0),
                ])
                .angle(45.0),
        ),
        (
            "profile_banner_shade",
            part()
                .stops([LAYER_0.alpha(0.0), LAYER_0.alpha(0.2), LAYER_0])
                .angle(180.0),
        ),
        (
            "profile_identity",
            gap_x(24.0).max_width(1560.0).pad([0.0, 32.0, 0.0, 32.0]),
        ),
        (
            "profile_identity_small",
            gap_y(16.0).pad([0.0, 16.0, 0.0, 16.0]),
        ),
        ("profile_picture", part().radius(66.0).fill(LAYER_1)),
        ("profile_picture_live", part().radius(66.0).fill(LAYER_1)),
        (
            "profile_picture_edge",
            part().radius(66.0).line(LAYER_0).line_width(4.0),
        ),
        (
            "profile_picture_live_edge",
            part().radius(66.0).line(c.primary).line_width(4.0),
        ),
        ("profile_picture_image", part().radius(62.0).fill(LAYER_1)),
        (
            "profile_live_badge",
            part()
                .hit(44.0)
                .pad([2.0, 8.0, 2.0, 8.0])
                .radius(6.0)
                .fill(c.primary),
        ),
        (
            "profile_live_badge_text",
            small().weight(700).color(ON_PRIMARY),
        ),
        ("profile_who", gap_y(8.0).pad([0.0, 0.0, 4.0, 0.0])),
        ("profile_name", profile_name),
        ("profile_handles", part().gap([4.0, 16.0])),
        ("profile_handle", note()),
        ("profile_zap_slot", part().pad([0.0, 0.0, 4.0, 0.0])),
        ("profile_zap", profile_zap),
        ("profile_zap:hover", dimmed()),
        ("profile_zap:focus", focus_ring()),
        ("profile_zap_icon", square(16.0)),
        ("profile_zap_text", label()),
        ("profile_zap_small", profile_zap.pad([6.0, 12.0, 6.0, 12.0])),
        ("profile_zap_small_text", label_small()),
        (
            "profile_about",
            part()
                .margin([16.0, 0.0, 0.0, 0.0])
                .pad([0.0, 32.0, 0.0, 32.0]),
        ),
        (
            "profile_about_small",
            part()
                .margin([16.0, 0.0, 0.0, 0.0])
                .pad([0.0, 16.0, 0.0, 16.0]),
        ),
        ("profile_about_text", prose().lines(4).color(LAYER_5)),
        (
            "profile_lower",
            gap_y(32.0).max_width(1560.0).pad([0.0, 32.0, 64.0, 32.0]),
        ),
        (
            "profile_lower_small",
            gap_y(32.0).pad([0.0, 16.0, 64.0, 16.0]),
        ),
        ("profile_stats", ruled().pad([24.0, 0.0, 24.0, 0.0])),
        ("profile_stat_line", part().gap([12.0, 40.0])),
        ("profile_stat_label", note()),
        ("profile_stat_value", profile_stat_value),
        (
            "profile_stat_value_sats",
            profile_stat_value.color(c.primary),
        ),
        (
            "profile_live",
            part()
                .hit(44.0)
                .pad([12.0, 12.0, 12.0, 12.0])
                .gap([16.0, 16.0])
                .radius(16.0)
                .fill(c.primary.alpha(0.05))
                .line(c.primary.alpha(0.4))
                .line_width(1.0),
        ),
        ("profile_live:hover", part().fill(c.primary.alpha(0.1))),
        ("profile_live:focus", focus_ring()),
        (
            "profile_live_thumb",
            part().radius(12.0).fill(LAYER_1).clip(true),
        ),
        ("profile_live_info", gap_y(4.0)),
        ("profile_live_flag", gap_x(8.0)),
        ("profile_live_dot", live_dot(c.primary)),
        ("profile_live_flag_text", small_strong()),
        (
            "profile_live_title",
            profile_name.size(24.0).weight(700).leading(1.3333),
        ),
        ("profile_live_sub", note()),
        (
            "profile_watch",
            part()
                .hit(44.0)
                .pad([10.0, 16.0, 10.0, 16.0])
                .margin([0.0, 8.0, 0.0, 0.0])
                .radius(12.0)
                .fill(c.primary)
                .color(ON_PRIMARY),
        ),
        (
            "profile_watch_small",
            part()
                .hit(44.0)
                .pad([10.0, 16.0, 10.0, 16.0])
                .radius(12.0)
                .fill(c.primary)
                .color(ON_PRIMARY),
        ),
        ("profile_watch_text", prose().weight(600)),
        ("profile_columns", gap_x(32.0)),
        ("profile_columns_stacked", gap_y(32.0)),
        ("profile_main", gap_y(24.0)),
        ("profile_past", gap_y(4.0)),
        ("profile_past_date", note()),
        (
            "profile_empty",
            bordered()
                .pad([40.0, 24.0, 40.0, 24.0])
                .radius(16.0)
                .line_dash([3.0, 3.0]),
        ),
        ("profile_empty_text", body_muted().lines(2)),
        ("profile_aside", part().width(340.0)),
        (
            "profile_panel",
            bordered().radius(16.0).fill(LAYER_1).clip(true),
        ),
        (
            "profile_panel_title",
            ruled().height(46.0).pad([3.0, 16.0, 0.0, 16.0]),
        ),
        (
            "profile_panel_heading",
            part().size(15.0).weight(600).leading(1.15).color(TEXT),
        ),
        ("profile_panel_empty", part().pad([16.0, 16.0, 16.0, 16.0])),
        (
            "profile_supporter",
            ruled()
                .hit(44.0)
                .height(49.0)
                .pad([0.0, 16.0, 1.0, 16.0])
                .gap([0.0, 12.0]),
        ),
        (
            "profile_supporter_last",
            gap_x(12.0)
                .hit(44.0)
                .height(48.0)
                .pad([0.0, 16.0, 0.0, 16.0]),
        ),
        ("profile_rank", note().tabular(true)),
        ("profile_supporter_who", gap_x(8.0).clip(true)),
        (
            "profile_supporter_picture",
            part().radius(14.0).fill(LAYER_1),
        ),
        ("profile_supporter_name", body_medium().lines(1)),
        ("profile_supporter_sats", gap_x(4.0)),
        ("profile_supporter_icon", square(12.0).color(c.primary)),
        (
            "profile_supporter_sats_text",
            prose().weight(600).tabular(true).color(c.primary),
        ),
    ]
}
