use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, LAYER_1, LAYER_2, LAYER_4, LAYER_5, ON_PRIMARY, TEXT, WARNING,
    WHITE, body, display, focus, gap_x, gap_y, label, label_small, note, part, small,
};

const GOOD: glass_bench::Color = super::kit::rgba(0x22c55e33);
const GOOD_LINE: glass_bench::Color = super::kit::rgba(0x22c55e80);
const REMOVE: glass_bench::Color = super::kit::rgb(0xfb2c36);

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let tab = part()
        .hit(44.0)
        .height(36.0)
        .pad([4.0, 12.0, 10.0, 12.0])
        .line(LAYER_2)
        .line_edges([0.0, 0.0, 0.0, 0.0]);
    let tab_text = small().weight(600).color(LAYER_4);
    let button = part()
        .hit(44.0)
        .height(32.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(999.0)
        .fill(LAYER_2);
    let primary = button.fill(c.primary);
    let neutral = button.fill(BUTTON_NEUTRAL);
    let list = part()
        .line(LAYER_2)
        .line_width(1.0)
        .radius(12.0)
        .pad([1.0, 1.0, 1.0, 1.0]);
    let row = gap_x(12.0)
        .pad([10.0, 16.0, 10.0, 16.0])
        .line(LAYER_2)
        .line_edges([0.0, 0.0, 1.0, 0.0]);
    let show = gap_y(12.0)
        .pad([12.0, 12.0, 12.0, 12.0])
        .line(LAYER_2)
        .line_edges([0.0, 0.0, 1.0, 0.0]);
    let good = part()
        .pad([12.0, 12.0, 12.0, 12.0])
        .radius(12.0)
        .fill(GOOD)
        .line(GOOD_LINE)
        .line_width(1.0);
    let mut out = vec![
        ("dash_tabs", part().pad([0.0, 4.0, 0.0, 4.0]).height(37.0)),
        (
            "dash_tab_rule",
            part().line(LAYER_2).line_edges([0.0, 0.0, 1.0, 0.0]),
        ),
        ("dash_tab_row", gap_x(4.0)),
        ("dash_tab", tab),
        ("dash_tab:focus", focus()),
        (
            "dash_tab_on",
            tab.line(c.primary).line_edges([0.0, 0.0, 2.0, 0.0]),
        ),
        ("dash_tab_on:focus", focus()),
        ("dash_tab_text", tab_text),
        ("dash_tab_on_text", tab_text.color(TEXT)),
        ("dash_body", gap_y(20.0).pad([10.0, 0.0, 0.0, 0.0])),
        ("dash_body_tight", gap_y(16.0).pad([10.0, 0.0, 0.0, 0.0])),
        ("dash_section", gap_y(12.0)),
        ("dash_form", gap_y(8.0)),
        ("dash_heading", small().weight(600).color(LAYER_4)),
        ("dash_text", small().lines(4).color(LAYER_5)),
        ("dash_note", note()),
        (
            "dash_small",
            part().size(12.0).leading(1.3333).lines(4).color(LAYER_4),
        ),
        ("dash_label", note().weight(500)),
        ("dash_input", gap_y(4.0)),
        ("dash_error", small().lines(3).color(WARNING)),
        ("dash_empty", note().lines(3)),
        ("dash_list", list),
        ("dash_row", row),
        ("dash_row_last", row.line_edges([0.0, 0.0, 0.0, 0.0])),
        ("dash_row_name", body()),
        ("dash_button", button),
        ("dash_button:focus", focus()),
        ("dash_button_text", label().color(TEXT)),
        ("dash_danger", button),
        ("dash_danger:focus", focus()),
        ("dash_danger_text", label().color(WARNING)),
        ("dash_accent", primary),
        ("dash_accent:focus", focus()),
        ("dash_accent_text", label().color(ON_PRIMARY)),
        ("dash_primary", primary),
        ("dash_primary:focus", focus()),
        ("dash_primary_text", label().color(ON_PRIMARY)),
        ("dash_primary_off", primary.alpha(0.2)),
        ("dash_primary_off_text", label().color(LAYER_1)),
        ("dash_neutral", neutral),
        ("dash_neutral:focus", focus()),
        ("dash_neutral_text", label().color(WHITE)),
        ("dash_neutral_off", neutral.alpha(0.2)),
        ("dash_neutral_off_text", label().color(WHITE.alpha(0.2))),
        ("dash_remove", neutral.fill(REMOVE)),
        ("dash_remove:focus", focus()),
        ("dash_remove_text", label().color(WHITE)),
        (
            "dash_tip",
            part()
                .pad([10.0, 12.0, 10.0, 12.0])
                .radius(12.0)
                .fill(LAYER_1),
        ),
        ("dash_tip_name", small().weight(700).color(TEXT)),
        ("dash_head", gap_x(12.0)),
        ("dash_title", display(18.0, 700).leading(1.5556).color(TEXT)),
        ("dash_show", show),
        ("dash_show_last", show.line_edges([0.0, 0.0, 0.0, 0.0])),
        ("dash_show_name", body().weight(600)),
        ("dash_copy", gap_y(6.0)),
        ("dash_actions", gap_x(8.0)),
        (
            "dash_pill",
            part().pad([4.0, 8.0, 4.0, 8.0]).radius(8.0).fill(LAYER_2),
        ),
        ("dash_pill_text", small().weight(600).color(TEXT)),
        ("dash_good", good),
        ("dash_good_text", body().lines(3)),
        ("dash_link", part().hit(44.0)),
        ("dash_link_text", small().color(c.primary)),
    ];
    let compact = button.height(26.0).pad([6.0, 12.0, 6.0, 12.0]);
    let dim = compact.alpha(0.2);
    let text = label_small();
    out.extend([
        ("dash_button_small", compact),
        ("dash_button_small:focus", focus()),
        ("dash_button_small_text", text.color(TEXT)),
        ("dash_danger_small", compact),
        ("dash_danger_small:focus", focus()),
        ("dash_danger_small_text", text.color(WARNING)),
        ("dash_accent_small", compact.fill(c.primary)),
        ("dash_accent_small:focus", focus()),
        ("dash_accent_small_text", text.color(ON_PRIMARY)),
        ("dash_primary_small", compact.fill(c.primary)),
        ("dash_primary_small:focus", focus()),
        ("dash_primary_small_text", text.color(ON_PRIMARY)),
        ("dash_primary_off_small", dim.fill(c.primary)),
        ("dash_primary_off_small_text", text.color(LAYER_1)),
        ("dash_neutral_small", compact.fill(BUTTON_NEUTRAL)),
        ("dash_neutral_small:focus", focus()),
        ("dash_neutral_small_text", text.color(WHITE)),
        ("dash_neutral_off_small", dim.fill(BUTTON_NEUTRAL)),
        ("dash_neutral_off_small_text", text.color(WHITE.alpha(0.2))),
        ("dash_remove_small", compact.fill(REMOVE)),
        ("dash_remove_small:focus", focus()),
        ("dash_remove_small_text", text.color(WHITE)),
    ]);
    out
}
