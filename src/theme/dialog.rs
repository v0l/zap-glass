use glass_bench::render::TextAlign;
use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5, ON_PRIMARY, TEXT,
    WARNING, WHITE, body, body_medium, bordered, dimmed, display, focus, focus_ring, gap_x, gap_y,
    label, label_small, note, part, small, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let dialog_panel = part()
        .fill(LAYER_1)
        .line(LAYER_2)
        .line_width(1.0)
        .radius(16.0)
        .pad([24.0, 24.0, 24.0, 24.0])
        .gap([16.0, 16.0]);
    let dialog_auth_back = square(36.0)
        .hit(44.0)
        .radius(999.0)
        .fill(LAYER_2)
        .color(TEXT);
    let dialog_auth_input = part()
        .height(40.0)
        .pad([8.0, 16.0, 8.0, 16.0])
        .radius(12.0)
        .fill(LAYER_2);
    let dialog_auth_button_off_text = label().color(ON_PRIMARY);
    let dialog_title_text = display(20.0, 700).leading(1.2).tracking(-0.015).color(TEXT);
    let list_action = part()
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(18.0)
        .fill(BUTTON_NEUTRAL)
        .color(WHITE);
    let list_create = list_action.radius(18.0).fill(c.primary).color(ON_PRIMARY);
    let dialog_unit = part()
        .hit(44.0)
        .height(28.0)
        .pad([0.0, 8.0, 0.0, 8.0])
        .radius(8.0)
        .fill(LAYER_2);
    let dialog_unit_text = small_strong();
    vec![
        ("dialog_panel", dialog_panel),
        ("dialog_sheet", dialog_panel),
        ("dialog_auth_panel", dialog_panel.gap([20.0, 20.0])),
        (
            "dialog_auth_welcome",
            part().pad([8.0, 0.0, 4.0, 0.0]).gap([12.0, 12.0]),
        ),
        (
            "dialog_auth_logo",
            square(56.0)
                .radius(16.0)
                .fill(c.primary.alpha(0.15))
                .color(c.primary),
        ),
        (
            "dialog_auth_logo_icon",
            part().width(30.0).height(21.0).color(c.primary),
        ),
        (
            "dialog_auth_intro",
            part()
                .align(TextAlign::Center)
                .width(320.0)
                .max_width(320.0)
                .size(15.0)
                .leading(1.5)
                .color(LAYER_5)
                .lines(4),
        ),
        ("dialog_auth_line", gap_x(12.0).margin([4.0, 0.0, 4.0, 0.0])),
        ("dialog_auth_rule", part().height(1.0).fill(LAYER_3)),
        (
            "dialog_auth_methods",
            part().gap([8.0, 8.0]).margin([0.0, 0.0, 4.0, 0.0]),
        ),
        (
            "dialog_auth_method",
            bordered()
                .hit(44.0)
                .pad([12.0, 16.0, 12.0, 16.0])
                .gap([0.0, 12.0])
                .radius(12.0),
        ),
        ("dialog_auth_method:hover", part().fill(LAYER_2)),
        ("dialog_auth_method:focus", focus()),
        (
            "dialog_auth_method_badge",
            square(40.0).radius(999.0).fill(LAYER_2).color(TEXT),
        ),
        ("dialog_auth_method_icon", square(20.0).color(TEXT)),
        ("dialog_auth_method_words", part()),
        ("dialog_auth_method_name", body().weight(600)),
        ("dialog_auth_method_note", note().lines(4)),
        ("dialog_auth_chevron", square(16.0).color(LAYER_4)),
        ("dialog_auth_footer", part().height(19.2)),
        (
            "dialog_auth_footer_text",
            part().size(12.8).leading(1.5).color(LAYER_4).lines(3),
        ),
        ("dialog_auth_link", part().color(c.primary)),
        ("dialog_auth_top", part().gap([16.0, 16.0])),
        (
            "dialog_auth_header",
            gap_x(12.0).height(36.0).pad([0.0, 40.0, 0.0, 0.0]),
        ),
        ("dialog_auth_back", dialog_auth_back),
        ("dialog_auth_back:hover", part().fill(LAYER_3)),
        ("dialog_auth_back:focus", focus()),
        ("dialog_auth_back_icon", square(16.0).color(TEXT)),
        ("dialog_auth_steps", gap_x(6.0)),
        (
            "dialog_auth_step",
            part().height(4.0).radius(999.0).fill(LAYER_3),
        ),
        (
            "dialog_auth_step_done",
            part().height(4.0).radius(999.0).fill(c.primary),
        ),
        ("dialog_auth_heading", part().gap([6.0, 6.0])),
        (
            "dialog_auth_note",
            part().size(15.0).leading(1.5).color(LAYER_5).lines(4),
        ),
        ("dialog_auth_entry", part().gap([6.0, 6.0])),
        ("dialog_auth_label", note()),
        ("dialog_auth_form", part().gap([12.0, 12.0])),
        ("dialog_auth_input", dialog_auth_input),
        ("dialog_auth_field", body_medium().hit(44.0).height(24.0)),
        (
            "dialog_auth_button",
            part().hit(44.0).height(40.0).radius(999.0).fill(c.primary),
        ),
        ("dialog_auth_button:hover", dimmed()),
        (
            "dialog_auth_button_off",
            part()
                .hit(44.0)
                .height(40.0)
                .radius(999.0)
                .fill(c.primary.alpha(0.2)),
        ),
        ("dialog_auth_button_off_text", dialog_auth_button_off_text),
        ("dialog_auth_button:focus", focus()),
        ("dialog_auth_scan", part().gap([12.0, 12.0])),
        ("dialog_auth_qr", square(200.0).radius(12.0).fill(WHITE)),
        ("dialog_zap_qr", square(256.0).fill(WHITE)),
        ("dialog_auth_copy", gap_x(8.0).hit(44.0).height(19.5)),
        ("dialog_auth_copy:focus", focus()),
        (
            "dialog_auth_copy_text",
            part().size(13.0).leading(1.5).color(WHITE),
        ),
        ("dialog_auth_copy_icon", square(14.0).color(TEXT)),
        ("dialog_auth_hint", note().size(12.8).leading(1.5).lines(3)),
        (
            "dialog_auth_key",
            bordered()
                .hit(44.0)
                .height(44.6)
                .pad([12.0, 16.0, 12.0, 16.0])
                .gap([0.0, 8.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("dialog_auth_key:focus", focus()),
        (
            "dialog_auth_key_text",
            note().family("Liberation Mono").size(13.0).color(WHITE),
        ),
        (
            "dialog_auth_saved",
            gap_x(12.0).hit(44.0).pad([0.0, 2.0, 0.0, 0.0]),
        ),
        ("dialog_auth_saved:focus", focus_ring()),
        ("dialog_auth_saved_tick", part().pad([2.0, 0.0, 2.0, 0.0])),
        (
            "dialog_auth_saved_box",
            square(16.0)
                .radius(3.0)
                .fill(WHITE)
                .line(LAYER_4)
                .line_width(1.0),
        ),
        ("dialog_auth_saved_label", small().color(LAYER_5).lines(3)),
        (
            "dialog_auth_bonus",
            part()
                .pad([12.0, 16.0, 12.0, 16.0])
                .gap([0.0, 12.0])
                .radius(12.0)
                .fill(c.primary.alpha(0.1))
                .line(c.primary.alpha(0.4))
                .line_width(1.0),
        ),
        ("dialog_auth_bonus_icon", square(20.0).color(c.primary)),
        ("dialog_auth_bonus_text", small().color(TEXT).lines(3)),
        ("dialog_auth_profile", gap_x(16.0)),
        (
            "dialog_auth_picture",
            bordered()
                .hit(44.0)
                .width(96.0)
                .height(96.0)
                .radius(999.0)
                .fill(LAYER_2)
                .color(LAYER_4),
        ),
        ("dialog_auth_picture:hover", part().line(LAYER_4)),
        ("dialog_auth_picture:focus", focus()),
        ("dialog_auth_picture_icon", square(24.0).color(LAYER_4)),
        ("dialog_auth_picture_image", square(96.0).radius(999.0)),
        ("dialog_sheet_foot", part().fill(LAYER_1)),
        ("list_action", list_action),
        ("list_action:hover", dimmed()),
        ("list_action:focus", focus()),
        ("list_action_text", label()),
        ("dialog_close", dialog_auth_back.width(30.0).height(30.0)),
        ("dialog_close:hover", part().fill(LAYER_3)),
        ("dialog_close:focus", focus()),
        ("dialog_close_icon", square(10.0)),
        ("dialog_title", gap_x(8.0)),
        ("dialog_title_text", dialog_title_text),
        (
            "dialog_heading_text",
            dialog_title_text.size(26.0).leading(1.1538),
        ),
        ("dialog_title_icon", square(20.0).color(TEXT)),
        ("dialog_units", gap_x(8.0)),
        ("dialog_group", part().gap([8.0, 8.0])),
        ("dialog_grid", part().gap([8.0, 8.0])),
        ("dialog_unit", dialog_unit),
        ("dialog_unit:hover", part().fill(LAYER_3)),
        ("dialog_unit:selected", part().fill(LAYER_3)),
        ("dialog_unit:focus", focus()),
        ("dialog_unit_text", dialog_unit_text),
        ("dialog_choice", dialog_unit.pad([0.0, 4.0, 0.0, 4.0])),
        ("dialog_choice:hover", part().fill(LAYER_3)),
        ("dialog_choice:selected", part().fill(LAYER_3)),
        ("dialog_choice:focus", focus()),
        ("dialog_choice_text", dialog_unit_text),
        (
            "dialog_label",
            part().size(12.8).weight(400).leading(1.5).color(TEXT),
        ),
        (
            "dialog_label_muted",
            part().size(12.8).weight(400).leading(1.5).color(LAYER_4),
        ),
        ("dialog_number", dialog_auth_input),
        ("dialog_number_field", body_medium().height(24.0)),
        (
            "dialog_input",
            part()
                .height(64.0)
                .margin([0.0, 0.0, 6.0, 0.0])
                .pad([8.0, 16.0, 8.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("dialog_input_field", body_medium()),
        (
            "dialog_compose",
            part()
                .height(200.0)
                .pad([5.0, 16.0, 5.0, 16.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        (
            "dialog_compose_field",
            part().size(18.0).weight(500).leading(1.5).color(TEXT),
        ),
        (
            "dialog_primary",
            part().hit(44.0).height(32.0).radius(999.0).fill(c.primary),
        ),
        ("dialog_primary:hover", dimmed()),
        ("dialog_primary:focus", focus()),
        ("dialog_primary_text", dialog_auth_button_off_text),
        (
            "dialog_primary_small",
            part().hit(44.0).height(26.0).radius(999.0).fill(c.primary),
        ),
        ("dialog_primary_small:hover", dimmed()),
        ("dialog_primary_small:focus", focus()),
        ("dialog_primary_small_text", label_small().color(ON_PRIMARY)),
        (
            "dialog_secondary",
            part()
                .hit(44.0)
                .height(32.0)
                .radius(999.0)
                .fill(BUTTON_NEUTRAL),
        ),
        ("dialog_secondary:hover", dimmed()),
        ("dialog_secondary_text", label().color(WHITE)),
        (
            "dialog_secondary_small",
            part()
                .hit(44.0)
                .height(26.0)
                .radius(999.0)
                .fill(BUTTON_NEUTRAL),
        ),
        ("dialog_secondary_small:hover", dimmed()),
        ("dialog_secondary_small_text", label_small().color(WHITE)),
        (
            "dialog_copy",
            part().hit(44.0).height(32.0).radius(999.0).fill(LAYER_2),
        ),
        ("dialog_copy_text", label().color(TEXT)),
        ("dialog_note", body().weight(400).lines(4)),
        ("dialog_warning", small().lines(4).color(WARNING)),
        (
            "dialog_invoice",
            part().size(12.8).leading(1.5).lines(2).color(LAYER_5),
        ),
        (
            "dialog_confirm_panel",
            dialog_panel.pad([20.0, 24.0, 24.0, 24.0]),
        ),
        (
            "dialog_confirm_sheet",
            dialog_panel.pad([20.0, 24.0, 24.0, 24.0]),
        ),
        ("dialog_panel_tight", dialog_panel.gap([8.0, 0.0])),
        ("dialog_sheet_tight", dialog_panel.gap([8.0, 0.0])),
        ("list_body", gap_y(20.0)),
        ("list_text", body().lines(4)),
        ("list_buttons", gap_x(8.0)),
        ("list_create", list_create),
        ("list_create:focus", focus()),
        ("list_create_text", label()),
    ]
}
