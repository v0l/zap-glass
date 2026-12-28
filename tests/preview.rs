use glass_bench::{Color, Painter, Rect, Renderer};
use zap_glass::loader::{Family, Progress, Snapshot};
use zap_glass::preview::{round_corners, wanted};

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
    assert_eq!(app.preview_opens(), 0, "opened while the feeds were settling");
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
