use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{PAGE_NAMES, Page, card, list, nav, sample_arg, top_bar};

const WIDTHS: [(f32, f32, SizeClass); 6] = [
    (390.0, 844.0, SizeClass::Compact),
    (800.0, 900.0, SizeClass::Medium),
    (1100.0, 800.0, SizeClass::Expanded),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
    (2560.0, 1440.0, SizeClass::Huge),
];

fn app_at(name: &str, w: f32, h: f32) -> App {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let page = Page::parse(name, sample_arg(name)).unwrap();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        now,
    );
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn rect(app: &App, id: Id) -> Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn every_control_is_inside_the_window_and_none_overlap() {
    for name in PAGE_NAMES {
        for (w, h, class) in WIDTHS {
            let app = app_at(name, w, h);
            let window = Rect::new(0.0, 0.0, w, h);
            let mut cards: Vec<_> = (0..400).map(card).collect();
            cards.push(zap_glass::screen::featured());
            let mut controls = Vec::new();
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                let visible = n.rect.y >= 0.0 && n.rect.bottom() <= h;
                let scroll = app.ui.responses.get(list()).rect;
                let clipped = scroll.w > 0.0
                    && n.id != nav()
                    && n.rect.y >= scroll.y
                    && n.rect.bottom() > scroll.bottom();
                if n.focusable() && n.rect.w > 0.0 && visible && !clipped && !cards.contains(&n.id)
                {
                    controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
                }
            }
            for c in &controls {
                assert!(
                    outside(c.value, window, 0.5).is_none(),
                    "{name} {} {:?} outside the window at {w} ({})",
                    c.label,
                    c.value,
                    class.name()
                );
            }
            assert!(
                overlapping_pairs(&controls, 0.5).is_empty(),
                "{name} overlap at {w}: {:?}",
                overlapping_pairs(&controls, 0.5)
            );
        }
    }
}

#[test]
fn the_class_follows_the_width() {
    for (w, h, class) in WIDTHS {
        assert_eq!(app_at("home", w, h).class(), class, "{w}");
    }
}

#[test]
fn compact_has_a_bottom_nav_and_wide_has_a_side_rail() {
    for name in PAGE_NAMES {
        for (w, h, class) in WIDTHS {
            let app = app_at(name, w, h);
            let n = rect(&app, nav());
            if class.side_nav() {
                assert_eq!(n.x, 0.0, "{name} {w}");
                assert_eq!(n.y, rect(&app, top_bar()).bottom(), "{name} {w}");
                assert_eq!(n.bottom(), h, "{name} {w}");
                assert!(n.w < w / 2.0, "{name} {w}");
            } else {
                assert!(n.w > w * 0.9 && n.x > 0.0, "{name} {w}");
                assert!(n.bottom() <= h && n.bottom() > h - 24.0, "{name} {w}");
                assert!(n.y > h / 2.0, "{name} {w}");
            }
        }
    }
}

#[test]
fn regions_do_not_overlap_and_stay_inside_the_window() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let window = Rect::new(0.0, 0.0, w, h);
            let mut regions = vec![
                Labelled::new("top bar", rect(&app, top_bar())),
                Labelled::new("nav", rect(&app, nav())),
            ];
            if name != "account" && name != "live" {
                regions.push(Labelled::new("list", rect(&app, list())));
            }
            assert!(
                overlapping_pairs(&regions, 0.5).is_empty(),
                "{name} regions at {w}"
            );
            for r in &regions {
                assert!(
                    outside(r.value, window, 0.5).is_none(),
                    "{name} {} at {w}",
                    r.label
                );
                assert!(
                    r.value.w > 0.0 && r.value.h > 0.0,
                    "{name} {} at {w}",
                    r.label
                );
            }
        }
    }
}

#[test]
fn every_tap_target_is_at_least_the_minimum_touch_size() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let factor = app.ui.scale.factor;
            let mut seen = 0;
            for n in &app.ui.tree.nodes {
                if n.focusable() && n.rect.w > 0.0 {
                    seen += 1;
                    assert!(
                        tap_target_ok(n.rect, factor, MIN_TOUCH_DP),
                        "{name} {:?} {:?} at {w}",
                        n.kind,
                        n.rect
                    );
                }
            }
            assert!(seen > 0, "{name} {w}");
        }
    }
}

#[test]
fn the_card_grid_uses_the_web_column_count() {
    for (w, h, class) in WIDTHS {
        let app = app_at("home", w, h);
        let first = rect(&app, card(0));
        let second = rect(&app, card(1));
        let in_first_row = (second.y - first.y).abs() < 0.5;
        assert_eq!(in_first_row, class.columns() > 1, "{w}");
        if class.columns() > 1 {
            let mut row = 1;
            while (rect(&app, card(row)).y - first.y).abs() < 0.5 {
                row += 1;
            }
            assert_eq!(row, class.columns(), "{w}");
        }
    }
}
