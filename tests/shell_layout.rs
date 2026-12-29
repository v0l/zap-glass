use glasswork::Rect;
use glasswork::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glasswork::core::SizeClass;
use glasswork::core::scale::MIN_TOUCH_DP;
use glasswork::widgets::{DrawOp, FixedMeasure, Id, Kind};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::home::has_side;
use zap_glass::live_screen::STEPS;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{
    NAV_ENTRIES, PAGE_NAMES, Page, card, hamburger, list, nav_entry, sample_arg,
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
    let mut all: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let videos: Vec<RawEvent> = serde_json::from_str(include_str!("fixtures/videos.json")).unwrap();
    all.extend(videos);
    all
}

fn app_at(name: &str, w: f32, h: f32) -> App {
    let events = fixture_events();
    let live = events.iter().filter(|e| e.kind == 30311);
    let now = live.map(|e| e.created_at).max().unwrap();
    let page = Page::parse(name, sample_arg(name)).unwrap();
    let page_plays = page.clip().is_some();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        now,
    );
    if page_plays {
        app.set_social(zap_glass::browse::Social::from_events(&events, now, None));
    }
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn rect(app: &App, id: Id) -> Rect {
    app.ui.responses.get(id).rect
}

fn visible_rect(app: &App, i: usize) -> Option<Rect> {
    let nodes = &app.ui.tree.nodes;
    let mut seen = nodes[i].rect;
    let mut p = nodes[i].parent as usize;
    while p < nodes.len() {
        if nodes[p].kind == Kind::Scroll || nodes[p].kind == Kind::VList {
            seen = seen.intersect(&nodes[p].rect)?;
        }
        p = nodes[p].parent as usize;
    }
    (seen.w > 0.0 && seen.h > 0.0).then_some(seen)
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
        let safe = Rect::new(left, top, w - left - right, h - top - bottom);
        let mut seen = 0;
        for (i, n) in app.ui.tree.nodes.iter().enumerate().skip(1) {
            let Some(r) = visible_rect(&app, i) else {
                continue;
            };
            seen += 1;
            assert!(
                outside(r, safe, 0.5).is_none(),
                "{name} {:?}#{i} {r:?} outside {safe:?}",
                n.kind
            );
        }
        assert!(seen > 3, "{name}: {seen}");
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
                let clipped =
                    scroll.w > 0.0 && n.rect.y >= scroll.y && n.rect.bottom() > scroll.bottom();
                if n.focusable()
                    && n.rect.w > 0.0
                    && visible
                    && !clipped
                    && !cards.contains(&n.id)
                    && let Some(seen) = support::shown_rect(&app, i)
                {
                    controls.push(Labelled::new(format!("{:?}#{i}", n.kind), seen));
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
                entry.0.default_message
            );
        }
    }
}

fn painted_texts(app: &mut App, w: f32, h: f32) -> Vec<(String, f32, f32, f32)> {
    app.paint(w, h, None);
    let mut clips: Vec<f32> = Vec::new();
    app.ui
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::PushClip(r) => {
                let outer = clips.last().copied().unwrap_or(0.0);
                clips.push(r.x.max(outer));
                None
            }
            DrawOp::PopClip => {
                clips.pop();
                None
            }
            DrawOp::Text { x, y, s, style } => {
                let text = &app.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize];
                let seen = x.max(clips.last().copied().unwrap_or(*x));
                Some((text.to_string(), seen, *y, style.size))
            }
            _ => None,
        })
        .collect()
}

fn title_of(name: &str) -> String {
    match name {
        "category" => "Music".to_string(),
        "tag" => "#".to_string(),
        "search" => "Results for \u{200b}".to_string(),
        "account" => "Settings".to_string(),
        "videos" => "Latest Videos".to_string(),
        "shorts" => "Latest Shorts".to_string(),
        "stream" | "summary" => {
            let id = sample_arg(name).unwrap();
            let streams = streams_from(&fixture_events());
            let stream = streams.iter().find(|s| s.id == id).unwrap();
            stream.display_title().to_string()
        }
        "providers" => "Stream Providers".to_string(),
        "app" => "Get the zap.stream app".to_string(),
        "not-found" => "404".to_string(),
        "widgets" => "Stream widgets".to_string(),
        other => panic!("no title known for page {other}"),
    }
}

fn assert_upload_starts_at_the_content_edge(app: &mut App, w: f32) {
    app.ui.inspect = true;
    app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    let edge = if has_side(w) {
        SIDE_DP + ((w - SIDE_DP - 1200.0) / 2.0).max(0.0)
    } else {
        16.0
    };
    for name in ["servers", "drop", "name", "about", "problem.0"] {
        let found = app.ui.named_parts().find(|s| s.name == name);
        let r = found.unwrap_or_else(|| panic!("no {name}")).node.rect;
        assert!((r.x - edge).abs() < 0.5, "upload {w}: {name} {r:?}");
    }
}

