use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BLACK, Build, LAYER_1, LAYER_2, TEXT, WARNING, body, bordered, focus, gap_x, gap_y,
    label, label_small, part, rgb, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let panel = part()
        .fill(LAYER_1)
        .line(LAYER_2)
        .line_width(1.0)
        .radius(16.0)
        .pad([1.0, 1.0, 1.0, 1.0]);
    let primary_off = part().radius(999.0).fill(c.primary.alpha(0.2));
    vec![
        ("editor_panel", panel),
        ("editor_sheet", panel),
        (
            "editor_head",
            gap_x(16.0).pad([20.0, 24.0, 4.0, 24.0]).height(54.0),
        ),
        ("editor_body", gap_y(20.0).pad([12.0, 24.0, 24.0, 24.0])),
        ("editor_field", gap_y(4.0)),
        ("editor_tags", gap_y(8.0)),
        ("editor_foot", gap_y(8.0)),
        ("editor_preview", part().radius(12.0)),
        (
            "editor_select",
            gap_x(8.0)
                .hit(38.0)
                .height(38.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("editor_select:focus", focus()),
        (
            "editor_unit",
            gap_x(4.0)
                .hit(38.0)
                .height(40.0)
                .pad([0.0, 10.0, 0.0, 10.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("editor_unit:focus", focus()),
        ("editor_chevron", square(12.0).color(TEXT)),
        (
            "editor_amount",
            part().pad([0.0, 0.0, 0.0, 16.0]).radius(12.0).fill(LAYER_2),
        ),
        (
            "editor_category",
            bordered()
                .line(LAYER_2)
                .radius(12.0)
                .pad([9.0, 13.0, 9.0, 13.0])
                .gap([0.0, 8.0]),
        ),
        ("editor_category_name", body().size(20.0).leading(1.4)),
        ("editor_cover", part()),
        ("editor_clear", square(28.0).hit(44.0).radius(999.0)),
        ("editor_clear:focus", focus()),
        ("editor_clear_icon", square(12.0).color(TEXT)),
        ("editor_result", gap_x(8.0).hit(44.0)),
        ("editor_result:hover", part().fill(LAYER_1)),
        ("editor_result:focus", focus()),
        (
            "editor_result_name",
            body().size(20.0).leading(1.4).weight(700),
        ),
        (
            "editor_chip",
            gap_x(4.0)
                .pad([4.0, 10.0, 4.0, 10.0])
                .radius(12.0)
                .fill(rgb(0xedf2f7)),
        ),
        ("editor_chip_text", body().leading(1.4).color(BLACK)),
        ("editor_chip_remove", square(22.0).hit(32.0).radius(999.0)),
        ("editor_chip_remove:focus", focus()),
        ("editor_chip_icon", square(8.0).color(BLACK)),
        (
            "editor_warning",
            gap_x(8.0)
                .pad([13.0, 17.0, 13.0, 17.0])
                .radius(12.0)
                .line(WARNING)
                .line_width(1.0),
        ),
        ("editor_warning:focus", focus()),
        ("editor_check", part().width(13.0).pad([5.0, 0.0, 0.0, 0.0])),
        ("editor_warning_title", body().color(WARNING)),
        ("editor_warning_text", body().lines(4)),
        ("editor_error", small_strong().color(WARNING).lines(6)),
        ("dialog_primary_off", primary_off.hit(44.0).height(32.0)),
        ("dialog_primary_off_text", label().color(LAYER_1)),
        (
            "dialog_primary_small_off",
            primary_off.hit(44.0).height(26.0),
        ),
        (
            "dialog_primary_small_off_text",
            label_small().color(LAYER_1),
        ),
    ]
}
