use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, Build, CREDIT, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_5, ON_PRIMARY, SIGNAL, TEXT, WARNING,
    WHITE, body, body_muted, bordered, display, focus, gap_x, gap_y, label, label_small, note,
    part, prose, ruled, small, small_strong, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let live_status = note().weight(600);
    let live_quality = bordered()
        .radius(12.0)
        .pad([10.0, 12.0, 10.0, 12.0])
        .gap([2.0, 0.0]);
    let live_primary = part()
        .hit(44.0)
        .pad([8.0, 12.0, 8.0, 12.0])
        .radius(16.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    let live_primary_small = part()
        .hit(44.0)
        .pad([6.0, 12.0, 6.0, 12.0])
        .radius(13.0)
        .fill(c.primary)
        .color(ON_PRIMARY);
    vec![
        ("live_page", gap_y(20.0).pad([24.0, 24.0, 24.0, 24.0])),
        ("live_page_small", gap_y(20.0).pad([16.0, 16.0, 16.0, 16.0])),
        ("live_header", gap_x(16.0)),
        ("live_header_small", gap_y(16.0)),
        ("live_heading", gap_y(4.0)),
        ("live_status_row", gap_x(8.0)),
        ("live_dot", square(10.0).radius(5.0).fill(LAYER_4)),
        ("live_dot_on", square(10.0).radius(5.0).fill(c.primary)),
        ("live_dot_planned", square(10.0).radius(5.0).fill(SIGNAL)),
        ("live_status", live_status),
        ("live_status_on", small_strong()),
        ("live_actions", gap_x(8.0)),
        ("live_action_icon", square(16.0)),
        ("live_columns", gap_x(20.0)),
        ("live_column", gap_y(20.0)),
        (
            "live_text",
            part().size(15.0).leading(1.5).lines(6).color(LAYER_5),
        ),
        ("live_legend", part().pad([0.0, 0.0, 6.0, 0.0])),
        ("live_quality", live_quality),
        ("live_quality:focus", focus()),
        (
            "live_quality_on",
            live_quality.fill(c.primary.alpha(0.1)).line(c.primary),
        ),
        ("live_quality_on:focus", focus()),
        ("live_quality_head", gap_x(6.0)),
        ("live_quality_name", body().weight(600)),
        ("live_quality_rate", small().color(LAYER_5)),
        ("live_fields", gap_y(12.0)),
        (
            "live_foot",
            part()
                .pad([4.0, 0.0, 0.0, 0.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("live_link", part().hit(44.0)),
        ("live_link_text", small().color(c.primary)),
        ("live_link_large", part().hit(44.0)),
        ("live_link_large_text", prose().color(c.primary)),
        ("live_balance_row", gap_x(16.0)),
        ("live_balance_stack", gap_y(16.0)),
        ("live_balance_line", gap_x(4.0)),
        (
            "live_balance",
            display(30.0, 800).leading(1.2).tabular(true).color(TEXT),
        ),
        (
            "live_sats",
            prose()
                .margin([0.0, 0.0, 2.0, 0.0])
                .weight(500)
                .color(c.primary),
        ),
        ("live_hours", note().lines(2)),
        ("live_hours_low", small().lines(2).color(WARNING)),
        ("live_activity_head", part().pad([12.0, 0.0, 0.0, 0.0])),
        ("live_activity", live_status),
        ("live_history_rule", part().height(1.0).fill(LAYER_2)),
        ("live_history_row", gap_x(12.0).pad([10.0, 0.0, 10.0, 0.0])),
        ("live_history_text", small().lines(3).color(TEXT)),
        (
            "live_history_time",
            part().size(12.0).leading(1.3333).color(LAYER_4),
        ),
        ("live_history_credit", small_strong().color(CREDIT)),
        ("live_history_debit", small_strong().color(LAYER_5)),
        ("live_empty", body_muted().lines(3)),
        ("live_warning", live_primary.fill(WARNING).color(TEXT)),
        ("live_warning:focus", focus()),
        ("live_warning_text", label()),
        (
            "live_warning_small",
            live_primary_small.fill(WARNING).color(TEXT),
        ),
        ("live_warning_small:focus", focus()),
        ("live_warning_small_text", label_small()),
        (
            "live_card_foot",
            part()
                .pad([12.0, 16.0, 12.0, 16.0])
                .line(LAYER_3)
                .line_edges([1.0, 0.0, 0.0, 0.0]),
        ),
        ("live_health", small_strong()),
        ("live_stats", gap_x(24.0).pad([16.0, 16.0, 16.0, 16.0])),
        (
            "live_stat_value",
            display(24.0, 800)
                .leading(1.25)
                .tabular(true)
                .color(TEXT)
                .margin([0.0, -24.0, 0.0, 0.0]),
        ),
        (
            "live_earned",
            display(36.0, 800).leading(1.1).tabular(true).color(TEXT),
        ),
        ("live_earned_line", gap_x(6.0)),
        (
            "live_chatter",
            ruled()
                .pad([8.0, 16.0, 8.0, 16.0])
                .gap([0.0, 12.0]),
        ),
        (
            "live_chatter_last",
            part()
                .pad([8.0, 16.0, 8.0, 16.0])
                .gap([0.0, 12.0]),
        ),
        ("live_chatter_who", gap_x(8.0)),
        ("live_chatter_face", square(28.0).radius(14.0)),
        ("live_chatter_name", body().color(TEXT)),
        ("live_chatters_none", body_muted().size(14.0).lines(3)),
        ("live_chatters_empty", part().pad([16.0, 16.0, 16.0, 16.0])),
        ("live_popout", gap_x(6.0).hit(32.0)),
        ("live_popout_icon", square(16.0).color(LAYER_4)),
        ("live_popout_text", note()),
        ("live_popout:focus", focus()),
        (
            "live_highlight",
            bordered()
                .pad([16.0, 16.0, 16.0, 16.0])
                .gap([8.0, 0.0])
                .radius(12.0)
                .fill(c.primary.alpha(0.1))
                .line(c.primary.alpha(0.4)),
        ),
        ("live_highlight_head", gap_x(12.0)),
        (
            "live_highlight_name",
            body().size(20.0).weight(600).lines(20).color(TEXT),
        ),
        (
            "live_highlight_sats",
            body().size(20.0).weight(600).color(c.primary),
        ),
        (
            "live_highlight_message",
            body().size(18.0).lines(20).color(LAYER_5),
        ),
        ("live_raid_heading", small_strong().color(LAYER_4)),
        ("live_raid_body", gap_y(20.0)),
        ("live_raid_group", gap_y(4.0)),
        ("live_raid_chips", part().gap([8.0, 8.0])),
        (
            "live_raid_chip",
            bordered()
                .line(LAYER_1)
                .fill(LAYER_2)
                .height(42.0)
                .hit(44.0)
                .radius(21.0)
                .pad([8.0, 16.0, 8.0, 16.0]),
        ),
        ("live_raid_chip:focus", focus()),
        ("live_raid_chip_text", body()),
        ("live_tos_body", gap_y(20.0)),
        ("live_tos_label", gap_x(8.0)),
        ("live_tos_check", part().hit(44.0).width(13.0)),
        ("live_tos_check:focus", focus()),
        ("live_check", square(13.0).radius(2.5).fill(WHITE)),
        ("live_check_on", square(13.0).radius(2.5).fill(c.primary)),
        ("live_check_icon", square(10.0).color(ON_PRIMARY)),
        ("live_tos_text", body().lines(4)),
        ("live_tos_buttons", gap_x(8.0)),
        ("live_primary", live_primary),
        ("live_primary:focus", focus()),
        ("live_primary_text", label()),
        ("live_primary_small", live_primary_small),
        ("live_primary_small:focus", focus()),
        ("live_primary_small_text", label_small()),
        ("live_primary_off", live_primary.alpha(0.4)),
        ("live_primary_off_text", label()),
        ("live_primary_small_off", live_primary_small.alpha(0.4)),
        ("live_primary_small_off_text", label_small()),
    ]
}