fn assert_category_head_lines_up(app: &mut App, w: f32, h: f32) {
    app.ui.inspect = true;
    app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    let texts = painted_texts(app, w, h);
    let part = |name: &str| {
        let found = app.ui.named_parts().find(|s| s.name == name);
        found.unwrap_or_else(|| panic!("no {name}")).node.rect
    };
    let left = if has_side(w) { SIDE_DP } else { 0.0 };
    let edge = left + if w < 640.0 { 16.0 } else { 32.0 };
    let gap = if w < 640.0 { 20.0 } else { 28.0 };
    let cover = part("head.cover");
    assert!((cover.x - edge).abs() < 0.5, "{w}: cover {cover:?}");
    let title = texts
        .iter()
        .find(|(t, _, y, _)| t == "Music" && *y > cover.y)
        .unwrap_or_else(|| panic!("{w}: no category title in {texts:?}"));
    assert!(
        (title.1 - cover.right() - gap).abs() < 0.5,
        "{w}: title at {}, cover ends at {}",
        title.1,
        cover.right()
    );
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
    let content = content_left(app, &texts, Some((title, *title_y)), inside);
    assert!(
        (title_x - content).abs() < 0.5,
        "{what} {w}x{h}: title at {title_x}, content at {content}"
    );
}

fn content_left(
    app: &App,
    texts: &[(String, f32, f32, f32)],
    title: Option<(&str, f32)>,
    inside: impl Fn(f32, f32) -> bool,
) -> f32 {
    let video = zap_glass::stream_page::video_area();
    texts
        .iter()
        .filter(|(t, x, y, _)| title != Some((t.as_str(), *y)) && inside(*x, *y))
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
        .fold(f32::INFINITY, f32::min)
}

fn assert_first_content_lines_up(app: &mut App, what: &str, w: f32, h: f32) {
    let texts = painted_texts(app, w, h);
    let left = if has_side(w) { SIDE_DP } else { 0.0 };
    let inside = |x: f32, y: f32| x >= left && x < w && y >= HEADER_DP && y < h;
    let first = rect(app, zap_glass::screen::featured());
    let edge = left + if w < 640.0 { 16.0 } else { 32.0 };
    assert!(
        (first.x - edge).abs() < 0.5,
        "{what} {w}: first content {first:?}, edge {edge}"
    );
    let content = content_left(app, &texts, None, inside);
    assert!(
        (content - first.x).abs() < 0.5,
        "{what} {w}: content at {content}, first content at {}",
        first.x
    );
    for id in [zap_glass::screen::chip(0), card(0)] {
        let r = rect(app, id);
        assert!(
            r.w <= 0.0 || (r.x - first.x).abs() < 0.5,
            "{what} {w}: {r:?} against {first:?}"
        );
    }
}

#[test]
fn pages_outside_the_nav_select_no_nav_entry() {
    for name in ["tag", "search", "summary"] {
        let app = app_at(name, 1280.0, 800.0);
        for i in 0..NAV_ENTRIES.len() {
            let node = app.ui.tree.nodes.iter().find(|n| n.id == nav_entry(i));
            assert_eq!(node.expect("a nav row").value, 0.0, "{name}: row {i}");
        }
    }
}

const DOC_PAGES: [&str; 5] = ["tos", "privacy", "privacy-youtube", "delete-account", "faq"];

#[test]
fn doc_pages_select_no_nav_entry() {
    for name in DOC_PAGES {
        let app = app_at(name, 1280.0, 800.0);
        for i in 0..NAV_ENTRIES.len() {
            let node = app.ui.tree.nodes.iter().find(|n| n.id == nav_entry(i));
            assert_eq!(node.expect("a nav row").value, 0.0, "{name}: row {i}");
        }
    }
}

