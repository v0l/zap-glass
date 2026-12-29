mod support;

use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork::widgets::{FixedMeasure, Id};
use support::app_with;
use zap_glass::app::App;
use zap_glass::screen::{PAGE_NAMES, Page, nav_dialog, sample_arg};

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..8 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn back(app: &mut App) {
    let press = |down| Event::Key {
        key: KeyName::Escape,
        down,
        mods: Mods::default(),
        repeat: false,
    };
    frames(app, &[press(true), press(false)]);
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.responses.get(id).rect;
    assert!(r.w > 0.0, "{id:?} is not on screen");
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(at)]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn stream() -> Page {
    Page::Stream(zap_glass::screen::SAMPLE_STREAM_ID.to_string())
}

fn page(name: &str) -> Page {
    Page::parse(name, sample_arg(name)).unwrap()
}

#[test]
fn back_returns_from_every_page_to_home() {
    for name in PAGE_NAMES {
        let mut app = app_with("home", 390.0, 844.0, None);
        app.open(page(name));
        frames(&mut app, &[]);
        back(&mut app);
        if matches!(name, "home" | "streams") {
            assert!(app.take_leave(), "from {name}");
        } else {
            assert_eq!(app.page(), &Page::Home, "from {name}");
        }
    }
}

#[test]
fn back_walks_the_history_and_then_leaves_the_app() {
    let mut app = app_with("home", 390.0, 844.0, None);
    for p in [Page::CategoryIndex, page("category"), stream()] {
        app.open(p);
        frames(&mut app, &[]);
    }
    for want in [page("category"), Page::CategoryIndex, Page::Home] {
        back(&mut app);
        assert_eq!(app.page(), &want);
        assert!(!app.take_leave());
    }
    back(&mut app);
    assert_eq!(app.page(), &Page::Home);
    assert!(app.take_leave());
    assert!(!app.take_leave());
}

#[test]
fn a_swipe_in_from_the_left_edge_leaves_a_stream_for_home_on_a_phone() {
    let mut app = app_with("home", 390.0, 844.0, None);
    let id = app.view.streams[0].id.clone();
    app.open(Page::Stream(id));
    frames(&mut app, &[]);
    let touch = |phase, x| Event::Touch {
        id: 1,
        phase,
        at: Point { x, y: 600.0 },
    };
    frames(&mut app, &[touch(TouchPhase::Started, 4.0)]);
    for x in [40.0, 80.0, 120.0, 160.0] {
        frames(&mut app, &[touch(TouchPhase::Moved, x)]);
    }
    frames(&mut app, &[touch(TouchPhase::Ended, 160.0)]);
    assert_eq!(app.page(), &Page::Home);
}

#[test]
fn going_home_drops_the_history() {
    let mut app = app_with("home", 390.0, 844.0, None);
    app.open(stream());
    app.open(Page::Streams);
    frames(&mut app, &[]);
    back(&mut app);
    assert!(app.take_leave());
}

#[test]
fn a_tapped_tab_is_in_the_history_and_back_returns_to_it() {
    let mut app = app_with("home", 1280.0, 800.0, None);
    tap(&mut app, zap_glass::screen::nav_entry(3));
    assert_eq!(app.page(), &Page::CategoryIndex);
    let id = app.view.streams[0].id.clone();
    app.open(Page::Stream(id));
    frames(&mut app, &[]);
    back(&mut app);
    assert_eq!(app.page(), &Page::CategoryIndex);
    back(&mut app);
    assert_eq!(app.page(), &Page::Home);
}

#[test]
fn back_closes_the_menu_before_leaving_the_page() {
    let mut app = app_with("home", 390.0, 844.0, None);
    app.open(Page::Videos);
    frames(&mut app, &[]);
    tap(&mut app, zap_glass::screen::hamburger());
    assert!(app.shell.flyout);
    back(&mut app);
    assert!(!app.shell.flyout, "{:?}", nav_dialog());
    assert_eq!(app.page(), &Page::Videos);
}

#[test]
fn back_closes_the_dialog_picker_and_full_window_first() {
    let mut app = app_with("home", 390.0, 844.0, None);
    app.open(stream());
    frames(&mut app, &[]);
    app.chat.zap.open = true;
    frames(&mut app, &[]);
    back(&mut app);
    assert!(!app.chat.zap.open);
    assert_eq!(app.page(), &stream());
    app.chat.picker = Some(0);
    back(&mut app);
    assert_eq!(app.chat.picker, None);
    assert_eq!(app.page(), &stream());
    app.open(stream());
    frames(&mut app, &[]);
    app.watch.as_mut().unwrap().full_screen = true;
    back(&mut app);
    assert!(!app.watch.as_ref().unwrap().full_screen);
    assert_eq!(app.page(), &stream());
}

#[test]
fn back_closes_the_keyboard_before_leaving_the_page() {
    let mut app = app_with("home", 390.0, 844.0, None);
    app.open(Page::Videos);
    frames(&mut app, &[]);
    tap(&mut app, zap_glass::screen::search_field());
    assert!(app.ui.text.keyboard_visible());
    back(&mut app);
    assert!(!app.ui.text.keyboard_visible());
    assert_eq!(app.page(), &Page::Videos);
    back(&mut app);
    assert_eq!(app.page(), &Page::Home);
}

#[test]
fn back_steps_back_through_go_live_setup() {
    use zap_glass::live_screen::Step;
    let mut app = app_with("home", 390.0, 844.0, None);
    app.open(Page::Live);
    frames(&mut app, &[]);
    app.live.go(Step::Category);
    frames(&mut app, &[]);
    back(&mut app);
    assert_eq!((app.page(), app.live.step), (&Page::Live, Step::Info));
    back(&mut app);
    assert_eq!((app.page(), app.live.step), (&Page::Live, Step::Intro));
    back(&mut app);
    assert_eq!(app.page(), &Page::Home);
}
