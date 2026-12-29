use std::path::Path;
use std::rc::Rc;

use glasswork::core::input::{Button, Event, KeyName, Mods, Point};
use glasswork::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::config::{ConfigStore, RedbStore};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::player_state::{Effect, Sound};
use zap_glass::screen::Page;
use zap_glass::stream_page;

const NOW: u64 = 1_700_000_000;
const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn hex(n: u8) -> String {
    format!("{n:02x}").repeat(32)
}

fn event(n: u8, kind: u16, extra: [&str; 2]) -> RawEvent {
    RawEvent {
        id: hex(n),
        pubkey: hex(9),
        created_at: NOW - u64::from(n),
        kind,
        tags: [
            ["d", &n.to_string()],
            ["title", "night"],
            ["status", "live"],
            extra,
        ]
        .iter()
        .map(|t| t.map(String::from).to_vec())
        .collect(),
        content: String::new(),
        sig: String::new(),
    }
}

fn events() -> Vec<RawEvent> {
    let url = ["url", "https://example.invalid/clip.mp4"];
    vec![
        event(1, 30311, ["streaming", "https://example.invalid/live.m3u8"]),
        event(2, 21, url),
        event(3, 22, url),
        event(4, 22, url),
    ]
}

fn pages() -> Vec<Page> {
    let stream = streams_from(&events())[0].id.clone();
    vec![
        Page::Stream(stream),
        Page::Video(hex(2)),
        Page::Short(hex(3)),
    ]
}

fn step(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    app.frame(&[], 1.0 / 60.0, &mut m);
}

fn app(store: &Path, page: Page, (w, h): (f32, f32)) -> (App, Rc<RedbStore>) {
    let store = Rc::new(RedbStore::open(store).unwrap());
    let events = events();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        NOW,
    );
    app.set_social(Social::from_events(&events, NOW, None));
    app.use_settings(store.clone()).unwrap();
    for _ in 0..4 {
        step(&mut app, &[]);
    }
    (app, store)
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

fn click(app: &mut App, id: Id) {
    let node = app.ui.tree.find(id).expect("laid out");
    let (x, y) = app.ui.tree.nodes[node as usize].rect.center();
    step(app, &[Event::PointerMoved(Point { x, y })]);
    for down in [true, false] {
        let button = Button::Left;
        step(app, &[Event::PointerButton { button, down }]);
    }
}

fn sound(app: &App) -> (bool, u32) {
    let state = &app.watch.as_ref().expect("a player").state;
    (state.muted, state.volume)
}

fn stored(store: &RedbStore) -> (Option<String>, Option<String>) {
    (
        store.get("player.muted").unwrap(),
        store.get("player.volume").unwrap(),
    )
}

#[test]
fn every_player_reopens_with_the_saved_volume_and_mute() {
    for size in SIZES {
        for page in pages() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("config.redb");
            let store = RedbStore::open(&path).unwrap();
            store.set("player.volume", "40").unwrap();
            drop(store);
            {
                let (mut app, _store) = app(&path, page.clone(), size);
                assert_eq!(sound(&app), (false, 40), "{page:?} {size:?}");
                click(&mut app, stream_page::mute());
                assert_eq!(sound(&app), (true, 40), "{page:?} {size:?}");
            }
            for other in pages() {
                let (app, _store) = app(&path, other.clone(), size);
                assert_eq!(sound(&app), (true, 40), "{page:?} then {other:?} {size:?}");
            }
        }
    }
}

#[test]
fn a_volume_set_by_key_is_there_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.redb");
    for size in SIZES {
        let set = {
            let (mut app, store) = app(&path, pages()[0].clone(), size);
            key(&mut app, KeyName::Down);
            let set = sound(&app).1;
            assert_eq!(stored(&store).1, Some(set.to_string()));
            set
        };
        let (app, _store) = app(&path, pages()[1].clone(), size);
        assert_eq!(sound(&app), (false, set));
        assert!(set < 100);
    }
}

#[test]
fn a_dragged_volume_is_saved_when_let_go() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, store) = app(
        &dir.path().join("config.redb"),
        pages()[0].clone(),
        SIZES[1],
    );
    let node = app.ui.tree.find(stream_page::volume()).expect("a slider");
    let r = app.ui.tree.nodes[node as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    step(
        &mut app,
        &[Event::PointerMoved(Point { x, y }), button(true)],
    );
    let to = Point {
        x: r.x + r.w * 0.25,
        y,
    };
    step(&mut app, &[Event::PointerMoved(to)]);
    let held = sound(&app).1;
    assert!(held < 100, "{held}");
    assert_eq!(stored(&store), (None, None));
    step(&mut app, &[button(false)]);
    step(&mut app, &[]);
    assert_eq!(stored(&store).1, Some(sound(&app).1.to_string()));
}

#[test]
fn the_next_short_keeps_the_sound() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.redb");
    let (mut app, _store) = app(&path, Page::Short(hex(3)), SIZES[1]);
    key(&mut app, KeyName::Char('m'));
    key(&mut app, KeyName::Down);
    for _ in 0..60 {
        step(&mut app, &[]);
    }
    assert_eq!(app.shell.page, Page::Short(hex(4)));
    assert_eq!(sound(&app), (true, 100));
}

#[test]
fn a_clip_preview_uses_the_saved_sound_and_the_hero_stays_silent() {
    let sound = Sound {
        muted: false,
        volume: 40,
    };
    let audio = |ambient| zap_glass::preview::audio(ambient, sound);
    assert_eq!(
        audio(false),
        Effect::ApplyAudio {
            muted: false,
            volume: 40
        }
    );
    assert_eq!(
        audio(true),
        Effect::ApplyAudio {
            muted: true,
            volume: 0
        }
    );
}

#[test]
fn the_sound_settings_are_read_and_written_by_the_cli() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_zap-glass"))
            .args(args)
            .env("ZAP_GLASS_HOME", dir.path())
            .output()
            .unwrap()
    };
    for (key, value, bad) in [
        ("player.volume", "35", "101"),
        ("player.muted", "true", "loud"),
    ] {
        assert!(run(&["config", "set", key, value]).status.success());
        assert!(!run(&["config", "set", key, bad]).status.success());
        let got = run(&["config", "get", key]);
        assert!(String::from_utf8_lossy(&got.stdout).contains(value));
    }
}
