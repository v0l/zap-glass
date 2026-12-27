mod support;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use support::app_with;
use zap_glass::app::App;
use zap_glass::screen::{
    Page, card, chip, drawer_close, featured_watch, hamburger, logo, nav_dialog, nav_entry,
};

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