#[test]
fn doc_page_bullets_are_five_wide_and_centred_on_the_first_line() {
    for name in DOC_PAGES {
        let mut app = app_at(name, 1280.0, 800.0);
        app.ui.inspect = true;
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        let parts: Vec<(String, Rect)> = app
            .ui
            .named_parts()
            .map(|s| (s.name.to_string(), s.node.rect))
            .collect();
        let items: Vec<Rect> = parts
            .iter()
            .filter(|(n, _)| {
                n.strip_prefix("item.")
                    .is_some_and(|i| i.chars().all(|c| c.is_ascii_digit()))
            })
            .map(|(_, r)| *r)
            .collect();
        let marks: Vec<Rect> = parts
            .iter()
            .filter(|(n, _)| n == "marker")
            .map(|(_, r)| *r)
            .collect();
        if items.is_empty() {
            assert!(marks.is_empty(), "{name}: marker with no item");
            continue;
        }
        assert_eq!(marks.len(), items.len(), "{name}: one marker per item");
        for (item, mark) in items.iter().zip(&marks) {
            assert!(
                (mark.w - 5.0).abs() < 0.5 && (mark.h - 5.0).abs() < 0.5,
                "{name}: bullet {mark:?} is not 5x5"
            );
            let (cx, cy) = mark.center();
            assert!(
                (cx - (item.x - 15.4)).abs() < 0.75,
                "{name}: bullet {mark:?} against {item:?}"
            );
            assert!(
                (cy - (item.y + 12.0)).abs() < 0.75,
                "{name}: bullet {mark:?} not centred on the first line of {item:?}"
            );
        }
    }
}

#[test]
fn the_two_colours_of_a_page_title_share_a_baseline() {
    for (name, first, second) in [
        ("tag", "#", "music"),
        ("search", "Results for \u{200b}", "radio"),
    ] {
        for (w, h) in CHECKED_SIZES {
            let mut app = app_at(name, w, h);
            app.paint(w, h, None);
            let line = |s: &str| {
                let ops = app.ui.ops.iter().rev().find_map(|op| match op {
                    DrawOp::Text {
                        y, s: at, style, ..
                    } if style.size >= 20.0 => {
                        let text = &app.ui.ops_text[at.0 as usize..(at.0 + at.1) as usize];
                        (text == s).then_some((*y, style.size, style.line_height))
                    }
                    _ => None,
                });
                ops.unwrap_or_else(|| panic!("{name} {w}: no {s:?}"))
            };
            assert_eq!(line(first), line(second), "{name} {w}");
        }
    }
}

#[test]
fn a_search_page_shows_its_term_in_both_search_fields() {
    let mut app = app_at("search", 390.0, 844.0);
    let texts = painted_texts(&mut app, 390.0, 844.0);
    let typed = texts
        .iter()
        .filter(|t| t.0 == "radio" && t.3 < 20.0)
        .count();
    assert_eq!(typed, 2, "{texts:?}");
}

