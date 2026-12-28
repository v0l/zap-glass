use glass_bench::ui::{FrameStyleOverride, Framed, Insets, Paint, Swatch};
use glass_bench::{Color, Theme};

use super::kit::{
    AMBER, Accent, BLACK, BUTTON_NEUTRAL, BUTTON_TEXT, LAYER_0, LAYER_1, LAYER_2, LAYER_3, LAYER_4,
    LAYER_5, ON_PRIMARY, SIGNAL, TEXT, WARNING, WHITE,
};

pub fn theme(accent: Color, c: Accent) -> Theme {
    let mut theme = Theme::cinema();
    theme.name = "zap_stream";
    theme.paper = Color::new(0.949, 0.933, 0.910, 1.0);
    theme.ink = Color::new(0.051, 0.047, 0.059, 1.0);
    theme.accent = accent;
    theme.on_accent = ON_PRIMARY;
    palette(&mut theme, c);
    frames(&mut theme);
    theme = theme.resolve();
    tokens(&mut theme);
    theme
}

fn palette(theme: &mut Theme, c: Accent) {
    let colours = [
        ("button_neutral", BUTTON_NEUTRAL),
        ("button_text", BUTTON_TEXT),
        ("layer_0", LAYER_0),
        ("layer_1", LAYER_1),
        ("layer_2", LAYER_2),
        ("layer_3", LAYER_3),
        ("layer_4", LAYER_4),
        ("layer_5", LAYER_5),
        ("text", TEXT),
        ("primary", c.primary),
        ("primary_bright", c.bright),
        ("on_primary", ON_PRIMARY),
        ("signal", SIGNAL),
        ("warning", WARNING),
        ("white", WHITE),
        ("chart_messages", SIGNAL),
        ("chart_zaps", AMBER),
    ];
    theme
        .palette
        .set_all(&colours.map(|(name, colour)| (name, Swatch::solid(Paint::Color(colour)))));
}

fn tokens(t: &mut Theme) {
    t.glass.tint = 0.04;
    t.glass.ring_alpha = 0.12;

    t.type_scale.bold = 600;
    t.type_scale.tab = 14.0;
    t.type_scale.button = 14.0;
    t.type_scale.title = 18.0;
    t.type_scale.hint = 14.0;
    t.type_scale.caption = 12.0;
    t.type_scale.display = 34.0;

    t.spacing.tab_height = 44.0;
    t.spacing.tab_pad = 24.0;
    t.spacing.tab_gap = 8.0;
    t.spacing.button_height = 44.0;
    t.spacing.button_pad = 16.0;
    t.spacing.pill_gap = 10.0;
    t.spacing.message_gap = 8.0;
    t.spacing.toast_max_w = 360.0;

    t.slider.track_h = 4.0;
    t.slider.thumb_d = 10.0;

    t.panel.scrim_color = Some(BLACK);
    t.panel.scrim_alpha = 0.7;
    t.panel.scrim_blur = 1.0;

    t.header_bar.height = Some(56.0);
    t.header_bar.pad = Some(16.0);
    t.header_bar.gap = Some(12.0);
    t.header_bar.rule_width = Some(1.0);
    t.header_bar.rule_alpha = Some(0.12);
    t.header_bar.title_size = Some(20.0);
    t.header_bar.centre_max_w = Some(460.0);

    t.avatar.ring_width = Some(4.0);
    t.avatar.gap = Some(0.0);
    t.avatar.size = Some(32.0);
    t.avatar.small_size = Some(28.0);
    t.avatar.large_size = Some(132.0);

    t.segmented.mark_size = 20.0;
    t.segmented.mark_gap = 2.0;
    t.segmented.float_inset = 8.0;

    t.card.rest_shadow_alpha = 0.0;
    t.card.focus_shadow_alpha = 0.0;

    t.chart.line_mix = 0.0;
    t.chart.target_ticks = 1;
    t.chart.grid_alpha = 0.0;
    t.chart.bar_alpha = 1.0;
    t.chart.bar_radius = 0.0;
    t.chart.bar_gap_ratio = 0.2;
    t.chart.bar_max_w = 4096.0;

    t.image_card.radius = Some(16.0);
    t.image_card.inset = 20.0;
    t.image_card.title_min = Some(26.0);
    t.image_card.title_max = Some(52.0);
    t.image_card.title_width_ratio = 0.036;
    t.image_card.title_lines = 3;

    t.badge.inset = Some(10.0);
    t.badge.pad_x = Some(8.0);
    t.badge.pad_y = Some(2.0);
    t.badge.text = Some(13.0);
    t.badge.mark = Some(12.0);
    t.badge.dot = Some(7.0);
    t.badge.gap = Some(6.0);
    t.badge.radius = Some(6.0);
    t.badge.fill_alpha = Some(0.8);
    t.badge.halo = Some(4.0);
    t.badge.halo_alpha = Some(0.22);

    t.text_input.placeholder_alpha = 0.5;
}

fn frames(theme: &mut Theme) {
    const NONE: FrameStyleOverride = FrameStyleOverride::NONE;
    let frames = [
        (
            Framed::Panel,
            FrameStyleOverride {
                radius: Some(16.0),
                pad: Some(Insets::all(12.0)),
                gap: Some(12.0),
                min_height: Some(44.0),
                ..NONE
            },
        ),
        (
            Framed::Card,
            FrameStyleOverride {
                radius: Some(12.0),
                pad: Some(Insets::all(8.0)),
                gap: Some(6.0),
                border: Some(1.0),
                ..NONE
            },
        ),
        (
            Framed::Skeleton,
            FrameStyleOverride {
                radius: Some(12.0),
                ..NONE
            },
        ),
        (
            Framed::TextInput,
            FrameStyleOverride {
                radius: Some(12.0),
                pad: Some(Insets::symmetric(12.0, 10.0)),
                min_height: Some(44.0),
                ..NONE
            },
        ),
        (
            Framed::Segmented,
            FrameStyleOverride {
                pad: Some(Insets::all(12.0)),
                gap: Some(4.0),
                min_height: Some(44.0),
                ..NONE
            },
        ),
        (
            Framed::Toast,
            FrameStyleOverride {
                pad: Some(Insets::all(16.0)),
                ..NONE
            },
        ),
    ];
    for (part, over) in frames {
        let slot = theme.frames.get_mut(part);
        *slot = slot.then(over);
    }
}
