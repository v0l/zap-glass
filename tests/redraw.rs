mod support;

use glass_bench::core::input::Event;
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::model::{Status, Stream};
use zap_glass::screen::Page;

const NOW: u64 = 1_000_000;

fn stream(i: usize) -> Stream {
    Stream {
        id: format!("s{i}"),
        d: format!("d{i}"),
        host: format!("{i:064x}"),
        author: format!("{i:064x}"),
        goal: None,
        relays: Vec::new(),
        title: format!("radio music {i}"),
        summary: String::new(),
        image: Some(format!("https://example.invalid/{i}.jpg")),
        status: Status::Live,
        watching: Some(1),
        starts: NOW - 10,
        ends: 0,
        created_at: NOW - 10,
        tags: vec!["music".to_string()],
        playable: true,
        content_warning: false,
        streaming: None,
        recording: None,
    }
}

fn app(n: usize) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(390.0, 844.0, 1.0),
        Page::Home,
        Vec::new(),
        NOW,
    );
    app.set_streams((0..n).map(stream).collect());
    app.set_social(Social::default());
    let mut meas = FixedMeasure::default();
    for _ in 0..120 {
        app.frame(&[], 1.0 / 60.0, &mut meas);
    }
    app
}

fn step(app: &mut App, events: &[Event]) {
    let mut meas = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut meas);
}

#[test]
fn a_settled_home_page_asks_for_no_more_frames() {
    let mut a = app(12);
    assert!(!a.needs_redraw());
    assert_eq!(a.wait_ms(), 0);
    step(&mut a, &[]);
    assert!(!a.needs_redraw());
}

#[test]
fn a_scrolling_list_asks_for_frames_then_rests() {
    let mut a = app(60);
    assert!(!a.needs_redraw());
    a.ui.scroll_to_row(zap_glass::screen::list(), 40, 120.0);
    step(&mut a, &[]);
    assert!(a.needs_redraw(), "a scroll animation needs frames");
    let mut quiet = false;
    for _ in 0..600 {
        step(&mut a, &[]);
        if !a.needs_redraw() {
            quiet = true;
            break;
        }
    }
    assert!(quiet, "the scroll should settle");
}

#[test]
fn a_touch_focus_animation_asks_for_frames_then_rests() {
    let mut a = app(12);
    assert!(!a.needs_redraw());
    a.ui.focus_row(zap_glass::screen::list(), 1, 120.0);
    step(&mut a, &[]);
    assert!(a.needs_redraw(), "a focus animation needs frames");
    let mut quiet = false;
    for _ in 0..600 {
        step(&mut a, &[]);
        if !a.needs_redraw() {
            quiet = true;
            break;
        }
    }
    assert!(quiet, "the focus animation should settle");
}