#[test]
fn a_card_keeps_the_space_between_its_host_and_category() {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/site/category.events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut text = glasswork::render::TextEngine::new(false);
    zap_glass::artwork::load_fonts(&mut text);
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(1280.0, 800.0, 1.0),
        Page::Category("gaming".into()),
        streams_from(&events),
        now,
    );
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut text);
    }
    app.paint(1280.0, 800.0, None);
    let (note, style) = app
        .ui
        .ops
        .iter()
        .find_map(|op| match op {
            DrawOp::Text { s, style, .. } => {
                let shown = &app.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize];
                shown
                    .contains("in Gaming")
                    .then(|| (shown.to_string(), *style))
            }
            _ => None,
        })
        .expect("a card that names its category");
    let spaced = text.measure(&note, &style).width;
    let bare = text.measure("in Gaming", &style).width;
    assert!(spaced > bare + 2.0, "{note:?} {spaced} against {bare}");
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
            if name == "widgets" {
                app.sign_in_still(Some(zap_glass::app::STILL_NPUB));
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            }
            if matches!(name, "home" | "streams") {
                let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    assert_first_content_lines_up(&mut app, name, w, h)
                }));
                if checked.is_err() {
                    wrong.push(format!("{name} {w}"));
                }
                continue;
            }
            if name == "upload" {
                assert_upload_starts_at_the_content_edge(&mut app, w);
                continue;
            }
            if name == "popout" {
                let chat = rect(&app, zap_glass::stream_page::chat());
                assert_eq!((chat.x, chat.w), (0.0, w), "{name} {w}");
                continue;
            }
            if name == "stream" && !has_side(w) {
                let v = rect(&app, zap_glass::stream_page::video_area());
                assert_eq!((v.x, v.y), (0.0, 0.0), "{name} {w}");
                continue;
            }
            if name == "video" {
                let v = rect(&app, zap_glass::stream_page::video_area());
                let edge = if has_side(w) {
                    SIDE_DP + ((w - SIDE_DP - 1600.0) / 2.0).max(0.0) + 16.0
                } else {
                    0.0
                };
                assert_eq!((v.x, v.y >= HEADER_DP), (edge, true), "{name} {w}");
                continue;
            }
            if name == "short" {
                let v = rect(&app, zap_glass::shorts_page::video(0));
                let left = if has_side(w) { SIDE_DP } else { 0.0 };
                assert!(v.x >= left && v.right() <= w, "{name} {w} {v:?}");
                continue;
            }
            if name == "live" {
                let texts = painted_texts(&mut app, w, h);
                let left = if has_side(w) { SIDE_DP } else { 0.0 };
                let content: Vec<_> = texts
                    .iter()
                    .filter(|(_, x, y, _)| *x >= left && *y >= HEADER_DP)
                    .collect();
                assert_eq!(content.len(), 1, "{w}: {content:?}");
                assert_eq!(content[0].0, "Please login first.", "{w}");
                assert!((content[0].1 - left).abs() < 0.5, "{w}: {content:?}");
                continue;
            }
            if name == "profile" {
                app.ui.inspect = true;
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                let picture = app.ui.named_parts().find(|s| s.name == "picture.0");
                let x = picture.expect("profile picture").node.rect.x;
                let left = if has_side(w) { SIDE_DP } else { 0.0 };
                let edge = left + if w < 640.0 { 16.0 } else { 32.0 };
                if (x - edge).abs() >= 0.5 {
                    wrong.push(format!("{name} {w}: picture at {x}, content at {edge}"));
                }
                continue;
            }
            let title = if name == "category" && arg.is_none() {
                app.open(Page::CategoryIndex);
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
                "Categories".to_string()
            } else {
                title_of(name)
            };
            let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if name == "category" && arg.is_some() {
                    assert_category_head_lines_up(&mut app, w, h)
                } else {
                    assert_title_lines_up(&mut app, &title, name, w, h)
                }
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
    let views = std::iter::once((StillView::Account, "Settings")).chain(STEPS.iter().map(|s| {
        let title = match zap_glass::live_screen::is_intro(*s) {
            true => zap_glass::live_screen::intro_title(*s),
            false if *s == zap_glass::live_screen::Step::Intro => "Welcome to zap.stream",
            false => "Creator dashboard",
        };
        (StillView::Live(*s), title)
    }));
    for (view, title) in views {
        for (w, h) in CHECKED_SIZES {
            let mut app = app_at("home", w, h);
            app.show(view);
            for _ in 0..4 {
                app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            }
            if let StillView::Live(step) = view
                && zap_glass::live_screen::is_intro(step)
            {
                let texts = painted_texts(&mut app, w, h);
                let x = |want: &str| {
                    texts
                        .iter()
                        .find(|(t, ..)| t == want)
                        .map(|(_, x, _, _)| *x)
                        .unwrap_or_else(|| panic!("{view:?} {w}: no text {want:?} in {texts:?}"))
                };
                assert!(
                    (x(title) - x("Info")).abs() < 0.5,
                    "{view:?} {w}x{h}: title at {}, steps at {}",
                    x(title),
                    x("Info")
                );
                continue;
            }
            if view == StillView::Live(zap_glass::live_screen::Step::Dashboard) {
                let texts = painted_texts(&mut app, w, h);
                let left = if has_side(w) { SIDE_DP } else { 0.0 };
                let edge = left + if w < 640.0 { 16.0 } else { 24.0 };
                let found = texts.iter().find(|(t, ..)| t == title).map(|t| t.1);
                assert_eq!(found, Some(edge), "{w}x{h}");
                continue;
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
            let bare = name == "popout";
            assert_eq!(entry.w > 0.0, has_side(w) && !bare, "{name} {w}");
            let headerless = support::headerless(name, w);
            assert_eq!(menu.w > 0.0, !has_side(w) && !headerless, "{name} {w}");
        }
    }
}

#[test]
fn regions_do_not_overlap_and_stay_inside_the_window() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let window = Rect::new(0.0, 0.0, w, h);
            let tree = &app.ui.tree;
            let part = |name: &str| {
                let found = tree.nodes.iter().find(|n| tree.part_of(n) == Some(name));
                found.map(|n| n.rect)
            };
            let bar = part("app_bar");
            assert_eq!(
                bar.is_none(),
                support::headerless(name, w),
                "{name} top bar at {w}"
            );
            let mut regions: Vec<_> = bar
                .map(|b| Labelled::new("top bar", b))
                .into_iter()
                .collect();
            if let Some(side) = part("side") {
                regions.push(Labelled::new("nav", side));
            }
            let phone_stream = name == "stream" && !has_side(w);
            if name == "popout" {
                let chat = rect(&app, zap_glass::chat_screen::list());
                regions.push(Labelled::new("chat list", chat));
            } else if name == "video" {
                let page = rect(&app, zap_glass::video_page::scroll());
                regions.push(Labelled::new("video page", page));
            } else if name == "short" {
                let reel = rect(&app, zap_glass::shorts_page::reel());
                regions.push(Labelled::new("reel", reel));
            } else if name != "account" && name != "live" && !phone_stream {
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
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                if n.focusable() && n.rect.w > 0.0 {
                    seen += 1;
                    assert!(
                        tap_target_ok(app.ui.hit_rect(i), factor, MIN_TOUCH_DP),
                        "{name} {:?} {:?} at {w}",
                        n.kind,
                        n.rect
                    );
                }
            }
            assert_eq!(seen > 0, name != "popout", "{name} {w}");
        }
    }
}

