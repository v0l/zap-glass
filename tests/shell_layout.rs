use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{DrawOp, FixedMeasure, Id, Kind};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::live_screen::STEPS;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{
    NAV_ENTRIES, PAGE_NAMES, Page, ThumbSource, card, list, nav, nav_entry, nav_icon, sample_arg,
    top_bar,
};

const CHECKED_SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

const WIDTHS: [(f32, f32, SizeClass); 6] = [
    (390.0, 844.0, SizeClass::Compact),
    (800.0, 900.0, SizeClass::Medium),
    (1100.0, 800.0, SizeClass::Expanded),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
    (2560.0, 1440.0, SizeClass::Huge),
];

fn fixture_events() -> Vec<RawEvent> {
    serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap()
}

fn app_at(name: &str, w: f32, h: f32) -> App {
    let events = fixture_events();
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
fn every_control_stays_clear_of_the_system_bars() {
    let [left, top, right, bottom] = [8.0, 52.0, 8.0, 24.0];
    for name in PAGE_NAMES {
        let (w, h) = (412.0, 900.0);
        let mut app = app_at(name, w, h);
        app.set_safe_area([left, top, right, bottom]);
        let mut m = FixedMeasure::default();
        for _ in 0..4 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let bar = rect(&app, top_bar());
        assert!(bar.y >= top, "{name}: top bar at {bar:?}");
        assert!(bar.x >= left, "{name}: top bar at {bar:?}");
        let tabs = rect(&app, nav());
        assert!(tabs.bottom() <= h - bottom, "{name}: nav at {tabs:?}");
        assert!(tabs.right() <= w - right, "{name}: nav at {tabs:?}");
    }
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
fn every_nav_entry_has_an_icon_that_paints() {
    for (w, h) in CHECKED_SIZES {
        let app = app_at("home", w, h);
        if !app.class().side_nav() {
            continue;
        }
        for (i, entry) in NAV_ENTRIES.iter().enumerate() {
            let name = entry.0;
            assert!(rect(&app, nav_entry(i)).w > 0.0, "{name} row {w}");
            let icon = rect(&app, nav_icon(i));
            assert!(icon.w > 0.0 && icon.h > 0.0, "{name} icon rect {w}");
            let thumb = app.thumbs.iter().find(|t| t.id == nav_icon(i));
            assert!(
                matches!(thumb.map(|t| &t.source), Some(ThumbSource::Icon(..))),
                "{name} icon paints nothing at {w}"
            );
        }
    }
}

fn painted_texts(app: &mut App, w: f32, h: f32) -> Vec<(String, f32, f32, f32)> {
    app.paint(w, h, None);
    app.ui
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { x, y, s, style } => {
                let text = &app.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize];
                Some((text.to_string(), *x, *y, style.size))
            }
            _ => None,
        })
        .collect()
}

fn title_of(name: &str) -> String {
    match name {
        "home" | "streams" => "Live".to_string(),
        "category" => "Music".to_string(),
        "tag" => "#music".to_string(),
        "search" => "Results for radio".to_string(),
        "account" => "Account".to_string(),
        "live" => "Go live".to_string(),
        "videos" => "Videos".to_string(),
        "shorts" => "Shorts".to_string(),
        "stream" => {
            let id = sample_arg(name).unwrap();
            let streams = streams_from(&fixture_events());
            let stream = streams.iter().find(|s| s.id == id).unwrap();
            stream.display_title().to_string()
        }
        other => panic!("no title known for page {other}"),
    }
}

fn assert_title_lines_up(app: &mut App, title: &str, what: &str, w: f32, h: f32) {
    let texts = painted_texts(app, w, h);
    let top = rect(app, top_bar()).bottom();
    let side = app.class().side_nav();
    let left = if side { rect(app, nav()).right() } else { 0.0 };
    let bottom = if side { h } else { rect(app, nav()).y };
    let inside = |x: f32, y: f32| x >= left && x < w && y >= top && y < bottom;
    let (_, title_x, title_y, _) = texts
        .iter()
        .filter(|(t, x, y, _)| t == title && inside(*x, *y))
        .max_by(|a, b| a.3.total_cmp(&b.3))
        .unwrap_or_else(|| panic!("{what} {w}: no title {title:?} painted in {texts:?}"));
    let video = zap_glass::stream_page::video_area();
    let content = texts
        .iter()
        .filter(|(t, x, y, _)| !(t == title && y == title_y) && inside(*x, *y))
        .map(|(_, x, _, _)| *x)
        .chain(
            app.ui
                .tree
                .nodes
                .iter()
                .filter(|n| {
                    n.focusable()
                        || n.surface.is_some()
                        || matches!(n.kind, Kind::Custom | Kind::Field)
                })
                .filter(|n| n.id != video && n.id != nav())
                .filter(|n| n.rect.w > 0.0 && inside(n.rect.x, n.rect.y))
                .map(|n| n.rect.x),
        )
        .fold(f32::INFINITY, f32::min);
    assert!(
        (title_x - content).abs() < 0.5,
        "{what} {w}x{h}: title at {title_x}, content at {content}"
    );
}

#[test]
fn every_page_title_starts_at_the_content_left_edge() {
    let mut wrong = Vec::new();
    let pages = PAGE_NAMES
        .iter()
        .map(|name| (*name, sample_arg(name)))
        .chain([("category", None)]);
    for (name, arg) in pages {
        for (w, h) in CHECKED_SIZES {
            let mut app = app_at(name, w, h);
            let title = if name == "category" && arg.is_none() {
                app.open(Page::CategoryIndex);
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                "Categories".to_string()
            } else {
                title_of(name)
            };
            let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                assert_title_lines_up(&mut app, &title, name, w, h)
            }));
            if checked.is_err() {
                wrong.push(format!("{name} {w}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn signed_in_titles_start_at_the_content_left_edge() {
    let views = std::iter::once((StillView::Account, "Account"))
        .chain(STEPS.iter().map(|s| (StillView::Live(*s), "Go live")));
    for (view, title) in views {
        for (w, h) in CHECKED_SIZES {
            let mut app = app_at("home", w, h);
            app.show(view);
            for _ in 0..4 {
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            }
            assert_title_lines_up(&mut app, title, &format!("{view:?}"), w, h);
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
