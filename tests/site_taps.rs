mod support;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::effects::Cmd;
use glass_bench::widgets::{DrawOp, FixedMeasure, Id};
use support::app_with;
use zap_glass::app::App;
use zap_glass::screen::{
    Page, card, chip, drawer_close, featured_watch, hamburger, login_button, logo, nav_dialog,
    nav_entry, search_field, show_more, video_card, video_filter,
};

#[test]
fn a_failed_relay_adds_nothing_to_a_home_page_that_has_streams() {
    let mut app = app_with("home", 1280.0, 800.0, None);
    app.view.failures = vec![("wss://relay.example.com".to_string(), "timeout".to_string())];
    let relay = zap_glass::screen::notice("wss://relay.example.com");
    step(&mut app, &[]);
    assert!(app.ui.tree.find(relay).is_none());
    app.view.streams.clear();
    step(&mut app, &[]);
    assert!(app.ui.tree.find(relay).is_some());
}

#[test]
fn show_more_on_a_category_page_shows_the_next_past_streams() {
    let mut app = app_with("category", 1280.0, 800.0, None);
    let template = app
        .view
        .streams
        .iter()
        .find(|s| s.recording.is_some())
        .cloned()
        .expect("a recorded stream in the fixture");
    app.view.streams = (0..40)
        .map(|i| {
            let mut s = template.clone();
            s.id = format!("past{i}");
            s.d = format!("past{i}");
            s.status = zap_glass::model::Status::Ended;
            s.tags = vec!["music".into()];
            s
        })
        .collect();
    app.ui.inspect = true;
    let cards = |app: &mut App| {
        step(app, &[]);
        app.ui
            .named_parts()
            .filter(|s| s.name.starts_with("card.") && s.name.matches('.').count() == 1)
            .count()
    };
    assert_eq!(cards(&mut app), 12);
    for _ in 0..30 {
        step(
            &mut app,
            &[
                Event::PointerMoved(Point { x: 700.0, y: 500.0 }),
                Event::Wheel {
                    dx: 0.0,
                    dy: -2000.0,
                    lines: false,
                    mods: Default::default(),
                },
            ],
        );
    }
    tap(&mut app, show_more());
    assert_eq!(cards(&mut app), 36);
}

#[test]
fn the_search_box_takes_the_signal_border_while_typing() {
    let mut app = app_with("home", 1280.0, 800.0, None);
    tap(&mut app, search_field());
    assert_eq!(app.ui.focus(), Some(search_field()));
    let signal = app.ui.look.theme.color("signal").unwrap();
    let ringed = |app: &mut App| {
        app.paint(1280.0, 800.0, None);
        let ops = &app.ui.ops;
        ops.iter().any(|op| {
            matches!(op, DrawOp::Fx(Cmd::Ring { rect, color, .. })
                if rect.h == 42.0 && *color == signal)
        })
    };
    assert!(ringed(&mut app));
    let mut idle = app_with("home", 1280.0, 800.0, None);
    assert!(!ringed(&mut idle));
}

#[test]
fn text_typed_in_the_header_search_box_is_light_on_the_dark_box() {
    let mut app = app_with("home", 1280.0, 800.0, None);
    tap(&mut app, search_field());
    step(&mut app, &[Event::Text("zapvertype".into())]);
    for _ in 0..30 {
        step(&mut app, &[]);
    }
    app.paint(1280.0, 800.0, None);
    let ui = &app.ui;
    let ink = ui
        .ops
        .iter()
        .find_map(|op| match op {
            DrawOp::Text { style, s, .. }
                if &ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == "zapvertype" =>
            {
                Some(style.color)
            }
            _ => None,
        })
        .expect("typed text painted");
    assert!(ink.r > 0.5 && ink.g > 0.5 && ink.b > 0.5, "{ink:?}");
}

fn step(app: &mut App, events: &[Event]) {
    app.frame(events, 1.0 / 60.0, &mut FixedMeasure::default());
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    step(app, &[Event::PointerMoved(Point { x, y })]);
    step(app, &[button(true)]);
    step(app, &[button(false)]);
    for _ in 0..3 {
        step(app, &[]);
    }
}