#[test]
fn the_card_grid_uses_the_web_column_count() {
    let measured_on_the_site = [1, 2, 3, 3, 5, 5];
    for ((w, h, _), columns) in WIDTHS.into_iter().zip(measured_on_the_site) {
        let app = app_at("home", w, h);
        let first = rect(&app, card(0));
        let mut row = 1;
        while (rect(&app, card(row)).y - first.y).abs() < 0.5 {
            row += 1;
        }
        assert_eq!(row, columns, "{w}");
    }
}

mod support;

#[test]
fn every_nav_entry_has_an_icon_that_paints() {
    for (w, h, _) in WIDTHS {
        if !has_side(w) {
            continue;
        }
        let mut app = app_at("home", w, h);
        for (i, entry) in zap_glass::screen::NAV_ENTRIES.iter().enumerate() {
            let entry_id = zap_glass::screen::nav_entry(i);
            assert!(
                rect(&app, entry_id).w > 0.0,
                "{} row {w}",
                entry.0.default_message
            );
            assert!(
                support::icon_painted(&mut app, w, h, entry_id),
                "{} icon paints nothing at {w}",
                entry.0.default_message
            );
        }
    }
}

#[test]
fn compact_has_no_bottom_nav_and_wide_has_a_side_rail() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let tree = &app.ui.tree;
            let rail = tree.nodes.iter().find(|n| tree.part_of(n) == Some("side"));
            if name == "popout" {
                assert!(rail.is_none(), "{name} {w}");
            } else if has_side(w) {
                let n = rail.unwrap().rect;
                assert_eq!(n.x, 0.0, "{name} {w}");
                assert_eq!(n.y, HEADER_DP, "{name} {w}");
                assert_eq!(n.bottom(), h, "{name} {w}");
                assert!(n.w < w / 2.0, "{name} {w}");
            } else if name == "stream" {
                assert!(rail.is_none(), "{name} {w}");
                let v = rect(&app, zap_glass::stream_page::video_area());
                assert_eq!((v.x, v.y, v.w), (0.0, 0.0, w), "{name} {w}");
            } else if support::headerless(name, w) {
                assert!(rail.is_none(), "{name} {w}");
                let v = rect(&app, zap_glass::shorts_page::video(0));
                assert_eq!((v.x, v.y, v.w, v.h), (0.0, 0.0, w, h), "{name} {w}");
            } else {
                assert!(rail.is_none(), "{name} {w}");
                assert!(
                    rect(&app, zap_glass::screen::hamburger()).w > 0.0,
                    "{name} {w}"
                );
            }
        }
    }
}

#[test]
fn hit_areas_overlap_only_between_neighbours_closer_than_the_touch_size() {
    for name in PAGE_NAMES {
        for (w, h, _) in WIDTHS {
            let app = app_at(name, w, h);
            let nodes = &app.ui.tree.nodes;
            let controls: Vec<usize> = (0..nodes.len())
                .filter(|i| nodes[*i].focusable() && nodes[*i].rect.w > 0.0)
                .collect();
            for (k, &a) in controls.iter().enumerate() {
                for &b in &controls[k + 1..] {
                    let nested = b < nodes[a].end as usize;
                    let (x, y) = (app.ui.hit_rect(a), app.ui.hit_rect(b));
                    if nested || x.intersect(&y).is_none() {
                        continue;
                    }
                    let (p, q) = (nodes[a].rect, nodes[b].rect);
                    let ((px, py), (qx, qy)) = (p.center(), q.center());
                    let beside = p.right() <= q.x || q.right() <= p.x;
                    let stacked = p.bottom() <= q.y || q.bottom() <= p.y;
                    let close = (!beside || (px - qx).abs() < MIN_TOUCH_DP)
                        && (!stacked || (py - qy).abs() < MIN_TOUCH_DP);
                    assert!(close, "{name} {w}: {p:?} {q:?} {x:?} {y:?}");
                }
            }
        }
    }
}
