use glass_bench::ui::parts::PartStyle;

use super::kit::{
    Accent, BLACK, BLACK_60, BUTTON_NEUTRAL, Build, CLEAR, GREY_0F, GREY_73, GREY_AA, GREY_EE,
    GREY_F1, LAYER_1, LAYER_3, LIVE_RED, ON_PRIMARY, TEXT, WHITE, WHITE_10, WHITE_20, body,
    body_medium, dimmed, display, focus, focus_ring, gap_x, gap_y, label, label_small, part, prose,
    rgb, rgba, small, square,
};

pub fn parts(c: Accent) -> Vec<(&'static str, PartStyle)> {
    let clip_share = gap_x(8.0)
        .hit(44.0)
        .height(36.0)
        .pad([0.0, 12.0, 0.0, 12.0])
        .radius(999.0)
        .fill(BUTTON_NEUTRAL)
        .color(WHITE);
    let clip_summary = body().lines(1000);
    let reel_picture = square(32.0).radius(16.0).fill(LAYER_1);
    let reel_follow = part()
        .hit(44.0)
        .height(36.0)
        .pad([0.0, 16.0, 0.0, 16.0])
        .radius(999.0)
        .fill(GREY_F1)
        .color(GREY_0F);
    let reel_action = square(48.0).radius(24.0).fill(WHITE_10).color(GREY_F1);
    let reel_action_phone = part()
        .hit(44.0)
        .width(44.0)
        .height(36.0)
        .radius(18.0)
        .color(WHITE);
    vec![
        (
            "clip_rate",
            part().hit(44.0).width(38.9).height(44.0).color(GREY_EE),
        ),
        ("clip_rate_text", label_small().color(GREY_EE)),
        ("clip_rate:focus", focus()),
        ("clip_time", part().height(44.0).color(GREY_EE)),
        (
            "clip_time_text",
            part().size(12.5).weight(400).leading(1.0).color(GREY_EE),
        ),
        ("clip_poster", part().radius(0.0)),
        ("clip_page", gap_x(8.0).pad([16.0, 16.0, 16.0, 16.0])),
        ("clip_info", gap_y(16.0).pad([14.0, 0.0, 0.0, 0.0])),
        ("clip_info_small", gap_y(16.0).pad([6.0, 16.0, 0.0, 16.0])),
        (
            "clip_title",
            part()
                .size(20.0)
                .weight(500)
                .leading(1.4)
                .lines(6)
                .color(TEXT),
        ),
        (
            "clip_heading",
            display(20.0, 700).leading(1.2).tracking(-0.015).color(TEXT),
        ),
        ("clip_people", gap_x(8.0)),
        ("clip_owner", gap_x(8.0)),
        ("clip_host", gap_x(8.0).hit(44.0)),
        ("clip_host:focus", focus_ring()),
        ("clip_host_picture", square(24.0).radius(12.0).fill(LAYER_1)),
        ("clip_host_name", body_medium()),
        ("clip_share", clip_share),
        ("clip_share:focus", focus()),
        ("clip_share:hover", dimmed()),
        ("clip_share_icon", square(20.0)),
        ("clip_share_text", label()),
        ("clip_share_small", clip_share.height(32.0)),
        ("clip_share_small:focus", focus()),
        ("clip_share_small_icon", square(20.0)),
        ("clip_share_small_text", label_small()),
        ("clip_zap", clip_share.fill(c.primary).color(ON_PRIMARY)),
        ("clip_zap:focus", focus()),
        ("clip_zap:hover", dimmed()),
        ("clip_zap_icon", square(16.0)),
        ("clip_zap_text", label()),
        (
            "clip_zap_small",
            clip_share.height(32.0).fill(c.primary).color(ON_PRIMARY),
        ),
        ("clip_zap_small:focus", focus()),
        ("clip_zap_small_icon", square(16.0)),
        ("clip_zap_small_text", label_small()),
        ("clip_summary", clip_summary),
        ("clip_more", part().color(c.primary)),
        ("clip_aside", gap_y(8.0).pad([8.0, 8.0, 8.0, 8.0])),
        ("clip_card", gap_x(12.0).height(100.0).radius(12.0)),
        ("clip_card:focus", focus()),
        (
            "clip_card_media",
            part().width(177.8).height(100.0).radius(12.0).fill(LAYER_1),
        ),
        ("clip_card_logo", part().width(60.0).color(LAYER_3)),
        ("clip_card_words", gap_y(4.0)),
        (
            "comment_field",
            part()
                .hit(44.0)
                .height(27.0)
                .size(18.0)
                .leading(1.5)
                .margin([0.0, 8.0, 0.0, 0.0])
                .color(TEXT),
        ),
        ("comment_list", gap_y(16.0)),
        ("comment_row", gap_x(16.0)),
        (
            "comment_picture",
            square(40.0).hit(44.0).radius(20.0).fill(LAYER_1),
        ),
        ("comment_body", gap_y(4.0)),
        ("comment_head", gap_x(8.0).height(24.0)),
        (
            "comment_name",
            part().size(16.0).weight(500).leading(1.25).color(TEXT),
        ),
        ("comment_age", small().weight(500).color(GREY_73)),
        ("comment_text", clip_summary),
        ("comment_acts", gap_x(32.0)),
        (
            "comment_act",
            gap_x(4.0).hit(44.0).height(24.0).color(GREY_73),
        ),
        ("comment_act:hover", part().color(c.primary)),
        ("comment_act:focus", focus()),
        ("comment_icon", square(20.0)),
        ("comment_zapped", square(20.0).color(c.primary)),
        ("comment_liked", square(20.0).color(LIVE_RED)),
        ("comment_count", prose().tabular(true)),
        ("reel_slot", part().pad([8.0, 0.0, 0.0, 0.0])),
        ("reel_stage", part().radius(12.0)),
        ("reel_stage_phone", part().radius(0.0)),
        ("reel_blank", part().fill(BLACK).radius(12.0)),
        ("reel_poster", part().radius(12.0).fill(BLACK)),
        (
            "reel_shade",
            part()
                .height(300.0)
                .stops([CLEAR, rgba(0x00000073), rgba(0x000000a6)]),
        ),
        (
            "reel_top",
            gap_x(8.0).height(80.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        (
            "reel_button",
            square(48.0)
                .radius(24.0)
                .fill(rgba(0x0000004d))
                .color(WHITE),
        ),
        ("reel_button:hover", part().fill(BLACK_60)),
        ("reel_button:focus", focus()),
        ("reel_button_icon", square(24.0)),
        (
            "reel_words",
            gap_y(10.0)
                .pad([48.0, 16.0, 20.0, 16.0])
                .radius(12.0)
                .stops([CLEAR, rgba(0x00000066), BLACK_60]),
        ),
        ("reel_words_phone", gap_y(10.0).pad([0.0, 0.0, 20.0, 16.0])),
        ("reel_who", gap_x(8.0).height(40.0)),
        ("reel_owner", gap_x(8.0).hit(44.0)),
        ("reel_owner:focus", focus_ring()),
        ("reel_picture", reel_picture),
        ("reel_name", small().weight(500).color(WHITE)),
        ("reel_follow", reel_follow),
        ("reel_follow:hover", part().fill(rgb(0xd9d9d9))),
        ("reel_follow:focus", focus()),
        ("reel_follow_text", small().weight(500)),
        ("reel_followed", reel_follow.fill(WHITE_20).color(GREY_F1)),
        ("reel_followed:focus", focus()),
        ("reel_followed_text", small().weight(500)),
        ("reel_caption", small().lines(2).color(WHITE)),
        ("reel_caption_open", small().lines(14).color(WHITE)),
        ("reel_caption_box", part().hit(44.0)),
        ("reel_caption_box:focus", focus_ring()),
        ("reel_more", small().weight(500).color(rgba(0xffffffb3))),
        (
            "reel_seek",
            part().height(3.0).hit(44.0).fill(rgba(0xffffff4d)),
        ),
        ("reel_seek_done", part().fill(c.primary)),
        ("reel_centre", gap_y(12.0).pad([16.0, 16.0, 16.0, 16.0])),
        (
            "reel_flash",
            square(72.0)
                .radius(36.0)
                .fill(rgba(0x00000080))
                .color(WHITE),
        ),
        ("reel_flash_icon", square(36.0)),
        ("reel_actions", gap_y(8.0).pad([0.0, 0.0, 8.0, 12.0])),
        ("reel_action_item", gap_y(4.0)),
        ("reel_action", reel_action),
        ("reel_action:hover", part().fill(WHITE_20)),
        ("reel_action:focus", focus()),
        ("reel_action_lit", reel_action.color(LIVE_RED)),
        ("reel_action_lit:focus", focus()),
        ("reel_action_icon", square(24.0)),
        (
            "reel_action_text",
            part().size(12.0).leading(1.5).lines(1).color(GREY_F1),
        ),
        ("reel_actions_phone", gap_y(8.0).pad([0.0, 0.0, 24.0, 0.0])),
        ("reel_action_phone_item", gap_x(0.0)),
        ("reel_action_phone", reel_action_phone),
        ("reel_action_phone:focus", focus()),
        ("reel_action_phone_lit", reel_action_phone.color(LIVE_RED)),
        ("reel_action_phone_lit:focus", focus()),
        ("reel_action_phone_icon", square(24.0)),
        (
            "reel_action_phone_text",
            part()
                .size(12.0)
                .weight(500)
                .leading(1.3333)
                .lines(1)
                .color(WHITE),
        ),
        ("reel_turns", gap_y(8.0)),
        (
            "reel_turn",
            square(56.0).radius(28.0).fill(WHITE_10).color(GREY_F1),
        ),
        ("reel_turn:hover", part().fill(WHITE_20)),
        ("reel_turn:focus", focus()),
        ("reel_turn_icon", square(24.0)),
        ("reel_turn_gap", square(56.0)),
        (
            "reel_panel",
            part()
                .margin([8.0, 0.0, 0.0, 0.0])
                .radius(12.0)
                .fill(GREY_0F)
                .line(WHITE_20)
                .line_width(1.0),
        ),
        ("reel_sheet", part().radius(12.0).fill(GREY_0F)),
        ("reel_sheet_foot", part().height(12.0).fill(GREY_0F)),
        (
            "reel_grip",
            part()
                .width(40.0)
                .height(4.0)
                .margin([8.0, 0.0, 0.0, 0.0])
                .radius(2.0)
                .fill(WHITE_20),
        ),
        ("reel_rule", part().height(1.0).fill(WHITE_20)),
        (
            "reel_talk_head",
            gap_x(8.0).height(56.0).pad([0.0, 8.0, 0.0, 16.0]),
        ),
        (
            "reel_talk_title",
            display(20.0, 700).leading(1.4).color(GREY_F1),
        ),
        (
            "reel_talk_count",
            part().size(16.0).leading(1.375).color(GREY_AA),
        ),
        (
            "reel_talk_close",
            square(40.0).hit(44.0).radius(20.0).color(GREY_F1),
        ),
        ("reel_talk_close:focus", focus()),
        ("reel_talk_close_icon", square(16.0)),
        ("reel_talk_input", part().pad([12.0, 16.0, 12.0, 16.0])),
        (
            "reel_comment_list",
            gap_y(20.0).pad([16.0, 16.0, 16.0, 16.0]),
        ),
        ("reel_comment_row", gap_x(12.0)),
        ("reel_comment_picture", reel_picture.hit(44.0)),
        ("reel_comment_body", gap_y(4.0)),
        ("reel_comment_head", gap_x(6.0)),
        (
            "reel_comment_name",
            part().size(12.0).weight(500).leading(1.5).color(GREY_F1),
        ),
        (
            "reel_comment_age",
            part().size(12.0).leading(1.5).color(GREY_AA),
        ),
        ("reel_comment_text", small().lines(1000).color(GREY_F1)),
    ]
}
