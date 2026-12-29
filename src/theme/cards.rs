use glasswork::ui::parts::PartStyle;

use super::kit::{
    Accent, Build, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4, TEXT, WHITE, body_medium,
    body_muted, dimmed, display, focus_ring, gap_x, gap_y, label, label_small, note, part, rgb,
    small, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let video_filter = part()
        .hit(44.0)
        .height(32.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(16.0)
        .fill(LAYER_1);
    let video_filter_small = part()
        .hit(44.0)
        .height(26.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(13.0)
        .fill(LAYER_1);
    let tag = gap_x(6.0)
        .pad([2.0, 8.0, 2.0, 8.0])
        .radius(6.0)
        .fill(LAYER_0.alpha(0.8))
        .color(TEXT);
    vec![
        ("video_link_avatar", part().hit(44.0)),
        ("cards", part().gap([28.0, 20.0])),
        ("card", gap_y(12.0).hit(44.0).radius(12.0)),
        ("card:focus", focus_ring()),
        ("card_media", part().radius(12.0)),
        ("card_picture", part().radius(12.0).fill(LAYER_1)),
        ("card_placeholder", part().width(60.0).color(LAYER_3)),
        ("card_edge", part().radius(12.0)),
        (
            "card_edge:hover",
            part().outline(LAYER_3).outline_width(2.0),
        ),
        ("card_tags", gap_x(8.0).pad([10.0, 10.0, 10.0, 10.0])),
        ("card_text", gap_y(4.0)),
        (
            "card_title",
            display(19.0, 700)
                .leading(1.25)
                .tracking(-0.015)
                .lines(2)
                .color(TEXT),
        ),
        ("card_by", part().hit(45.0).size(14.5).color(TEXT)),
        ("card_note", part().size(14.5).color(LAYER_4)),
        ("video_page", part().pad([16.0, 16.0, 16.0, 16.0])),
        (
            "video_heading",
            display(26.0, 700)
                .leading(1.15)
                .tracking(-0.015)
                .color(TEXT),
        ),
        ("video_filters", gap_x(8.0).pad([24.0, 0.0, 16.0, 0.0])),
        ("video_filter", video_filter),
        (
            "list_tools",
            part().gap([8.0, 8.0]).pad([0.0, 0.0, 16.0, 0.0]),
        ),
        (
            "list_select",
            gap_x(8.0)
                .hit(44.0)
                .height(44.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("list_select:focus", focus_ring()),
        ("video_filter_off", video_filter.fill(LAYER_1.alpha(0.5))),
        ("video_filter_small", video_filter_small),
        (
            "video_filter_small_off",
            video_filter_small.fill(LAYER_1.alpha(0.5)),
        ),
        ("video_filter_text", label().color(TEXT)),
        ("video_filter_off_text", label().color(TEXT.alpha(0.5))),
        ("video_filter_small_text", label_small().color(TEXT)),
        (
            "video_filter_small_off_text",
            label_small().color(TEXT.alpha(0.5)),
        ),
        ("video_filter:hover", dimmed()),
        ("video_filter:focus", focus_ring()),
        ("video_filter_off:hover", dimmed()),
        ("video_filter_off:focus", focus_ring()),
        ("video_filter_small:hover", dimmed()),
        ("video_filter_small:focus", focus_ring()),
        ("video_filter_small_off:hover", dimmed()),
        ("video_filter_small_off:focus", focus_ring()),
        ("video_card", gap_y(8.0).hit(44.0).radius(12.0)),
        ("video_card:focus", focus_ring()),
        ("video_media", part().radius(12.0)),
        ("video_picture", part().radius(12.0).fill(LAYER_1)),
        ("video_placeholder", part().width(60.0).color(WHITE)),
        ("video_tags", part().pad([8.0, 8.0, 8.0, 8.0])),
        (
            "video_duration",
            part()
                .pad([4.0, 8.0, 4.0, 8.0])
                .radius(8.0)
                .fill(LAYER_2.alpha(0.6)),
        ),
        ("video_duration_text", small().color(TEXT)),
        ("video_info", gap_x(12.0)),
        ("video_title", body_medium().lines(3)),
        ("video_host", body_muted().hit(45.0)),
        ("video_by", body_muted()),
        ("tag", tag),
        ("tag_text", part().size(13.0).weight(600)),
        (
            "tag_plain",
            part()
                .pad([2.0, 8.0, 2.0, 8.0])
                .radius(6.0)
                .fill(LAYER_0.alpha(0.8))
                .color(TEXT),
        ),
        ("tag_plain_text", part().size(13.0).weight(600)),
        ("tag_sats", tag.color(c.primary)),
        ("tag_sats_text", part().size(13.0).weight(600).tabular(true)),
        ("tag_dot", square(7.0).radius(3.5).fill(c.primary)),
        ("tag_icon", square(12.0)),
        ("covers", part().gap([16.0, 16.0])),
        ("cover_card", gap_y(8.0).hit(44.0)),
        ("cover_card:focus", focus_ring()),
        ("cover_plain", part().radius(12.0).fill(LAYER_1)),
        (
            "cover_gambling",
            part()
                .radius(12.0)
                .stops([rgb(0xed4264), rgb(0xf5928d), rgb(0xffedbc)])
                .angle(90.0),
        ),
        (
            "cover_science-and-technology",
            part()
                .radius(12.0)
                .stops([rgb(0xa8c0ff), rgb(0x7375ca), rgb(0x3f2b96)])
                .angle(90.0),
        ),
        ("cover_picture", part().radius(12.0)),
        ("cover_tags", part().pad([10.0, 10.0, 10.0, 10.0])),
        (
            "cover_title",
            part()
                .size(16.0)
                .weight(600)
                .leading(1.25)
                .lines(2)
                .color(TEXT),
        ),
        ("cover_note", note()),
    ]
}
