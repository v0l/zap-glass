use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, DISPLAY, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5,
    ON_PRIMARY, TEXT, WARNING, WHITE, body, body_medium, bordered, dimmed, display, focus,
    focus_ring, gap_x, gap_y, label, label_small, note, part, prose, ruled, small, square,
};
use super::{ACCENTS, hex};

pub fn dots() -> impl Iterator<Item = (String, PartStyle)> {
    ACCENTS.iter().enumerate().map(|(i, accent)| {
        let fill = hex(accent).expect("an accent is a #rrggbb colour");
        (
            format!("settings_dot_{i}"),
            square(32.0).radius(16.0).fill(fill),
        )
    })
}

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let settings_copy_button = gap_x(8.0)
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(16.0)
        .fill(BUTTON_NEUTRAL)
        .color(WHITE);
    let settings_connect = gap_x(8.0)
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(20.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let settings_connect_off = gap_x(8.0)
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(20.0)
        .fill(c.primary.alpha(0.2));
    vec![
        (
            "settings_page",
            gap_y(20.0).max_width(760.0).pad([24.0, 24.0, 24.0, 24.0]),
        ),
        (
            "settings_page_small",
            gap_y(20.0).max_width(760.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        (
            "settings_title",
            part()
                .family(DISPLAY)
                .weight(800)
                .leading(1.25)
                .tracking(-0.015)
                .color(TEXT),
        ),
        ("settings_tabs", part().height(36.0)),
        ("settings_tab_rule", part().height(1.0).fill(LAYER_3)),
        ("settings_tab_row", gap_x(4.0)),
        (
            "settings_tab",
            part()
                .hit(44.0)
                .pad([4.0, 12.0, 10.0, 12.0])
                .line_edges([0.0, 0.0, 2.0, 0.0])
                .color(LAYER_4),
        ),
        ("settings_tab:selected", part().line(c.primary).color(TEXT)),
        ("settings_tab:hover", part().color(TEXT)),
        ("settings_tab:focus", focus()),
        ("settings_tab_text", small().weight(600)),
        ("settings_panel", bordered().radius(16.0).fill(LAYER_1)),
        (
            "settings_panel_head",
            ruled().pad([12.0, 16.0, 12.0, 16.0]).gap([0.0, 12.0]),
        ),
        (
            "settings_panel_title",
            part()
                .size(15.0)
                .weight(600)
                .leading(1.15)
                .lines(2)
                .color(TEXT),
        ),
        (
            "settings_panel_body",
            gap_y(16.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        ("settings_panel_text", small().lines(4).color(LAYER_5)),
        ("settings_panel_label", note()),
        (
            "settings_upload_error",
            prose().weight(700).lines(3).color(WARNING),
        ),
        ("settings_error", small().lines(3).color(WARNING)),
        ("settings_panel_hint", note().lines(5)),
        ("settings_strong", body().weight(600)),
        ("settings_field_group", gap_y(6.0)),
        (
            "settings_copy_box",
            bordered()
                .radius(12.0)
                .fill(LAYER_0)
                .pad([0.0, 12.0, 0.0, 0.0]),
        ),
        (
            "settings_copy_value",
            part().height(36.0).pad([0.0, 12.0, 0.0, 12.0]),
        ),
        ("settings_copy_scroll", part().height(20.0)),
        ("settings_copy_clip", part().clip(true)),
        (
            "settings_copy_text",
            small().width(560.0).family("Liberation Mono").color(TEXT),
        ),
        ("settings_copy_icon", square(14.0).hit(44.0).color(LAYER_4)),
        ("settings_copy_icon:focus", focus_ring()),
        ("settings_icon", square(14.0)),
        (
            "settings_divided",
            part()
                .pad([16.0, 0.0, 0.0, 0.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("settings_key_row", gap_x(12.0)),
        ("settings_key_stack", gap_y(12.0)),
        (
            "settings_pill",
            part()
                .pad([4.0, 8.0, 4.0, 8.0])
                .radius(8.0)
                .fill(c.primary)
                .color(ON_PRIMARY),
        ),
        ("settings_pill_text", small().weight(600)),
        ("settings_dots", part().gap([12.0, 12.0])),
        ("settings_dot", square(32.0).hit(44.0).radius(16.0)),
        (
            "settings_dot:selected",
            part().outline(TEXT).outline_width(2.0).outline_offset(2.0),
        ),
        (
            "settings_dot:hover",
            part()
                .outline(LAYER_4)
                .outline_width(2.0)
                .outline_offset(2.0),
        ),
        ("settings_dot:focus", focus_ring()),
        ("settings_wallet", gap_y(12.0)),
        ("settings_wallet_row", gap_x(8.0)),
        (
            "settings_balance",
            display(24.0, 800).leading(1.3333).tabular(true).color(TEXT),
        ),
        (
            "settings_input",
            part()
                .height(40.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("settings_input:focus", focus()),
        (
            "settings_area",
            part()
                .pad([8.0, 16.0, 8.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("settings_area:focus", focus()),
        ("settings_field", body_medium().hit(44.0).height(24.0)),
        ("settings_area_field", body_medium()),
        ("settings_profile", gap_y(20.0)),
        ("settings_picture_row", gap_x(20.0)),
        (
            "settings_picture",
            bordered()
                .width(96.0)
                .height(96.0)
                .radius(48.0)
                .fill(LAYER_2),
        ),
        ("settings_picture_image", square(94.0).radius(47.0)),
        ("settings_edit", part().radius(47.0).color(TEXT)),
        ("settings_edit:hover", part().fill(LAYER_0.alpha(0.7))),
        ("settings_edit:focus", focus().fill(LAYER_0.alpha(0.7))),
        (
            "settings_edit_text",
            small().weight(600).color(TEXT.alpha(0.0)),
        ),
        ("settings_edit_text:hover", part().color(TEXT)),
        ("settings_edit_text:focus", part().color(TEXT)),
        ("settings_note", note().lines(3)),
        ("settings_copy_button", settings_copy_button),
        ("settings_copy_button:hover", dimmed()),
        ("settings_copy_button:focus", focus_ring()),
        ("settings_copy_button_text", label()),
        (
            "settings_copy_button_small",
            settings_copy_button
                .pad([6.0, 12.0, 6.0, 12.0])
                .radius(13.0),
        ),
        ("settings_copy_button_small:hover", dimmed()),
        ("settings_copy_button_small:focus", focus_ring()),
        ("settings_copy_button_small_text", label_small()),
        ("settings_connect", settings_connect),
        ("settings_connect:hover", dimmed()),
        ("settings_connect:focus", focus_ring()),
        ("settings_connect_text", label()),
        (
            "settings_connect_small",
            settings_connect.pad([6.0, 12.0, 6.0, 12.0]),
        ),
        ("settings_connect_small:hover", dimmed()),
        ("settings_connect_small:focus", focus_ring()),
        ("settings_connect_small_text", label_small()),
        ("settings_remove", settings_copy_button.fill(WARNING)),
        ("settings_remove:hover", dimmed()),
        ("settings_remove:focus", focus_ring()),
        ("settings_remove_text", label()),
        (
            "settings_remove_small",
            gap_x(8.0)
                .hit(44.0)
                .pad([6.0, 12.0, 6.0, 12.0])
                .radius(13.0)
                .fill(WARNING)
                .color(WHITE),
        ),
        ("settings_remove_small:hover", dimmed()),
        ("settings_remove_small:focus", focus_ring()),
        ("settings_remove_small_text", label_small()),
        (
            "settings_save",
            settings_connect.pad([10.0, 24.0, 10.0, 24.0]).radius(18.0),
        ),
        ("settings_save:hover", dimmed()),
        ("settings_save:focus", focus_ring()),
        ("settings_save_text", label()),
        (
            "settings_save_small",
            settings_connect.pad([10.0, 24.0, 10.0, 24.0]).radius(17.0),
        ),
        ("settings_save_small:hover", dimmed()),
        ("settings_save_small:focus", focus_ring()),
        ("settings_save_small_text", label_small()),
        ("settings_connect_off", settings_connect_off),
        ("settings_connect_off_text", label().color(ON_PRIMARY)),
        (
            "settings_connect_small_off",
            settings_connect_off.pad([6.0, 12.0, 6.0, 12.0]),
        ),
        (
            "settings_connect_small_off_text",
            label_small().color(ON_PRIMARY),
        ),
    ]
}
