mod common;

use std::time::{Duration, Instant};

use glass_bench::Rect;
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::event::FinalizeEvent;

use zap_glass::app::{App, StillView, scale_for};
use zap_glass::auth::Auth;
use zap_glass::browse::Social;
use zap_glass::model::{RawEvent, Status, streams_from};
use zap_glass::player_state::{Phase, SPEEDS};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;
use zap_glass::{login_screen, stream_page};

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn frames(app: &mut App, events: &[Event]) {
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
    app.ui.inspect = true;
    for _ in 0..4 {
        frames(&mut app, &[]);
    }
    app
}

fn rect(app: &App, id: Id) -> Rect {
    app.ui.responses.get(id).rect
}

fn tap(app: &mut App, id: Id) {
    let r = rect(app, id);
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
    frames(app, &[]);
    frames(app, &[]);
}

fn named(app: &App, name: &str) -> bool {
    app.ui.named_parts().any(|p| p.name == name)
}

#[test]
fn follow_publishes_the_list_and_the_button_goes_away() {
    for (i, size) in SIZES.into_iter().enumerate() {
        let relay = common::LocalRelay::start_with(120 + i as u16, None);
        let auth = Auth::new(Box::new(MemoryStore::default()));
        let keys = nostr::key::Keys::generate();
        auth.login_local(&keys).unwrap();
        let wait = Duration::from_secs(5);
        let c = Controller::new(auth, wait, wait, vec![relay.url.clone()]).unwrap();
        let mut app = app_at(size, Status::Live);
        app.attach(c);
        let viewer = keys.public_key().to_hex();
        app.set_social(Social::from_events(&[], 0, Some(&viewer)));
        for _ in 0..3 {
            frames(&mut app, &[]);
        }
        let host = app
            .view
            .streams
            .iter()
            .find(|s| s.id == SAMPLE_STREAM_ID)
            .unwrap()
            .host
            .clone();
        if size.0 < 500.0 {
            assert!(app.ui.tree.find(stream_page::follow()).is_none());
            continue;
        }
        tap(&mut app, stream_page::follow());
        assert!(!app.account.login.open, "{size:?}");
        let until = Instant::now() + Duration::from_secs(20);
        while !app.view.social.follows.contains(&host) {
            assert!(
                Instant::now() < until,
                "not followed at {size:?}: {}",
                app.chat.notice
            );
            std::thread::sleep(Duration::from_millis(20));
            frames(&mut app, &[]);
        }
        frames(&mut app, &[]);
        assert!(app.ui.tree.find(stream_page::follow()).is_none());
        assert!(app.ui.tree.find(login_screen::login_dialog()).is_none());
    }
}

#[test]
fn a_published_follow_list_stays_in_the_loader_snapshot() {
    use zap_glass::loader::{Loader, Setup};
    let keys = nostr::key::Keys::generate();
    let viewer = keys.public_key().to_hex();
    let host = nostr::key::Keys::generate().public_key().to_hex();
    let list = zap_glass::chat::follow_builder(None, &host, true)
        .unwrap()
        .finalize(&keys)
        .unwrap();
    let mut loader = Loader::start(Setup {
        relays: vec!["ws://127.0.0.1:1".to_string()],
        search_relays: Vec::new(),
        provider_relays: Vec::new(),
        wait: Duration::from_millis(200),
    })
    .unwrap();
    loader.set_viewer(Some(viewer));
    loader.hold(zap_glass::fetch::raw(&list));
    let until = Instant::now() + Duration::from_secs(10);
    while !loader.latest().social.follows.contains(&host) {
        assert!(Instant::now() < until, "the loader dropped the list");
        std::thread::sleep(Duration::from_millis(5));
        loader.poll();
    }
}

#[test]
fn live_goes_back_to_the_edge() {
    for size in SIZES {
        let mut app = app_at(size, Status::Live);
        let state = &mut app.watch.as_mut().unwrap().state;
        state.phase = Phase::Paused;
        state.wants_play = false;
        let before = state.reopens;
        frames(&mut app, &[]);
        tap(&mut app, stream_page::go_live());
        let state = &app.watch.as_ref().unwrap().state;
        assert_eq!(state.reopens, before + 1, "{size:?}");
        assert_eq!(state.phase, Phase::Opening, "{size:?}");
        assert!(state.wants_play, "{size:?}");
    }
}

#[test]
fn a_live_player_draws_no_seek_bar_and_no_picture_in_picture() {
    for size in SIZES {
        let app = app_at(size, Status::Live);
        assert!(named(&app, "player.control.1"), "{size:?}");
        assert!(!named(&app, "player.control.2"), "{size:?}");
        assert!(!named(&app, "player.control.6"), "{size:?}");
        assert!(app.ui.tree.find(stream_page::seek()).is_none(), "{size:?}");
    }
}

#[test]
fn a_replay_changes_speed_and_seeks() {
    for size in SIZES {
        let mut app = app_at(size, Status::Ended);
        let state = &mut app.watch.as_mut().unwrap().state;
        state.phase = Phase::Paused;
        state.total = Some(Duration::from_secs(600));
        frames(&mut app, &[]);
        assert!(!named(&app, "player.control.6"), "{size:?}");
        tap(&mut app, stream_page::speed());
        assert_eq!(app.watch.as_ref().unwrap().state.speed, SPEEDS[1]);
        if rect(&app, stream_page::seek()).w > 0.0 {
            tap(&mut app, stream_page::seek());
            for _ in 0..60 {
                frames(&mut app, &[]);
            }
            let at = app.watch.as_ref().unwrap().state.at.as_secs();
            assert!((240..=360).contains(&at), "{size:?} seeked to {at}");
        } else {
            assert!(size.0 < 500.0, "{size:?} has no seek bar");
        }
    }
}
