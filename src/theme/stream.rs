use glasswork::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, GREY_EE, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_5,
    ON_PRIMARY, TEXT, WARNING, WHITE, WHITE_20, body, bordered, dimmed, display, focus, gap_x,
    gap_y, label, label_small, live_dot, note, part, prose, rgb, ruled, small, small_strong,
    square,
};

fn age_button(height: f32) -> PartStyle {
    part()
        .hit(44.0)
        .height(height)
        .radius(999.0)
        .pad([0.0, 12.0, 0.0, 12.0])
}

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let stream_bar_title = display(16.0, 700)
        .leading(1.25)
        .tracking(-0.015)
        .lines(1)
        .color(TEXT);
    let stream_bar_zap = gap_x(8.0)
        .hit(44.0)
        .height(28.0)
        .pad([0.0, 10.0, 0.0, 10.0])
        .radius(999.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let summary_title = display(24.0, 700)
        .leading(1.3333)
        .tracking(-0.015)
        .color(TEXT);
    let summary_panel_title = ruled().height(41.0).pad([0.0, 16.0, 1.0, 16.0]);
    let summary_panel_heading = small_strong();
    let stream_follow = gap_x(8.0)
        .hit(44.0)
        .height(36.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(999.0)
        .fill(BUTTON_NEUTRAL)
        .color(WHITE);
    vec![
        ("stream_page", gap_x(24.0).pad([24.0, 24.0, 24.0, 24.0])),
        ("stream_column", gap_y(20.0)),
        ("stream_info", gap_y(20.0)),
        ("stream_heading", gap_y(12.0)),
        ("age_gate", gap_y(16.0).fill(LAYER_0)),
        ("age_logo", part().width(50.0).height(34.84).color(TEXT)),
        (
            "age_title",
            display(32.0, 800)
                .leading(1.1)
                .tracking(-0.015)
                .color(TEXT)
                .lines(3),
        ),
        (
            "age_heading",
            display(26.0, 700)
                .leading(1.15)
                .tracking(-0.015)
                .color(TEXT),
        ),
        ("age_buttons", gap_x(12.0)),
        ("age_yes", age_button(32.0).fill(WARNING)),
        ("age_yes:hover", dimmed()),
        ("age_yes:focus", focus()),
        ("age_yes_small", age_button(26.0).fill(WARNING)),
        ("age_yes_small:hover", dimmed()),
        ("age_yes_small:focus", focus()),
        ("age_no", age_button(32.0).fill(LAYER_1)),
        ("age_no:hover", dimmed()),
        ("age_no:focus", focus()),
        ("age_no_small", age_button(26.0).fill(LAYER_1)),
        ("age_no_small:hover", dimmed()),
        ("age_no_small:focus", focus()),
        ("age_button_text", label().color(TEXT)),
        ("age_button_small_text", label_small().color(TEXT)),
        ("stream_player", part().radius(16.0)),
        ("stream_player_flush", part().radius(0.0)),
        (
            "stream_player_title",
            part().pad([8.0, 16.0, 8.0, 16.0]).color(TEXT),
        ),
        (
            "stream_player_title_text",
            part().size(18.0).weight(600).leading(1.5556).lines(2),
        ),
        (
            "stream_bar",
            part().height(44.0).fill(LAYER_0.alpha(0.7)).color(GREY_EE),
        ),
        ("stream_button", part().hit(44.0).width(24.0).height(44.0)),
        ("stream_button:focus", focus()),
        ("stream_button_icon", square(24.0)),
        (
            "stream_fullscreen",
            part().hit(44.0).width(26.0).height(44.0),
        ),
        ("stream_fullscreen:focus", focus()),
        ("stream_fullscreen_icon", part().width(26.0).height(24.0)),
        ("stream_rendition_idle", part().width(24.0).height(44.0)),
        ("stream_pip", part().width(28.0).height(44.0)),
        (
            "stream_rate",
            gap_x(4.0).hit(44.0).width(48.7).height(44.0).color(GREY_EE),
        ),
        ("stream_rate_text", label_small().color(GREY_EE)),
        (
            "stream_time",
            part().width(76.5).height(44.0).color(GREY_EE),
        ),
        (
            "stream_time_text",
            part().size(14.0).weight(400).leading(1.0).color(GREY_EE),
        ),
        (
            "stream_bar_row",
            gap_x(12.0).margin([32.0, 16.0, 12.0, 16.0]),
        ),
        (
            "stream_bar_picture",
            square(36.0).hit(44.0).radius(999.0).fill(LAYER_1),
        ),
        ("stream_bar_title", stream_bar_title),
        ("stream_bar_sub", note().weight(400).lines(1)),
        ("stream_bar_zap", stream_bar_zap),
        ("stream_bar_zap:focus", focus()),
        ("stream_bar_zap:hover", dimmed()),
        ("stream_bar_zap_icon", square(16.0)),
        ("stream_bar_zap_text", label()),
        ("summary_page", gap_y(16.0)),
        ("summary_head", gap_y(4.0)),
        ("summary_title", summary_title),
        ("summary_text", prose().lines(1000).color(LAYER_5)),
        ("summary_stats", part().gap([12.0, 40.0])),
        ("summary_label", note()),
        ("summary_value", summary_title.weight(800).tabular(true)),
        (
            "summary_zapped",
            summary_title.weight(800).tabular(true).color(c.primary),
        ),
        ("summary_chart", part().height(200.0)),
        ("summary_panels", part().gap([12.0, 12.0])),
        ("summary_panel", bordered().fill(LAYER_0).radius(12.0)),
        ("summary_panel_title", summary_panel_title),
        ("summary_panel_heading", summary_panel_heading),
        (
            "summary_row",
            gap_x(12.0).height(40.0).pad([0.0, 16.0, 0.0, 16.0]),
        ),
        ("summary_row_ruled", summary_panel_title.gap([0.0, 12.0])),
        ("summary_who", gap_x(8.0)),
        ("summary_face", square(24.0).radius(12.0).fill(LAYER_1)),
        ("summary_name", small().weight(500).color(TEXT)),
        ("summary_count", small().color(LAYER_5)),
        ("summary_sats", small().weight(600).color(c.primary)),
        (
            "stream_live_edge",
            gap_x(7.0).hit(44.0).width(51.4).pad([0.0, 0.0, 0.0, 2.0]),
        ),
        (
            "stream_edge_dot",
            square(8.0).radius(4.0).fill(rgb(0xff0000)),
        ),
        (
            "stream_edge_text",
            part().size(14.0).weight(700).leading(1.0),
        ),
        ("stream_range", part().pad([0.0, 10.0, 0.0, 10.0])),
        ("stream_seek", part().width(100.0).pad([0.0, 5.5, 0.0, 5.5])),
        ("stream_seek_track", part().hit(44.0).height(44.0)),
        (
            "stream_track_ahead",
            part().height(4.0).radius(2.0).fill(WHITE_20),
        ),
        ("stream_volume", part().width(100.0).hit(44.0)),
        (
            "stream_menu",
            part()
                .pad([4.0, 4.0, 4.0, 4.0])
                .margin([0.0, 8.0, 4.0, 0.0])
                .radius(8.0)
                .fill(LAYER_2)
                .color(TEXT),
        ),
        (
            "stream_option",
            part()
                .hit(44.0)
                .height(32.0)
                .pad([0.0, 12.0, 0.0, 12.0])
                .radius(6.0),
        ),
        ("stream_option:focus", focus()),
        ("stream_option:selected", part().fill(LAYER_3)),
        ("stream_option_text", small()),
        (
            "stream_speed_value",
            part().size(24.0).weight(700).leading(1.3333),
        ),
        (
            "stream_speed_step",
            part()
                .hit(44.0)
                .width(32.0)
                .height(32.0)
                .radius(16.0)
                .fill(LAYER_3),
        ),
        ("stream_speed_step:focus", focus()),
        ("stream_speed_sign", label()),
        (
            "stream_speed_track",
            part().hit(44.0).height(44.0).margin([0.0, 8.0, 0.0, 8.0]),
        ),
        (
            "stream_speed_preset",
            part().width(48.0).height(32.0).radius(16.0).fill(LAYER_3),
        ),
        ("stream_speed_preset:selected", part().fill(LAYER_5)),
        ("stream_speed_chosen_text", small().color(LAYER_0)),
        ("stream_speed_normal", part().size(12.0).leading(1.3333)),
        ("stream_meta", part().gap([4.0, 16.0])),
        ("stream_status", gap_x(8.0)),
        ("stream_status_dot", live_dot(c.primary)),
        ("stream_status_text", summary_panel_heading),
        (
            "stream_watching",
            gap_x(6.0)
                .pad([2.0, 10.0, 2.0, 10.0])
                .radius(999.0)
                .fill(LAYER_2)
                .color(c.primary),
        ),
        ("stream_watching_text", summary_panel_heading.tabular(true)),
        (
            "share_menu",
            bordered()
                .pad([12.0, 0.0, 12.0, 0.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("stream_watching_icon", square(14.0)),
        ("stream_clock", note().weight(400).tabular(true)),
        (
            "stream_title",
            stream_bar_title.size(30.0).weight(800).lines(3),
        ),
        ("stream_owner", gap_x(16.0)),
        ("stream_host", gap_x(12.0)),
        ("stream_identity", gap_x(8.0)),
        (
            "stream_host_picture",
            square(44.0).radius(22.0).fill(LAYER_1),
        ),
        (
            "stream_host_name",
            part().size(18.0).weight(600).leading(1.5556).color(TEXT),
        ),
        ("stream_actions", gap_x(8.0)),
        ("stream_follow", stream_follow),
        ("stream_follow:focus", focus()),
        ("stream_follow:hover", dimmed()),
        ("stream_follow_icon", square(20.0)),
        ("stream_follow_text", label()),
        ("stream_share", stream_follow),
        ("stream_share:focus", focus()),
        ("stream_share:hover", dimmed()),
        ("stream_share_icon", square(20.0)),
        ("stream_share_text", label()),
        (
            "stream_zap",
            stream_bar_zap.height(32.0).pad([0.0, 12.0, 0.0, 12.0]),
        ),
        ("stream_zap:focus", focus()),
        ("stream_zap:hover", dimmed()),
        ("stream_zap_icon", square(16.0)),
        ("stream_zap_text", label()),
        (
            "stream_about",
            bordered()
                .clip(true)
                .pad([16.0, 16.0, 16.0, 16.0])
                .gap([12.0, 0.0])
                .radius(16.0)
                .fill(LAYER_1),
        ),
        ("stream_about:focus", focus()),
        (
            "stream_summary_line",
            part()
                .height(24.0)
                .clip(true)
                .margin([0.0, -24.0, 0.0, 0.0]),
        ),
        ("stream_summary", body()),
        ("stream_summary_open", body().lines(40)),
        (
            "stream_more",
            prose().color(c.primary).margin([0.0, 0.0, 0.0, 4.0]),
        ),
        ("stream_tags", part().gap([8.0, 8.0])),
        (
            "stream_tag",
            part()
                .hit(44.0)
                .pad([4.0, 8.0, 4.0, 8.0])
                .radius(8.0)
                .fill(LAYER_2),
        ),
        ("stream_tag_text", summary_panel_heading),
    ]
}
