use glasswork::ui::parts::PartStyle;

use super::kit::{
    Accent, BUTTON_NEUTRAL, Build, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4, ON_PRIMARY, SIGNAL,
    TEXT, WHITE, bordered, dimmed, display, focus_ring, gap_x, gap_y, label, label_small, part,
    rgba, ruled, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let wordmark = display(20.0, 800).leading(1.4).tracking(-0.025).color(TEXT);
    let button = gap_x(8.0)
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(12.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let button_outline = bordered()
        .hit(44.0)
        .height(36.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .gap([0.0, 8.0])
        .radius(12.0)
        .color(TEXT);
    vec![
        (
            "app_bar",
            ruled()
                .height(56.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .gap([0.0, 16.0])
                .fill(LAYER_0),
        ),
        ("bar_group", gap_x(12.0)),
        ("bar_account", gap_x(8.0)),
        ("home_link", gap_x(8.0).hit(44.0).radius(4.0)),
        ("home_link:focus", focus_ring()),
        ("logo", part().width(30.0).height(20.9).color(c.primary)),
        ("wordmark", wordmark),
        ("wordmark_dot", wordmark.color(c.primary)),
        ("language", gap_x(8.0).hit(44.0).radius(4.0)),
        ("language:focus", focus_ring()),
        ("flag", square(24.0).radius(12.0)),
        (
            "language_text",
            part().size(16.0).weight(700).leading(1.25).color(TEXT),
        ),
        ("avatar", square(32.0).hit(44.0).radius(16.0).fill(LAYER_1)),
        ("avatar:focus", focus_ring()),
        (
            "menu_button",
            square(36.0).hit(44.0).radius(8.0).color(TEXT),
        ),
        ("menu_button:hover", part().fill(LAYER_2)),
        ("menu_button:focus", focus_ring()),
        ("menu_button_icon", square(20.0)),
        (
            "close_button",
            square(40.0)
                .hit(44.0)
                .radius(12.0)
                .margin([0.0, 0.0, 24.0, 0.0])
                .color(TEXT),
        ),
        ("close_button:focus", focus_ring()),
        ("close_button_icon", square(16.0)),
        ("button", button),
        ("button:hover", dimmed()),
        ("button:focus", focus_ring()),
        ("button_text", label()),
        ("button_small", button.pad([6.0, 12.0, 6.0, 12.0])),
        ("button_small:hover", dimmed()),
        ("button_small:focus", focus_ring()),
        ("button_small_text", label_small()),
        ("button_outline", button_outline),
        ("button_outline:hover", part().line(LAYER_4)),
        ("button_outline:focus", focus_ring()),
        ("button_outline_text", label()),
        (
            "button_outline_small",
            button_outline.height(32.0).pad([6.0, 12.0, 6.0, 12.0]),
        ),
        ("button_outline_small:hover", part().line(LAYER_4)),
        ("button_outline_small:focus", focus_ring()),
        ("button_outline_small_text", label_small()),
        (
            "button_create",
            part()
                .hit(44.0)
                .width(44.0)
                .height(36.0)
                .radius(12.0)
                .color(TEXT),
        ),
        ("button_create:hover", part().fill(LAYER_2)),
        ("button_create:focus", focus_ring()),
        ("button_create_icon", square(20.0)),
        (
            "menu",
            bordered()
                .width(160.0)
                .pad([12.0, 0.0, 12.0, 0.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        (
            "language_menu",
            bordered()
                .width(308.0)
                .pad([12.0, 0.0, 12.0, 0.0])
                .radius(12.0)
                .fill(LAYER_2),
        ),
        ("language_scroll", part()),
        ("language_rows", part()),
        (
            "menu_item",
            gap_x(16.0).hit(44.0).pad([12.0, 24.0, 12.0, 24.0]),
        ),
        ("menu_item:hover", part().fill(LAYER_3)),
        ("menu_icon", square(24.0)),
        (
            "menu_text",
            part().size(16.0).weight(700).leading(1.25).color(WHITE),
        ),
        (
            "menu_divider",
            part()
                .height(24.0)
                .margin([8.0, 0.0, 8.0, 0.0])
                .fill(rgba(0x0000001f)),
        ),
        ("button_icon", square(18.0)),
        (
            "search",
            bordered()
                .max_width(460.0)
                .pad([8.0, 12.0, 8.0, 12.0])
                .gap([0.0, 8.0])
                .radius(12.0)
                .fill(LAYER_1),
        ),
        (
            "search:focus",
            part().line(SIGNAL).outline(SIGNAL).outline_width(1.0),
        ),
        (
            "search_field",
            part().hit(44.0).height(24.0).size(16.0).color(TEXT),
        ),
        ("search_icon", square(16.0).hit(44.0).color(LAYER_4)),
        ("search_icon:focus", focus_ring()),
        (
            "side",
            gap_y(28.0)
                .width(208.0)
                .pad([20.0, 12.0, 20.0, 12.0])
                .line(LAYER_3)
                .line_edges([0.0, 1.0, 0.0, 0.0]),
        ),
        (
            "drawer",
            part()
                .pad([16.0, 12.0, 16.0, 12.0])
                .fill(LAYER_2.alpha(0.9)),
        ),
        ("drawer_groups", gap_y(28.0)),
        ("nav_list", gap_y(2.0)),
        (
            "nav_item",
            gap_x(12.0)
                .hit(44.0)
                .pad([8.0, 10.0, 8.0, 10.0])
                .radius(8.0)
                .color(LAYER_4),
        ),
        (
            "nav_item:selected",
            part()
                .fill(LAYER_2)
                .bar(c.primary)
                .bar_width(3.0)
                .color(TEXT),
        ),
        ("nav_item:hover", part().fill(LAYER_2).color(TEXT)),
        ("nav_item:focus", focus_ring()),
        ("nav_icon", square(20.0)),
        ("nav_text", part().size(16.0).weight(500)),
        (
            "home",
            part().max_width(1560.0).pad([28.0, 32.0, 28.0, 32.0]),
        ),
        (
            "home_small",
            part().max_width(1560.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        ("home_feed", gap_y(24.0)),
        (
            "button_more",
            part()
                .hit(44.0)
                .height(32.0)
                .pad([0.0, 16.0, 0.0, 16.0])
                .radius(16.0)
                .fill(BUTTON_NEUTRAL),
        ),
        ("button_more_text", label().color(WHITE)),
    ]
}
