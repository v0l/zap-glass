use glass_bench::ui::parts::PartStyle;

use super::kit::{BLACK, Build, LAYER_2, LAYER_4, SIGNAL, TEXT, focus, gap_x, part, rgb, square};

pub fn parts() -> Vec<(&'static str, PartStyle)> {
    vec![
        ("emoji_picker", part().radius(10.0).fill(rgb(0x151617))),
        (
            "emoji_tabs",
            part().height(40.0).pad([0.0, 12.0, 0.0, 12.0]),
        ),
        ("emoji_tab", part().height(40.0)),
        (
            "emoji_tab:selected",
            part().line(SIGNAL).line_edges([0.0, 0.0, 3.0, 0.0]),
        ),
        ("emoji_tab:focus", focus()),
        ("emoji_tab_icon", square(18.0).color(LAYER_4)),
        ("emoji_tab_icon_on", square(18.0).color(SIGNAL)),
        ("emoji_search", part().pad([12.0, 6.0, 0.0, 12.0])),
        (
            "emoji_search_box",
            gap_x(8.0)
                .height(36.0)
                .pad([0.0, 10.0, 0.0, 10.0])
                .radius(10.0)
                .fill(BLACK),
        ),
        (
            "emoji_search_box:focus",
            part().line(SIGNAL).line_width(1.0),
        ),
        ("emoji_search_icon", square(16.0).color(LAYER_4)),
        ("emoji_tone", square(30.0).hit(30.0).radius(999.0)),
        ("emoji_tone:focus", focus()),
        (
            "emoji_tone_0",
            square(16.0).radius(999.0).fill(rgb(0xffc93a)),
        ),
        (
            "emoji_tone_1",
            square(16.0).radius(999.0).fill(rgb(0xffdab7)),
        ),
        (
            "emoji_tone_2",
            square(16.0).radius(999.0).fill(rgb(0xe7b98f)),
        ),
        (
            "emoji_tone_3",
            square(16.0).radius(999.0).fill(rgb(0xc88c61)),
        ),
        (
            "emoji_tone_4",
            square(16.0).radius(999.0).fill(rgb(0xa46134)),
        ),
        (
            "emoji_tone_5",
            square(16.0).radius(999.0).fill(rgb(0x5d4437)),
        ),
        (
            "emoji_search_field",
            part().height(24.0).size(15.0).leading(1.5).color(TEXT),
        ),
        (
            "emoji_title",
            part().height(28.0).pad([0.0, 18.0, 0.0, 18.0]),
        ),
        (
            "emoji_heading",
            part().size(16.0).weight(500).leading(1.25).color(TEXT),
        ),
        ("emoji_grid", part().pad([0.0, 16.0, 0.0, 12.0])),
        ("emoji_cell", part().height(36.0).radius(8.0)),
        ("emoji_cell:hover", part().fill(LAYER_2)),
        ("emoji_cell:focus", focus()),
        ("emoji_native", part().size(22.0).leading(1.2).color(TEXT)),
        ("emoji_custom", square(24.0)),
    ]
}
