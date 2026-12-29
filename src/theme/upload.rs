use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, BUTTON_TEXT, Build, LAYER_1, LAYER_2, LAYER_3, LAYER_4, ON_PRIMARY,
    TEXT, WARNING, body, body_medium, display, focus, gap_x, gap_y, label, label_small, part,
    prose, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let upload_manage = part()
        .height(32.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .hit(44.0)
        .radius(999.0)
        .fill(LAYER_3);
    let upload_manage_text = label().color(TEXT);
    let upload_manage_small_text = label_small().color(TEXT);
    let upload_neutral = gap_x(8.0)
        .height(36.0)
        .hit(44.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(999.0)
        .fill(BUTTON_NEUTRAL)
        .color(BUTTON_TEXT);
    let upload_publish_text = label().color(ON_PRIMARY);
    let upload_publish_small_text = label_small().color(ON_PRIMARY);
    let upload_add = part()
        .pad([0.0, 12.0, 0.0, 12.0])
        .hit(44.0)
        .radius(999.0)
        .fill(c.primary)
        .alpha(0.2);
    vec![
        ("upload_columns", gap_x(24.0)),
        ("upload_column", gap_y(24.0)),
        ("upload_narrow", gap_y(24.0).pad([0.0, 16.0, 24.0, 16.0])),
        (
            "upload_bar",
            gap_x(8.0)
                .pad([8.0, 12.0, 8.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("upload_text", body()),
        ("upload_manage", upload_manage),
        ("upload_manage_text", upload_manage_text),
        ("upload_manage_small", upload_manage.height(26.0)),
        ("upload_manage_small_text", upload_manage_small_text),
        ("upload_manage:focus", focus()),
        ("upload_manage_small:focus", focus()),
        ("upload_drop_video", gap_x(16.0).radius(12.0)),
        ("upload_drop", gap_x(16.0).radius(12.0).fill(LAYER_2)),
        (
            "upload_choice",
            gap_x(16.0)
                .height(56.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(8.0)
                .fill(LAYER_3)
                .color(TEXT),
        ),
        ("upload_icon", square(20.0)),
        ("upload_fields", gap_y(16.0)),
        (
            "upload_name",
            part()
                .height(44.0)
                .pad([8.0, 12.0, 8.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        (
            "upload_name_field",
            part().hit(44.0).size(20.0).leading(1.4).color(TEXT),
        ),
        ("upload_author", gap_x(8.0).height(40.0)),
        ("upload_face", square(40.0).radius(999.0).fill(LAYER_1)),
        ("upload_author_name", body_medium()),
        (
            "upload_about",
            part()
                .height(64.0)
                .pad([8.0, 12.0, 8.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("upload_about_field", body().hit(44.0)),
        (
            "upload_problem",
            prose().lines(3).weight(700).color(WARNING),
        ),
        (
            "upload_card",
            gap_y(16.0)
                .pad([16.0, 20.0, 16.0, 20.0])
                .radius(12.0)
                .fill(LAYER_1),
        ),
        (
            "upload_card_title",
            part().size(20.0).weight(600).leading(1.4).color(TEXT),
        ),
        (
            "upload_thumb",
            part()
                .radius(12.0)
                .line(LAYER_3)
                .line_width(2.0)
                .line_dash([4.0, 4.0]),
        ),
        ("upload_actions", gap_x(16.0)),
        ("upload_neutral", upload_neutral),
        ("upload_neutral_text", label().color(BUTTON_TEXT)),
        ("upload_neutral_small", upload_neutral.height(32.0)),
        (
            "upload_neutral_small_text",
            label_small().color(BUTTON_TEXT),
        ),
        ("upload_submit", gap_y(8.0)),
        (
            "upload_publish",
            part().height(32.0).radius(999.0).fill(c.primary).alpha(0.2),
        ),
        ("upload_publish_text", upload_publish_text),
        (
            "upload_publish_ready",
            part().height(32.0).hit(44.0).radius(999.0).fill(c.primary),
        ),
        ("upload_publish_ready_text", upload_publish_text),
        (
            "upload_publish_ready_small",
            part().height(26.0).hit(44.0).radius(999.0).fill(c.primary),
        ),
        ("upload_publish_ready_small_text", upload_publish_small_text),
        ("upload_publish_ready:focus", focus()),
        ("upload_publish_ready_small:focus", focus()),
        ("upload_choice:focus", focus()),
        ("upload_neutral:focus", focus()),
        ("upload_neutral_small:focus", focus()),
        ("upload_add:focus", focus()),
        ("upload_add_small:focus", focus()),
        ("upload_remove:focus", focus()),
        ("upload_thumb_picture", part().radius(12.0)),
        ("upload_more", gap_y(8.0)),
        ("upload_more_row", gap_x(16.0)),
        ("upload_list", gap_y(8.0)),
        (
            "upload_item",
            gap_y(4.0)
                .pad([8.0, 12.0, 8.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("upload_item_end", gap_x(8.0)),
        ("upload_item_muted", body().color(LAYER_4)),
        ("upload_files_row", gap_x(16.0)),
        (
            "upload_tile",
            part().height(54.0).radius(12.0).fill(LAYER_2),
        ),
        (
            "upload_tile_on",
            part()
                .height(54.0)
                .radius(12.0)
                .fill(LAYER_2)
                .line(c.primary)
                .line_width(2.0),
        ),
        ("upload_tile:focus", focus()),
        ("upload_tile_on:focus", focus()),
        ("upload_tile_gap", part().height(54.0)),
        ("upload_tile_text", label_small().color(TEXT)),
        (
            "upload_publish_small",
            part().height(26.0).radius(999.0).fill(c.primary).alpha(0.2),
        ),
        ("upload_publish_small_text", upload_publish_small_text),
        (
            "upload_clear",
            part().height(32.0).hit(44.0).radius(999.0).fill(WARNING),
        ),
        ("upload_clear_text", upload_manage_text),
        (
            "upload_clear_small",
            part().height(26.0).hit(44.0).radius(999.0).fill(WARNING),
        ),
        ("upload_clear_small_text", upload_manage_small_text),
        ("upload_clear:focus", focus()),
        ("upload_clear_small:focus", focus()),
        (
            "upload_server",
            gap_x(8.0)
                .height(40.0)
                .pad([0.0, 12.0, 0.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("upload_remove", square(16.0).hit(44.0).color(WARNING)),
        ("upload_remove_icon", square(16.0).color(WARNING)),
        (
            "upload_heading",
            display(17.0, 600).leading(1.5).tracking(-0.015).color(TEXT),
        ),
        ("upload_add_row", gap_x(8.0)),
        (
            "upload_server_box",
            part()
                .height(40.0)
                .pad([8.0, 16.0, 8.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("upload_add", upload_add),
        ("upload_add_text", upload_publish_text),
        ("upload_add_small", upload_add),
        ("upload_add_small_text", upload_publish_small_text),
    ]
}
