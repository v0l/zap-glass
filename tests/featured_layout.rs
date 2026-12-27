mod support;

use glass_bench::widgets::FixedMeasure;
use support::app_with;

const TITLES: [&str; 3] = [
    "Have Yourself A Merry Little Christmas by Bing Crosby",
    "An extremely long featured stream title that keeps going well past any sensible length and then some more",
    "Supercalifragilisticexpialidocious_Supercalifragilisticexpialidocious_live",
];
const WINDOW_WIDTHS_DP: [f32; 5] = [640.0, 740.0, 1008.0, 1400.0, 1920.0];

#[test]
fn a_long_featured_title_stops_before_the_watch_button() {
    for w in WINDOW_WIDTHS_DP {
        for title in TITLES {
            let mut app = app_with("home", w, 900.0, None);
            let mut streams = app.view.streams.clone();
            for s in &mut streams {
                s.title = title.to_string();
            }
            app.set_streams(streams);
            for _ in 0..3 {
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            }
            let tree = &app.ui.tree;
            let part = |name: &str| {
                let found = tree.nodes.iter().find(|n| tree.part_of(n) == Some(name));
                found.unwrap_or_else(|| panic!("no {name} at {w}")).rect
            };
            let (card, button) = (part("hero"), part("hero_button"));
            for words in ["hero_title", "hero_meta_text"] {
                let r = part(words);
                assert!(r.right() <= button.x, "{w}: {r:?} {button:?}");
                assert!(r.y >= card.y && r.w > 0.0, "{w}: {r:?} {card:?}");
            }
        }
    }
}
