use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, DISPLAY, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5,
    ON_PRIMARY, TEXT, WARNING, WHITE, body, body_medium, body_muted, bordered, dimmed, display,
    focus_ring, gap_x, gap_y, label, label_small, note, part, prose, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let intro_title = display(26.0, 700)
        .leading(1.15)
        .tracking(-0.015)
        .lines(2)
        .color(TEXT);
    let intro_plain = body_medium();
    let intro_button = part()
        .pad([10.0, 12.0, 10.0, 12.0])
        .hit(44.0)
        .radius(999.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let intro_upload = gap_x(8.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .hit(44.0)
        .radius(999.0)
        .fill(LAYER_2)
        .color(TEXT);
    let provider_card = part()
        .pad([16.0, 16.0, 16.0, 16.0])
        .radius(12.0)
        .fill(LAYER_1)
        .line(LAYER_2)
        .line_width(1.0);
    let provider_button_small = part()
        .hit(44.0)
        .height(26.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(1000.0)
        .fill(BUTTON_NEUTRAL)
        .color(WHITE);
    let provider_button_small_text = label_small().family("Instrument Sans").color(WHITE);
    let notfound_title = display(32.0, 800).leading(1.1).tracking(-0.015).color(TEXT);
    let notfound_text = body_muted().family("Instrument Sans").weight(400).lines(2);
    vec![
        ("intro_title", intro_title),
        ("intro_text", prose().weight(400).lines(4).color(LAYER_5)),
        ("intro_label", note().weight(500)),
        (
            "intro_note",
            part().size(12.8).weight(400).leading(1.5).color(LAYER_4),
        ),
        ("intro_step", note().weight(600)),
        ("intro_step_done", small_strong()),
        ("intro_bar", part().height(4.0).radius(2.0).fill(LAYER_3)),
        (
            "intro_bar_done",
            part().height(4.0).radius(2.0).fill(c.primary),
        ),
        (
            "intro_field",
            part()
                .fill(LAYER_2)
                .radius(12.0)
                .pad([0.0, 16.0, 0.0, 16.0]),
        ),
        (
            "intro_box",
            part()
                .fill(LAYER_2)
                .radius(12.0)
                .pad([8.0, 16.0, 8.0, 16.0]),
        ),
        ("intro_plain", intro_plain),
        ("intro_input", intro_plain),
        ("intro_select_text", intro_plain),
        ("intro_button", intro_button),
        ("intro_button_text", label()),
        ("intro_button_small", intro_button),
        ("intro_button_small_text", label_small()),
        ("intro_forward", intro_button.pad([8.0, 12.0, 8.0, 12.0])),
        ("intro_forward_text", label()),
        (
            "intro_forward_small",
            intro_button.pad([6.0, 12.0, 6.0, 12.0]),
        ),
        ("intro_forward_small_text", label_small()),
        ("intro_upload", intro_upload),
        ("intro_upload_text", label()),
        ("intro_upload_small", intro_upload),
        ("intro_upload_small_text", label_small()),
        ("intro_upload_icon", square(14.0)),
        (
            "intro_menu",
            bordered()
                .fill(LAYER_1)
                .radius(12.0)
                .pad([8.0, 8.0, 8.0, 8.0]),
        ),
        (
            "intro_option",
            part().pad([8.0, 8.0, 8.0, 8.0]).radius(8.0).hit(44.0),
        ),
        (
            "providers",
            gap_y(24.0).max_width(1560.0).pad([28.0, 32.0, 28.0, 32.0]),
        ),
        (
            "providers_small",
            gap_y(24.0).max_width(1560.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        (
            "app_page",
            gap_y(24.0).max_width(1100.0).pad([28.0, 32.0, 28.0, 32.0]),
        ),
        (
            "app_page_small",
            gap_y(24.0).max_width(1100.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        ("stores", part().gap([20.0, 20.0])),
        (
            "store_card",
            bordered()
                .pad([20.0, 20.0, 20.0, 20.0])
                .gap([16.0, 0.0])
                .radius(16.0)
                .fill(LAYER_1),
        ),
        (
            "store_plate",
            square(272.0)
                .pad([8.0, 8.0, 8.0, 8.0])
                .radius(12.0)
                .fill(WHITE),
        ),
        ("store_plate:focus", focus_ring()),
        ("store_qr", square(256.0)),
        ("store_badge", part().hit(45.0).width(140.0)),
        ("store_badge:focus", focus_ring()),
        ("provider_grid", part().gap([20.0, 20.0])),
        ("provider_card", provider_card),
        ("provider_card_current", provider_card.line(c.primary)),
        ("provider_owner_row", gap_x(8.0)),
        ("provider_owner", intro_plain.family("Instrument Sans")),
        ("provider_head", gap_x(0.0)),
        ("provider_head_stacked", gap_y(8.0)),
        ("provider_button_small", provider_button_small),
        ("provider_button_small_text", provider_button_small_text),
        ("provider_button_small:hover", dimmed()),
        ("provider_button_small:focus", focus_ring()),
        ("provider_actions", gap_x(8.0)),
        ("provider_status", part().margin([12.0, 0.0, 0.0, 0.0])),
        ("provider_tail", part().height(12.0)),
        (
            "provider_title_row",
            gap_x(8.0).margin([8.0, 0.0, 0.0, 0.0]),
        ),
        (
            "provider_name",
            body().family(DISPLAY).weight(600).tracking(-0.015).lines(6),
        ),
        (
            "provider_current",
            part()
                .size(12.0)
                .weight(400)
                .leading(1.333)
                .radius(1000.0)
                .fill(c.primary)
                .color(ON_PRIMARY)
                .pad([4.0, 8.0, 4.0, 8.0]),
        ),
        (
            "provider_description",
            part()
                .family("Instrument Sans")
                .size(14.0)
                .weight(400)
                .leading(1.43)
                .lines(20)
                .color(LAYER_5),
        ),
        (
            "provider_host",
            part()
                .family("Instrument Sans")
                .size(14.0)
                .weight(400)
                .leading(1.43)
                .color(LAYER_5),
        ),
        ("provider_button", provider_button_small.height(32.0)),
        (
            "provider_button_text",
            provider_button_small_text.size(16.0),
        ),
        ("provider_button:hover", dimmed()),
        ("provider_button:focus", focus_ring()),
        ("provider_loading", body_muted()),
        ("provider_error", prose().lines(6).color(WARNING)),
        ("provider_facts", part().gap([16.0, 16.0])),
        (
            "provider_fact_label",
            part().size(14.0).leading(1.43).color(LAYER_4),
        ),
        (
            "provider_fact_value",
            part().size(14.0).leading(1.43).lines(3).color(TEXT),
        ),
        (
            "provider_recommended",
            gap_y(12.0)
                .pad([16.0, 0.0, 0.0, 0.0])
                .margin([16.0, 0.0, 0.0, 0.0])
                .line(LAYER_2)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        (
            "provider_recommended_label",
            part()
                .family("Instrument Sans")
                .size(14.0)
                .weight(600)
                .leading(1.43)
                .color(LAYER_4),
        ),
        ("provider_avatars", gap_x(8.0)),
        (
            "notfound",
            part()
                .max_width(560.0)
                .pad([64.0, 32.0, 64.0, 32.0])
                .gap([12.0, 12.0]),
        ),
        (
            "notfound_small",
            part()
                .max_width(560.0)
                .pad([16.0, 16.0, 16.0, 16.0])
                .gap([12.0, 12.0]),
        ),
        (
            "notfound_code",
            display(60.0, 800)
                .leading(1.0)
                .tracking(-0.015)
                .color(c.primary),
        ),
        ("notfound_title", notfound_title),
        ("notfound_text", notfound_text),
        (
            "notfound_button",
            part()
                .hit(44.0)
                .pad([10.0, 20.0, 10.0, 20.0])
                .radius(1000.0)
                .fill(c.primary)
                .color(ON_PRIMARY)
                .margin([8.0, 0.0, 0.0, 0.0]),
        ),
        ("notfound_button:hover", dimmed()),
        ("notfound_button:focus", focus_ring()),
        (
            "notfound_button_text",
            label().family("Instrument Sans").color(ON_PRIMARY),
        ),
        (
            "prose",
            part()
                .max_width(767.0)
                .pad([24.0, 16.0, 24.0, 16.0])
                .gap([24.0, 24.0]),
        ),
        (
            "prose_small",
            part().pad([24.0, 16.0, 24.0, 16.0]).gap([24.0, 24.0]),
        ),
        ("prose_md", part().width(720.0).gap([16.0, 16.0])),
        ("prose_h1", notfound_title.lines(10)),
        ("prose_h2", intro_title.lines(10)),
        ("prose_h3", intro_title.size(20.0).leading(1.2).lines(10)),
        ("prose_p", notfound_text.lines(100).color(TEXT)),
        ("prose_bold", part().weight(700)),
        ("prose_link", part().color(c.primary)),
        ("prose_item_row", gap_y(8.0)),
        ("prose_item", notfound_text.lines(100).color(TEXT)),
        ("prose_marker", square(24.0)),
        (
            "prose_bullet",
            square(5.0)
                .radius(2.5)
                .fill(TEXT)
                .margin([9.5, 0.0, 0.0, 6.0]),
        ),
    ]
}
