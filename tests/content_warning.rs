use std::rc::Rc;

use glass_bench::Rect;
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{DrawOp, FixedMeasure, Id};
use zap_glass::app::{App, look_named, scale_for};
use zap_glass::artwork::BLUR;
use zap_glass::browse::Social;
use zap_glass::config::{AGE_SETTING, ConfigStore, RedbStore};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, age_no, age_yes, card, root, video_card, video_filter};

const NOW: u64 = 1_700_000_000;
const HOST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const WIDTHS: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn event(id: &str, kind: u16, tags: &[[&str; 2]]) -> RawEvent {
    RawEvent {
        id: id.repeat(64),
        pubkey: HOST.to_string(),
        created_at: NOW - 60,
        kind,
        tags: tags.iter().map(|t| t.map(String::from).to_vec()).collect(),
        content: String::new(),
        sig: String::new(),
    }
}

fn stream(id: &str, status: &str) -> RawEvent {
    let image = format!("https://example.invalid/{id}.jpg");
    event(
        id,
        30311,
        &[
            ["d", id],
            ["title", "night show"],
            ["status", status],
            ["image", &image],
            ["streaming", "https://example.invalid/live.m3u8"],
            ["starts", "1699999000"],
            ["ends", "1699999900"],
            ["t", "irl"],
            ["content-warning", "nsfw"],
        ],
    )
}

fn video(id: &str, kind: u16) -> RawEvent {
    let image = format!("https://example.invalid/{id}.jpg");
    event(
        id,
        kind,
        &[
            ["d", id],
            ["title", "night clip"],
            ["image", &image],
            ["url", "https://example.invalid/clip.mp4"],
            ["duration", "61"],
            ["content-warning", "nsfw"],
        ],
    )
}

fn events() -> Vec<RawEvent> {
    vec![
        stream("a", "live"),
        stream("b", "ended"),
        video("c", 34235),
        video("d", 21),
        video("e", 22),
    ]
}

fn app(page: Page, size: (f32, f32)) -> App {
    let events = events();
    let scale = scale_for(size.0, size.1, 1.0);
    let mut app = App::with_view(
        look_named("zap_stream"),
        scale,
        page,
        streams_from(&events),
        NOW,
    );
    app.set_social(Social::from_events(&events, NOW, None));
    frames(&mut app, &[]);
    if matches!(app.shell.page, Page::Videos | Page::Shorts) {
        click(&mut app, video_filter(0));
    }
    app
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn pictures(app: &mut App) -> Vec<String> {
    app.ui.paint_ops();
    app.ui
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Picture { s, .. } => {
                Some(app.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize].to_string())
            }
            _ => None,
        })
        .filter(|s| s.contains("example.invalid"))
        .collect()
}

fn rect(app: &App, id: Id) -> Option<Rect> {
    let node = app.ui.tree.find(id)?;
    Some(app.ui.tree.nodes[node as usize].rect)
}

fn centre(app: &App, id: Id) -> Point {
    let r = rect(app, id).expect("laid out");
    Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    }
}

fn click(app: &mut App, id: Id) {
    let at = centre(app, id);
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(at), button(true)]);
    frames(app, &[button(false)]);
}

#[test]
fn every_page_of_tiles_blurs_content_with_a_warning() {
    let pages = [
        Page::parse("home", None),
        Page::parse("streams", None),
        Page::parse("tag", Some("irl")),
        Page::parse("search", Some("night")),
        Page::parse("category", Some("irl")),
        Page::parse("videos", None),
        Page::parse("shorts", None),
        Page::parse("profile", Some(HOST)),
        Page::parse(
            "video",
            Some(&Social::from_events(&events(), NOW, None).videos[0].key),
        ),
    ];
    for page in pages {
        let page = page.expect("page");
        for size in WIDTHS {
            let mut app = app(page.clone(), size);
            let shown = pictures(&mut app);
            let tiles: Vec<_> = shown
                .iter()
                .filter(|s| !s.ends_with("a.jpg") || !matches!(page, Page::Profile(_)))
                .filter(|s| !(matches!(page, Page::Video(_)) && s.ends_with("c.jpg")))
                .collect();
            assert!(
                tiles.iter().all(|s| s.starts_with(BLUR)),
                "{page:?} at {size:?}: {shown:?}"
            );
            if size.0 > 1000.0 || !matches!(page, Page::Video(_)) {
                assert!(
                    !tiles.is_empty(),
                    "{page:?} at {size:?} shows no tile: {shown:?}"
                );
            }
        }
    }
}

#[test]
fn the_age_gate_covers_a_warned_stream_until_answered_and_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let store = Rc::new(RedbStore::open(&dir.path().join("config.redb")).unwrap());
    let id = streams_from(&events())[0].id.clone();
    for size in WIDTHS {
        store.set(AGE_SETTING, "false").unwrap();
        let mut gated = app(Page::Stream(id.clone()), size);
        gated.use_settings(store.clone()).unwrap();
        frames(&mut gated, &[]);
        for button in [age_yes(), age_no()] {
            let r = rect(&gated, button).expect("gate button");
            assert!(r.x >= 0.0 && r.right() <= size.0, "{r:?} at {size:?}");
        }
        assert_eq!(rect(&gated, root()).unwrap().w, size.0);
        gated.ui.paint_ops();
        let drawn = gated.ui.ops_text.contains("ahead!");
        assert!(drawn, "title cut at {size:?}");

        click(&mut gated, age_no());
        assert_eq!(gated.shell.page, Page::Home);
        assert_eq!(store.get(AGE_SETTING).unwrap().as_deref(), Some("false"));

        let mut accepted = app(Page::Stream(id.clone()), size);
        accepted.use_settings(store.clone()).unwrap();
        frames(&mut accepted, &[]);
        click(&mut accepted, age_yes());
        assert!(rect(&accepted, age_yes()).is_none());
        assert_eq!(store.get(AGE_SETTING).unwrap().as_deref(), Some("true"));

        let mut again = app(Page::Stream(id.clone()), size);
        again.use_settings(store.clone()).unwrap();
        frames(&mut again, &[]);
        assert!(rect(&again, age_yes()).is_none());
    }
}

#[test]
fn a_tile_clears_on_hover_only_after_the_age_is_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Rc::new(RedbStore::open(&dir.path().join("config.redb")).unwrap());
    for accepted in [false, true] {
        store.set(AGE_SETTING, &accepted.to_string()).unwrap();
        for (page, id) in [
            (Page::parse("videos", None), video_card(0)),
            (Page::parse("tag", Some("irl")), card(0)),
        ] {
            let mut app = app(page.clone().unwrap(), WIDTHS[1]);
            app.use_settings(store.clone()).unwrap();
            frames(&mut app, &[]);
            let before = pictures(&mut app);
            let at = centre(&app, id);
            app.frame(
                &[Event::PointerMoved(at)],
                1.0 / 60.0,
                &mut FixedMeasure::default(),
            );
            assert!(!accepted || app.needs_redraw(), "{page:?}");
            frames(&mut app, &[]);
            let after = pictures(&mut app);
            let clear = |shown: &[String]| shown.iter().filter(|s| !s.starts_with(BLUR)).count();
            assert_eq!(clear(&before), 0, "{page:?}");
            assert_eq!(clear(&after), usize::from(accepted), "{page:?}");
        }
    }
}
