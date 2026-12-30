use std::time::Duration;

use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork::widgets::{FixedMeasure, Id};

use zap_glass::app::{App, StillView, scale_for};
use zap_glass::model::{RawEvent, Status, streams_from};
use zap_glass::player_state::Phase;
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::{chat_screen, stream_page};

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn step(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
}

fn app_at((w, h): (f32, f32), status: Status) -> App {
    let mut events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    for e in &mut events {
        e.tags.retain(|t| t[0] != "relays");
    }
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut streams = streams_from(&events);
    for s in &mut streams {
        s.status = status;
    }
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        Page::Stream(SAMPLE_STREAM_ID.to_string()),
        streams,
        now,
    );
    app.show(StillView::Watch);
    for _ in 0..4 {
        step(&mut app, &[]);
    }
    app.watch.as_mut().unwrap().state.phase = Phase::Playing;
    step(&mut app, &[]);
    app
}

fn centre(app: &App, id: Id) -> Point {
    let i = app.ui.tree.find(id).unwrap_or_else(|| panic!("no {id:?}"));
    let (x, y) = app.ui.tree.nodes[i as usize].rect.center();
    Point { x, y }
}

fn click(app: &mut App, id: Id) {
    let at = centre(app, id);
    step(app, &[Event::PointerMoved(at)]);
    for down in [true, false] {
        let button = Button::Left;
        step(app, &[Event::PointerButton { button, down }]);
    }
    step(app, &[]);
}

fn tap(app: &mut App, id: Id) {
    let at = centre(app, id);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        step(app, &[Event::Touch { id: 1, phase, at }]);
    }
    step(app, &[]);
}

fn key(app: &mut App, key: KeyName) {
    for down in [true, false] {
        step(
            app,
            &[Event::Key {
                key,
                down,
                mods: Mods::default(),
                repeat: false,
            }],
        );
    }
}

fn state(app: &App) -> &zap_glass::player_state::PlayerState {
    &app.watch.as_ref().unwrap().state
}

fn full_screen(app: &App) -> bool {
    app.watch.as_ref().unwrap().full_screen
}

#[test]
fn a_click_on_the_live_picture_pauses_and_plays() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        click(&mut app, stream_page::surface());
        assert!(!state(&app).wants_play, "{size:?}");
        click(&mut app, stream_page::surface());
        assert!(state(&app).wants_play, "{size:?}");
    }
}

#[test]
fn a_touch_on_the_picture_leaves_it_playing() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        tap(&mut app, stream_page::surface());
        assert!(state(&app).wants_play, "{size:?}");
    }
}

#[test]
fn space_k_m_and_f_act_after_a_click_on_the_picture() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        click(&mut app, stream_page::surface());
        for (name, plays) in [(KeyName::Space, true), (KeyName::Char('k'), false)] {
            key(&mut app, name);
            assert_eq!(state(&app).wants_play, plays, "{size:?} {name:?}");
        }
        let muted = state(&app).muted;
        key(&mut app, KeyName::Char('m'));
        assert_eq!(state(&app).muted, !muted, "{size:?}");
        key(&mut app, KeyName::Char('f'));
        assert!(full_screen(&app), "{size:?}");
        key(&mut app, KeyName::Char('f'));
        assert!(!full_screen(&app), "{size:?}");
    }
}

fn frames(app: &mut App) {
    for _ in 0..4 {
        step(app, &[]);
    }
}

fn alone_in_the_window(app: &App, (w, h): (f32, f32)) -> bool {
    let i = app.ui.tree.find(stream_page::video_area()).unwrap();
    let r = app.ui.tree.nodes[i as usize].rect;
    r.x < 0.5 && r.y < 0.5 && (r.w - w).abs() < 0.5 && (r.h - h).abs() < 0.5
}

