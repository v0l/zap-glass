use glass_bench::{Color, Painter, Rect};
use zap_glass::preview::{round_corners, wanted};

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
