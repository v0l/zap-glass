use glass_bench::{Color, Painter, Rect, Renderer};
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
