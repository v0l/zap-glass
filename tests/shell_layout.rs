use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{DrawOp, FixedMeasure, Id, Kind};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::home::has_side;
use zap_glass::live_screen::STEPS;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{
    NAV_ENTRIES, PAGE_NAMES, Page, card, hamburger, list, login_button, nav_entry, root, sample_arg,
};

const HEADER_DP: f32 = 56.0;
const SIDE_DP: f32 = 208.0;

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
        let all = app.ui.tree.nodes[app.ui.tree.find(root()).unwrap() as usize].rect;
        assert!(all.x >= left && all.y >= top, "{name}: {all:?}");
        assert!(all.right() <= w - right, "{name}: {all:?}");
        assert!(all.bottom() <= h - bottom, "{name}: {all:?}");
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
            let strip = app.ui.tree.find(zap_glass::screen::tabs_scroll());
            let strip = strip.map(|i| i as usize + 1..app.ui.tree.nodes[i as usize].end as usize);
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                if strip.as_ref().is_some_and(|s| s.contains(&i)) {
                    continue;
                }
                let visible = n.rect.y >= 0.0 && n.rect.bottom() <= h;
                let scroll = app.ui.responses.get(list()).rect;
                let clipped =
                    scroll.w > 0.0 && n.rect.y >= scroll.y && n.rect.bottom() > scroll.bottom();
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
fn every_nav_entry_has_a_row_in_the_rail() {
    for (w, h) in CHECKED_SIZES {
        let app = app_at("home", w, h);
        if !has_side(w) {
            continue;
        }
        for (i, entry) in NAV_ENTRIES.iter().enumerate() {
            let r = rect(&app, nav_entry(i));
            assert!(
                r.w > 0.0 && r.right() <= SIDE_DP,
                "{} row {w}: {r:?}",
                entry.0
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
    let top = HEADER_DP;
    let left = if has_side(w) { SIDE_DP } else { 0.0 };
    let bottom = h;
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
                .filter(|n| n.id != video)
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
        .filter(|name| !matches!(**name, "home" | "streams"))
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
fn the_rail_is_there_from_1280_and_the_drawer_button_below_it() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let entry = rect(&app, nav_entry(0));
            let menu = rect(&app, hamburger());
            assert_eq!(entry.w > 0.0, has_side(w), "{name} {w}");
            assert_eq!(menu.w > 0.0, !has_side(w), "{name} {w}");
        }
    }
}

#[test]
fn regions_do_not_overlap_and_stay_inside_the_window() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let window = Rect::new(0.0, 0.0, w, h);
            let mut regions = vec![Labelled::new("login", rect(&app, login_button()))];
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
                let site = app.ui.tree.part_of(n).is_some();
                if n.focusable() && n.rect.w > 0.0 {
                    seen += 1;
                    if site {
                        continue;
                    }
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
    for (w, h, _) in WIDTHS {
        let app = app_at("home", w, h);
        let main = if has_side(w) { w - SIDE_DP } else { w };
        let pad = if w < 640.0 { 16.0 } else { 32.0 };
        let room = main.min(1560.0) - pad * 2.0;
        let cols = (((room + 20.0) / (268.0f32.min(room) + 20.0)).floor() as usize).max(1);
        let first = rect(&app, card(0));
        let mut row = 1;
        while (rect(&app, card(row)).y - first.y).abs() < 0.5 {
            row += 1;
        }
        assert_eq!(row, cols, "{w}");
    }
}
