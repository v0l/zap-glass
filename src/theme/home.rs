use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, Build, DISPLAY, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5, ON_PRIMARY, TEXT,
    body_muted, bordered, display, focus, focus_ring, gap_x, gap_y, live_dot, note, part, prose,
    ruled, small, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let person_dot = square(8.0).radius(4.0).fill(c.primary);
    let stat_panel = bordered().hit(44.0).radius(16.0).fill(LAYER_1).clip(true);
    let page_title_text = display(32.0, 800).leading(1.1).tracking(-0.015).color(TEXT);
    vec![
        (
            "people_title",
            note().weight(600).margin([0.0, 10.0, 6.0, 10.0]),
        ),
        (
            "person_row",
            gap_x(10.0)
                .hit(44.0)
                .pad([6.0, 10.0, 6.0, 10.0])
                .radius(8.0),
        ),
        ("person_row:hover", part().fill(LAYER_2)),
        ("person_row:focus", focus_ring()),
        ("person_picture", square(28.0).radius(14.0).fill(LAYER_3)),
        ("person_text", part().size(15.0).color(TEXT)),
        ("person_dot", person_dot),
        ("page_scroll", part().clip(true)),
        (
            "page",
            gap_y(32.0).max_width(1560.0).pad([28.0, 32.0, 28.0, 32.0]),
        ),
        (
            "page_small",
            gap_y(32.0).max_width(1560.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        ("showcase", part().gap([20.0, 20.0])),
        ("showcase_aside", part().width(340.0)),
        ("empty", part().size(16.0).color(LAYER_4)),
        ("hero", part().hit(44.0).radius(16.0)),
        ("hero:focus", focus_ring()),
        ("hero_picture", part().radius(16.0).fill(LAYER_1)),
        (
            "hero_shade",
            part()
                .radius(16.0)
                .stops([LAYER_0.alpha(0.0), LAYER_0.alpha(0.3), LAYER_0.alpha(0.95)])
                .angle(180.0),
        ),
        ("hero_body", gap_x(16.0).pad([0.0, 28.0, 24.0, 28.0])),
        ("hero_body_small", gap_x(16.0).pad([0.0, 20.0, 16.0, 20.0])),
        ("hero_flag", gap_x(8.0).margin([0.0, 0.0, 1.0, 0.0])),
        ("hero_dot", live_dot(c.primary)),
        ("hero_flag_text", small_strong()),
        (
            "hero_title",
            display(26.0, 800)
                .leading(1.02)
                .tracking(-0.015)
                .lines(3)
                .max_ch(20.0)
                .margin([8.0, 0.0, 8.0, 0.0])
                .color(TEXT),
        ),
        ("hero_meta", gap_x(16.0)),
        ("hero_meta_text", part().size(16.0).color(LAYER_5)),
        (
            "hero_button",
            part()
                .hit(44.0)
                .pad([10.0, 16.0, 10.0, 16.0])
                .radius(12.0)
                .fill(c.primary)
                .color(ON_PRIMARY),
        ),
        ("hero_button:hover", part().fill(c.bright)),
        ("hero_button:focus", focus_ring()),
        ("hero_button_text", part().size(16.0).weight(600)),
        ("stat_panel", stat_panel),
        ("stat_panel_short", stat_panel.max_height(340.0)),
        ("stat_head", ruled().pad([16.0, 18.0, 12.0, 18.0])),
        (
            "stat_label",
            part().size(15.0).weight(600).leading(1.15).color(LAYER_4),
        ),
        (
            "stat_total",
            part().height(41.0).margin([0.0, 0.0, 1.5, 0.0]),
        ),
        (
            "stat_total_text",
            display(34.0, 800)
                .leading(1.25)
                .tracking(-0.015)
                .tabular(true)
                .color(TEXT),
        ),
        (
            "stat_unit",
            display(16.0, 500)
                .leading(1.1875)
                .tracking(-0.0319)
                .margin([17.0, 0.0, 0.0, 4.0])
                .color(c.primary),
        ),
        ("stat_row", ruled().pad([11.0, 18.0, 11.0, 18.0])),
        ("stat_row_last", part().pad([11.0, 18.0, 12.0, 18.0])),
        ("stat_line", gap_x(12.0)),
        ("stat_who", part().size(16.0).weight(600).color(TEXT)),
        (
            "stat_value",
            part().size(16.0).weight(600).tabular(true).color(c.primary),
        ),
        ("stat_note", note()),
        ("tab_strip", part().height(38.0)),
        ("tab_rule", part().height(1.0).fill(LAYER_3)),
        ("tab_scroll", part().clip(true)),
        ("tab_row", gap_x(24.0)),
        (
            "tab",
            part()
                .hit(44.0)
                .pad([0.0, 0.0, 12.0, 0.0])
                .line_edges([0.0, 0.0, 2.0, 0.0])
                .color(LAYER_4),
        ),
        ("tab:selected", part().line(c.primary).color(TEXT)),
        ("tab:hover", part().color(TEXT)),
        ("tab:focus", focus()),
        ("tab_text", part().size(16.0).weight(500)),
        ("page_title_text", page_title_text),
        (
            "page_search",
            gap_x(16.0)
                .height(48.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        (
            "page_search_field",
            part().hit(44.0).height(24.0).size(16.0).color(TEXT),
        ),
        (
            "page_title_hash",
            part()
                .family(DISPLAY)
                .weight(800)
                .leading(1.1)
                .tracking(-0.015)
                .color(c.primary),
        ),
        ("section_title", part().pad([16.0, 0.0, 0.0, 0.0])),
        (
            "section_title_text",
            display(22.0, 700)
                .leading(1.15)
                .tracking(-0.015)
                .color(TEXT),
        ),
        ("popular_section", gap_y(12.0)),
        ("popular_heading", gap_x(8.0)),
        ("popular_icon", square(14.0).color(c.primary)),
        (
            "popular_title",
            note().family("Instrument Sans").weight(600).tracking(0.025),
        ),
        ("popular_row", gap_x(12.0)),
        (
            "popular",
            bordered()
                .pad([8.0, 16.0, 8.0, 8.0])
                .gap([0.0, 12.0])
                .radius(12.0)
                .fill(LAYER_0.alpha(0.0)),
        ),
        (
            "popular_picture",
            part().hit(44.0).radius(18.0).fill(LAYER_1),
        ),
        (
            "popular_name",
            part()
                .size(16.0)
                .weight(600)
                .leading(1.25)
                .max_width(173.3)
                .lines(1)
                .color(TEXT),
        ),
        ("popular_sats", small().color(c.primary)),
        ("page_section", gap_y(20.0)),
        ("page_note", body_muted()),
        ("head", gap_x(28.0)),
        ("head_small", gap_x(20.0)),
        ("head_cover", part().radius(12.0).fill(LAYER_1)),
        ("head_picture", part().radius(12.0)),
        ("head_text", gap_y(8.0)),
        ("head_title", page_title_text.size(44.0)),
        ("head_title_small", page_title_text.size(28.0)),
        ("head_line", part().gap([4.0, 16.0])),
        ("head_live", gap_x(8.0)),
        ("head_dot", person_dot),
        ("head_meta", prose().color(LAYER_5)),
        ("page_head", gap_y(4.0)),
        (
            "page_subtitle",
            body_muted().family("Instrument Sans").weight(400).lines(4),
        ),
    ]
}