type Arrives = fn(&Page) -> bool;

#[test]
fn the_rail_tabs_hero_and_cards_open_their_pages() {
    let cases: [(Id, Arrives); 5] = [
        (nav_entry(1), |p| *p == Page::Videos),
        (nav_entry(3), |p| *p == Page::CategoryIndex),
        (chip(2), |p| matches!(p, Page::Category(c) if c == "gaming")),
        (featured_watch(), |p| matches!(p, Page::Stream(_))),
        (card(0), |p| matches!(p, Page::Stream(_))),
    ];
    for (i, (id, is)) in cases.into_iter().enumerate() {
        let mut app = app_with("home", 1280.0, 800.0, None);
        tap(&mut app, id);
        assert!(is(app.page()), "case {i}: {:?}", app.page());
    }
    let mut app = app_with("videos", 1280.0, 800.0, None);
    tap(&mut app, logo());
    assert_eq!(app.page(), &Page::Home);
}

#[test]
fn the_not_found_page_returns_to_streams() {
    for (w, h) in [(1280.0, 800.0), (390.0, 844.0)] {
        let mut app = app_with("not-found", w, h, None);
        assert_eq!(app.page(), &Page::NotFound);
        tap(&mut app, zap_glass::screen::back_streams());
        assert_eq!(app.page(), &Page::Streams);
    }
}

#[test]
fn videos_and_shorts_list_subscriptions_until_all_is_tapped() {
    for (name, entry) in [("videos", 1), ("shorts", 2)] {
        let mut app = app_with(name, 1280.0, 800.0, None);
        assert!(
            app.ui.tree.find(video_card(0)).is_none(),
            "{name} signed out"
        );
        tap(&mut app, video_filter(0));
        assert!(app.ui.tree.find(video_card(0)).is_some(), "{name} all");
        tap(&mut app, video_filter(1));
        assert!(
            app.ui.tree.find(video_card(0)).is_none(),
            "{name} subscriptions"
        );
        let host = app.view.videos(name == "shorts")[0].host.clone();
        app.view.social.follows.insert(host);
        step(&mut app, &[]);
        assert!(app.ui.tree.find(video_card(0)).is_some(), "{name} followed");
        app.view.social.follows.clear();
        tap(&mut app, video_filter(0));
        tap(&mut app, logo());
        tap(&mut app, nav_entry(entry));
        assert!(app.ui.tree.find(video_card(0)).is_none(), "{name} reopened");
    }
}

#[test]
fn the_phone_drawer_opens_navigates_and_closes() {
    let mut app = app_with("home", 390.0, 844.0, None);
    tap(&mut app, hamburger());
    assert!(app.ui.tree.find(nav_dialog()).is_some());
    tap(&mut app, drawer_close());
    assert!(app.ui.tree.find(nav_dialog()).is_none());
    tap(&mut app, hamburger());
    tap(&mut app, nav_entry(2));
    assert_eq!(app.page(), &Page::Shorts);
    assert!(app.ui.tree.find(nav_dialog()).is_none());
}

#[test]
fn a_tap_just_outside_a_small_phone_control_still_works() {
    let mut app = app_with("home", 390.0, 844.0, None);
    for (id, height) in [(hamburger(), 36.0), (login_button(), 26.0)] {
        let r = app.ui.tree.nodes[app.ui.tree.find(id).unwrap() as usize].rect;
        assert_eq!(r.h, height);
        let (x, _) = r.center();
        let y = r.bottom() + 3.0;
        for e in [
            Event::PointerMoved(Point { x, y }),
            button(true),
            button(false),
        ] {
            step(&mut app, &[e]);
        }
        for _ in 0..3 {
            step(&mut app, &[]);
        }
        if id == hamburger() {
            assert!(app.shell.flyout);
            tap(&mut app, drawer_close());
            assert!(!app.shell.flyout);
        } else {
            assert!(app.account.login.open);
            assert_eq!(app.page(), &Page::Home);
        }
    }
}

fn button(down: bool) -> Event {
    Event::PointerButton {
        button: Button::Left,
        down,
    }
}
