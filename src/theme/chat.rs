use glasswork::ui::parts::PartStyle;

use super::kit::{
    Accent, Build, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5, SIGNAL, TEXT, WARNING, bordered,
    gap_x, gap_y, note, part, rgb, small, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let chat_zap = gap_y(4.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(12.0)
        .fill(c.primary.alpha(0.05))
        .line(c.primary.alpha(0.3))
        .line_width(1.0);
    let chat_emoji_button = part()
        .width(36.0)
        .height(20.0)
        .pad([0.0, 8.0, 0.0, 8.0])
        .hit(44.0)
        .color(LAYER_4);
    vec![
        (
            "chat_panel",
            bordered()
                .fill(LAYER_1)
                .radius(16.0)
                .gap([4.0, 0.0])
                .clip(true),
        ),
        ("chat_popout_page", part().pad([8.0, 0.0, 8.0, 0.0])),
        ("chat_popout", gap_y(4.0).pad([0.0, 8.0, 0.0, 8.0])),
        ("chat_sheet", gap_y(4.0).pad([0.0, 12.0, 0.0, 12.0])),
        (
            "chat_title",
            part()
                .pad([16.0, 16.0, 4.0, 16.0])
                .size(15.0)
                .leading(1.15)
                .weight(600)
                .color(TEXT),
        ),
        (
            "chat_handle",
            part().height(8.0).margin([8.0, 0.0, 8.0, 0.0]),
        ),
        (
            "chat_handle_bar",
            part().width(40.0).height(8.0).radius(4.0).fill(LAYER_3),
        ),
        (
            "chat_zappers",
            part().height(32.0).pad([0.0, 16.0, 4.0, 16.0]),
        ),
        ("chat_zappers_sheet", part().height(28.0)),
        ("chat_zapper_list", gap_x(6.0)),
        (
            "chat_zapper",
            gap_x(4.0)
                .pad([4.0, 10.0, 4.0, 4.0])
                .radius(999.0)
                .fill(LAYER_2),
        ),
        ("chat_zapper_face", square(20.0).radius(10.0).fill(LAYER_1)),
        ("chat_zapper_sum", gap_x(4.0)),
        ("chat_zapper_icon", square(14.0).color(c.primary)),
        ("chat_zapper_text", small_strong().tabular(true)),
        ("chat_goal", gap_y(8.0).pad([0.0, 16.0, 0.0, 16.0])),
        (
            "chat_goal_sats",
            part().size(12.0).weight(600).color(c.primary),
        ),
        ("chat_goal_text", part().size(12.0).color(LAYER_4)),
        (
            "chat_list",
            part().line(LAYER_3).line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("chat_list_sheet", part()),
        ("chat_rows", gap_y(10.0).pad([8.0, 16.0, 8.0, 16.0])),
        ("chat_rows_sheet", gap_y(10.0)),
        ("chat_message", gap_y(4.0)),
        (
            "chat_text",
            part().size(15.0).leading(1.6).lines(1000).color(TEXT),
        ),
        (
            "chat_face",
            square(24.0)
                .radius(12.0)
                .margin([0.0, 8.0, 0.0, 0.0])
                .fill(LAYER_1),
        ),
        (
            "chat_host_mark",
            square(16.0).margin([0.0, 8.0, 0.0, 0.0]).color(c.primary),
        ),
        ("chat_name", part().weight(600).color(rgb(0x8fa8ff))),
        ("chat_name_host", part().weight(600).color(c.primary)),
        ("chat_delivery", note()),
        ("chat_delivery_failed", note().color(WARNING)),
        ("chat_link", part().color(c.primary)),
        ("chat_emoji", square(24.0)),
        ("chat_reactions", part().gap([4.0, 4.0])),
        (
            "chat_reaction",
            part()
                .size(15.0)
                .leading(1.6)
                .pad([0.0, 4.0, 0.0, 4.0])
                .radius(999.0)
                .fill(LAYER_2)
                .color(TEXT),
        ),
        (
            "chat_picker",
            part()
                .pad([8.0, 8.0, 8.0, 8.0])
                .gap([4.0, 4.0])
                .radius(8.0)
                .fill(LAYER_1)
                .line(LAYER_2)
                .line_width(1.0),
        ),
        ("chat_rule", gap_x(12.0).pad([4.0, 0.0, 4.0, 0.0])),
        ("chat_rule_line", part().height(1.0).fill(LAYER_3)),
        (
            "chat_rule_text",
            part().size(12.0).leading(1.3333).weight(600).color(LAYER_4),
        ),
        ("chat_date", part()),
        (
            "chat_date_text",
            part().size(12.0).leading(1.3333).color(LAYER_4),
        ),
        ("chat_zap", chat_zap),
        (
            "chat_zap_big",
            chat_zap.fill(c.primary.alpha(0.15)).line(c.primary),
        ),
        ("chat_zap_head", gap_x(8.0)),
        ("chat_zap_who", gap_x(8.0)),
        ("chat_zap_face", square(24.0).radius(12.0).fill(LAYER_1)),
        (
            "chat_zap_name",
            part().size(16.0).weight(500).color(TEXT).lines(1),
        ),
        ("chat_zap_sum", gap_x(4.0)),
        ("chat_zap_icon", square(14.0).color(c.primary)),
        (
            "chat_zap_sats",
            part().size(16.0).weight(600).tabular(true).color(c.primary),
        ),
        ("chat_zap_message", small().lines(40).color(LAYER_5)),
        (
            "chat_composer",
            part()
                .pad([12.0, 16.0, 12.0, 16.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        (
            "chat_composer_sheet",
            part()
                .pad([12.0, 0.0, 12.0, 0.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("chat_login", note()),
        (
            "chat_box",
            bordered()
                .pad([8.0, 12.0, 8.0, 12.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("chat_box:focus", part().line(SIGNAL)),
        (
            "chat_field",
            part().height(27.0).size(18.0).leading(1.5).color(TEXT),
        ),
        ("chat_emoji_button", chat_emoji_button),
        ("chat_emoji_button_icon", square(20.0)),
        ("chat_send", chat_emoji_button.color(c.primary)),
        ("chat_send_icon", square(20.0)),
    ]
}
