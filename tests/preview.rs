use glass_bench::{Color, Painter, Rect, Renderer};
use zap_glass::app::App;
use zap_glass::browse::Social;
use zap_glass::loader::{Family, Progress, Snapshot};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::preview::{round_corners, wanted};
use zap_glass::screen::Page;

mod support;

const HERO: &str = "http://127.0.0.1:1/live.m3u8";

#[test]
fn a_stream_update_with_the_same_featured_url_opens_the_preview_once() {
    let mut app = support::app_with("home", 1280.0, 800.0, None);
    let (gpu, _) = zap_glass::gpu::open(true).unwrap();
    let mut r = Renderer::new(gpu).unwrap();
    let mut streams = app.view.streams.clone();
    for s in streams.iter_mut() {
        s.streaming = Some(HERO.to_string());
    }
    app.set_streams(streams);
    app.drive(&[], 1.0 / 60.0, &mut r);
    let before = app.preview_opens();
    assert_eq!(before, 1, "the home hero opened {before} previews");
    let streams = app.view.streams.clone();
    for i in 0..3 {
        let mut update = streams.clone();
        update.reverse();
        for s in update.iter_mut() {
            s.watching = s.watching.map(|w| w + i + 1);
        }
        app.set_streams(update);
        app.view.now += 1;
        app.drive(&[], 1.0 / 60.0, &mut r);
    }
    assert_eq!(app.preview_opens(), 1, "a stream update reopened the hero");
}

#[test]
fn a_featured_stream_that_changes_while_feeds_settle_opens_the_preview_once() {
    let mut app = support::app_with("home", 1280.0, 800.0, None);
    let (gpu, _) = zap_glass::gpu::open(true).unwrap();
    let mut r = Renderer::new(gpu).unwrap();
    let streams = app.view.streams.clone();
    let featured = |app: &mut zap_glass::app::App, r: &mut Renderer, n: usize| {
        let mut update = streams.clone();
        for s in update.iter_mut() {
            s.streaming = Some(format!("http://127.0.0.1:1/{n}/live.m3u8"));
        }
        app.set_streams(update);
        app.drive(&[], 1.0 / 60.0, r);
    };
    app.view.settling = true;
    for n in 0..4 {
        featured(&mut app, &mut r, n);
    }
    assert_eq!(
        app.preview_opens(),
        0,
        "opened while the feeds were settling"
    );
    app.view.settling = false;
    featured(&mut app, &mut r, 3);
    app.view.settling = true;
    featured(&mut app, &mut r, 3);
    app.view.settling = false;
    featured(&mut app, &mut r, 3);
    assert_eq!(app.preview_opens(), 1);
}

#[test]
fn the_featured_stream_settles_when_the_live_and_zap_relays_have_answered() {
    let mut s = Snapshot::default();
    assert!(s.featured_settling(), "nothing asked yet");
    for family in [Family::Live, Family::Zaps] {
        let mut p = Progress::default();
        p.pending.insert("wss://relay".into());
        s.families.insert(family, p);
        assert!(s.featured_settling(), "{family:?} is still pending");
        s.families.get_mut(&family).unwrap().pending.clear();
        assert!(!s.featured_settling());
    }
}

#[test]
fn the_hero_previews_an_hls_stream_on_home_unless_motion_is_reduced() {
    let hls = Some("https://h/live.M3U8");
    assert_eq!(wanted(hls, true, false), hls);
    assert_eq!(wanted(hls, false, false), None);
    assert_eq!(wanted(hls, true, true), None);
    assert_eq!(wanted(Some("moq://h/x"), true, false), None);
    assert_eq!(wanted(None, true, false), None);
}

const KEY: &str = "1111111111111111111111111111111111111111111111111111111111111111";

fn clip_events() -> Vec<RawEvent> {
    serde_json::from_value(serde_json::json!([{
        "id": format!("{:064x}", 7),
        "pubkey": KEY,
        "kind": 1313,
        "created_at": 100,
        "content": "",
        "sig": "",
        "tags": [["p", KEY], ["r", "https://127.0.0.1:1/clip.mp4"]],
    }]))
    .unwrap()
}

#[test]
fn tapping_a_clip_plays_it_in_the_clip_tile_and_not_the_hero() {
    let events = clip_events();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        zap_glass::app::scale_for(1280.0, 800.0, 1.0),
        Page::Profile(KEY.to_string()),
        streams_from(&[]),
        200,
    );
    app.set_social(Social::from_events(&events, 200, None));
    app.shell.profile_tab = (KEY.to_string(), 2);
    let (gpu, _) = zap_glass::gpu::open(true).unwrap();
    let mut r = Renderer::new(gpu).unwrap();
    app.frame(&[], 1.0 / 60.0, &mut r);
    app.drive(&[], 1.0 / 60.0, &mut r);
    assert_eq!(app.preview_opens(), 0);
    app.view.clip_playing = Some(0);
    app.drive(&[], 1.0 / 60.0, &mut r);
    assert_eq!(app.preview_opens(), 1);
    let mut m = glass_bench::widgets::FixedMeasure::default();
    app.frame(&[], 1.0 / 60.0, &mut m);
    let tree = &app.ui.tree;
    let shown = tree
        .nodes
        .iter()
        .filter(|n| n.kind == glass_bench::widgets::Kind::Picture)
        .map(|n| tree.node_text(n).to_string())
        .any(|t| t.starts_with(zap_glass::artwork::PREVIEW));
    assert!(shown, "the clip tile held no preview picture");
}

#[test]
fn the_preview_corners_are_painted_over() {
    let mut p = Painter::new(200.0, 200.0);
    round_corners(
        &mut p,
        Rect::new(20.0, 20.0, 100.0, 60.0),
        16.0,
        Color::BLACK,
    );
    assert_eq!(p.ring_rects(), [Rect::new(4.0, 4.0, 132.0, 92.0)]);
}
