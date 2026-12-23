use std::sync::Arc;

use glass_bench::ui::{ImageCardSpec, Skin};
use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::featured::{card_layout, watch_button_rect};
use zap_glass::screen::{FEATURED_ASPECT, FEATURED_MAX_DP, WATCH_BUTTON_MIN_DP};
use zap_glass::theme::app_theme;

const TITLES: [&str; 3] = [
    "Have Yourself A Merry Little Christmas by Bing Crosby",
    "An extremely long featured stream title that keeps going well past any sensible length and then some more",
    "Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_live",
];
const CARD_WIDTHS_DP: [f32; 5] = [400.0, 640.0, 740.0, 1008.0, 1400.0];

#[test]
fn a_long_featured_title_stops_before_the_watch_button() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let theme = app_theme();
    let skin = Skin::new(theme);
    for w in CARD_WIDTHS_DP {
        let card = Rect::new(10.0, 20.0, w, (w / FEATURED_ASPECT).min(FEATURED_MAX_DP));
        for title in TITLES {
            let spec = ImageCardSpec {
                title,
                meta: "Some streamer with a long name · Music · 1234 watching",
                image: None,
            };
            let width_dp = w.max(WATCH_BUTTON_MIN_DP);
            let label = Some("Watch stream");
            let button = watch_button_rect(&mut r, &skin, card, "Watch stream", width_dp);
            let l = card_layout(&mut r, &skin, card, &spec, label, width_dp);
            assert!(l.title.right() <= button.x, "{w}: {:?} {button:?}", l.title);
            assert!(l.meta.right() <= button.x, "{w}: {:?} {button:?}", l.meta);
            assert!(l.title.y >= card.y && l.title.w > 0.0, "{w}: {l:?}");
            assert_eq!((l.card, l.scrim.w), (card, card.w));
        }
    }
}
