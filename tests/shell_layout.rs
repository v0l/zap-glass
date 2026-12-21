use glass_bench::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{FixedMeasure, Look};
use glass_bench::{Rect, Scale};
use zap_glass::app::{App, scale_for};
use zap_glass::screen::{list, menu, nav, top_bar};

const WIDTHS: [(f32, f32, SizeClass); 6] = [
    (390.0, 844.0, SizeClass::Compact),
    (800.0, 900.0, SizeClass::Medium),
    (1100.0, 800.0, SizeClass::Expanded),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
    (2560.0, 1440.0, SizeClass::Huge),
];

fn app_at(w: f32, h: f32) -> App {
    let mut app = App::new(Look::cinema(), scale_for(w, h, 1.0));
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn rect(app: &App, id: glass_bench::widgets::Id) -> Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn every_control_is_inside_the_window_and_none_overlap() {
    for (w, h, class) in WIDTHS {
        let app = app_at(w, h);
        let window = Rect::new(0.0, 0.0, w, h);
        let cards: Vec<_> = (0..zap_glass::screen::PLACEHOLDER_CARDS)
            .map(zap_glass::screen::card)
            .collect();
        let mut controls = Vec::new();
        for (i, n) in app.ui.tree.nodes.iter().enumerate() {
            if n.focusable() && n.rect.w > 0.0 && !cards.contains(&n.id) {
                controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
            }
        }
        for c in &controls {
            assert!(
                outside(c.value, window, 0.5).is_none(),
                "{} {:?} outside the window at {w} ({})",
                c.label,
                c.value,
                class.name()
            );
        }
        assert!(
            overlapping_pairs(&controls, 0.5).is_empty(),
            "overlap at {w}"
        );
        let menu_present = app.ui.responses.get(menu()).rect.w > 0.0;
        assert_eq!(
            menu_present,
            matches!(class, SizeClass::Medium | SizeClass::Expanded),
            "menu button at {w}"
        );
    }
}

#[test]
fn the_class_follows_the_width() {
    for (w, h, class) in WIDTHS {
        assert_eq!(app_at(w, h).class(), class, "{w}");
    }
}

#[test]
fn compact_has_a_bottom_nav_and_wide_has_a_side_rail() {
    for (w, h, class) in WIDTHS {
        let app = app_at(w, h);
        let n = rect(&app, nav());
        if class.side_nav() {
            assert_eq!(n.x, 0.0, "{w}");
            assert_eq!(n.h, h, "{w}");
            assert!(n.w < w / 2.0, "{w}");
        } else {
            assert!(n.w > w * 0.9 && n.x > 0.0, "{w}");
            assert!(n.bottom() <= h && n.bottom() > h - 24.0, "{w}");
            assert!(n.y > h / 2.0, "{w}");
        }
    }
}

#[test]
fn regions_do_not_overlap_and_stay_inside_the_window() {
    for (w, h, _) in WIDTHS {
        let app = app_at(w, h);
        let window = Rect::new(0.0, 0.0, w, h);
        let regions = vec![
            Labelled::new("top bar", rect(&app, top_bar())),
            Labelled::new("list", rect(&app, list())),
            Labelled::new("nav", rect(&app, nav())),
        ];
        assert!(overlapping_pairs(&regions, 0.5).is_empty(), "{w}");
        for r in &regions {
            assert!(
                outside(r.value, window, 0.5).is_none(),
                "{} at {w}",
                r.label
            );
            assert!(r.value.w > 0.0 && r.value.h > 0.0, "{} at {w}", r.label);
        }
    }
}

#[test]
fn every_tap_target_is_at_least_the_minimum_touch_size() {
    for (w, h, _) in WIDTHS {
        let app = app_at(w, h);
        let scale: Scale = app.ui.scale;
        let mut seen = 0;
        for n in &app.ui.tree.nodes {
            if n.focusable() {
                seen += 1;
                assert!(
                    tap_target_ok(n.rect, scale.factor, MIN_TOUCH_DP),
                    "{:?} {:?} at {w}",
                    n.kind,
                    n.rect
                );
            }
        }
        assert!(seen > 0);
    }
}

#[test]
fn the_card_grid_uses_the_web_column_count() {
    for (w, h, class) in WIDTHS {
        let app = app_at(w, h);
        let first = rect(&app, zap_glass::screen::card(0));
        let second = rect(&app, zap_glass::screen::card(1));
        let in_first_row = (second.y - first.y).abs() < 0.5;
        assert_eq!(in_first_row, class.columns() > 1, "{w}");
    }
}