#[test]
fn the_full_screen_button_takes_the_window_and_the_player_and_back() {
    for size in SIZES {
        for status in [Status::Live, Status::Ended] {
            let mut app = app_at(size, status);
            assert_eq!(app.take_fullscreen(), None, "{size:?}");
            click(&mut app, stream_page::fullscreen());
            frames(&mut app);
            assert_eq!(app.take_fullscreen(), Some(true), "{size:?}");
            assert!(alone_in_the_window(&app, size), "{size:?} {status:?}");
            click(&mut app, stream_page::fullscreen());
            frames(&mut app);
            assert_eq!(app.take_fullscreen(), Some(false), "{size:?}");
            assert!(!alone_in_the_window(&app, size), "{size:?}");
        }
    }
}

#[test]
fn f_escape_and_a_double_click_go_to_full_screen_and_back() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        click(&mut app, stream_page::surface());
        step(&mut app, &[]);
        key(&mut app, KeyName::Char('f'));
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?}");
        key(&mut app, KeyName::Escape);
        assert_eq!(app.take_fullscreen(), Some(false), "{size:?}");
        for _ in 0..60 {
            step(&mut app, &[]);
        }
        let playing = state(&app).wants_play;
        for want in [true, false] {
            click(&mut app, stream_page::surface());
            click(&mut app, stream_page::surface());
            assert_eq!(app.take_fullscreen(), Some(want), "{size:?}");
            assert_eq!(state(&app).wants_play, playing, "{size:?}");
            for _ in 0..60 {
                step(&mut app, &[]);
            }
        }
    }
}

#[test]
fn a_full_screen_left_by_the_system_closes_the_full_screen_player() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        click(&mut app, stream_page::fullscreen());
        assert_eq!(app.take_fullscreen(), Some(true));
        app.fullscreen_changed(true);
        app.fullscreen_changed(false);
        frames(&mut app);
        assert!(!full_screen(&app), "{size:?}");
        assert_eq!(app.take_fullscreen(), None, "{size:?}");
    }
}

#[test]
fn leaving_the_page_leaves_full_screen() {
    let mut app = app_at(SIZES[1], Status::Live);
    click(&mut app, stream_page::fullscreen());
    assert_eq!(app.take_fullscreen(), Some(true));
    app.open(Page::Home);
    frames(&mut app);
    assert_eq!(app.take_fullscreen(), Some(false));
}

#[test]
fn up_and_down_change_the_volume() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        click(&mut app, stream_page::surface());
        app.watch.as_mut().unwrap().state.volume = 50;
        key(&mut app, KeyName::Up);
        assert_eq!(state(&app).volume, 53, "{size:?}");
        key(&mut app, KeyName::Down);
        key(&mut app, KeyName::Down);
        assert_eq!(state(&app).volume, 47, "{size:?}");
    }
}

#[test]
fn left_and_right_seek_a_replay_by_ten_seconds() {
    for size in SIZES {
        let mut app = app_at(size, Status::Ended);
        click(&mut app, stream_page::surface());
        let s = &mut app.watch.as_mut().unwrap().state;
        s.total = Some(Duration::from_secs(600));
        s.at = Duration::from_secs(100);
        for (name, at) in [
            (KeyName::Right, 110),
            (KeyName::Char('l'), 120),
            (KeyName::Left, 110),
            (KeyName::Char('j'), 100),
        ] {
            key(&mut app, name);
            assert_eq!(state(&app).at.as_secs(), at, "{size:?} {name:?}");
        }
    }
}

#[test]
fn typing_in_the_chat_leaves_the_player_alone() {
    let mut app = app_at(SIZES[1], Status::Live);
    app.chat.signed_in = true;
    step(&mut app, &[]);
    step(&mut app, &[]);
    click(&mut app, chat_screen::composer());
    assert!(app.ui.text.typing());
    let muted = state(&app).muted;
    for name in [
        KeyName::Char('m'),
        KeyName::Char('f'),
        KeyName::Space,
        KeyName::Char('k'),
    ] {
        key(&mut app, name);
    }
    assert_eq!(state(&app).muted, muted);
    assert!(state(&app).wants_play);
    assert!(!full_screen(&app));
}
