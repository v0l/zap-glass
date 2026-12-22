use std::sync::Arc;

use glass_bench::render::TextMeasurer;
use glass_bench::ui::BadgeMark as Mark;
use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::badge::{tile_badge_layout, zap_mark};
use zap_glass::browse::compact_sats;
use zap_glass::theme::app_theme;

const SATS: [u64; 3] = [4_200, 420, 1_234_567];
const VIEWERS: [u64; 3] = [1, 31, 100_000];
const THUMB_WIDTHS_DP: [f32; 4] = [366.0, 228.0, 270.0, 450.0];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

#[test]
fn the_status_pill_and_the_zap_badge_never_overlap_on_any_thumbnail_width() {
    let mut r = renderer();
    let theme = app_theme();
    for w in THUMB_WIDTHS_DP {
        let thumb = Rect::new(0.0, 0.0, w, w * 9.0 / 16.0);
        for sats in SATS {
            for viewers in VIEWERS {
                let left = Some((Mark::Dot, format!("{viewers} watching")));
                let right = Some((zap_mark(), compact_sats(sats)));
                let (l, z) = tile_badge_layout(
                    &mut r as &mut dyn TextMeasurer,
                    &theme,
                    thumb,
                    left.as_ref(),
                    right.as_ref(),
                );
                let (l, z) = (l.unwrap(), z.unwrap());
                assert!(!overlaps(l, z), "{w} {sats} {viewers}: {l:?} {z:?}");
                assert!(l.x >= thumb.x && z.right() <= thumb.right() + 0.5);
                assert!(l.y >= thumb.y && z.bottom() <= thumb.bottom());
            }
        }
    }
}

#[test]
fn the_status_pill_sits_top_left_and_the_zap_badge_top_right_with_the_same_inset() {
    let mut r = renderer();
    let theme = app_theme();
    let thumb = Rect::new(20.0, 30.0, 300.0, 170.0);
    let left = Some((Mark::None, "Live".to_string()));
    let right = Some((zap_mark(), "4K".to_string()));
    let (l, z) = tile_badge_layout(&mut r, &theme, thumb, left.as_ref(), right.as_ref());
    let (l, z) = (l.unwrap(), z.unwrap());
    assert_eq!(l.x - thumb.x, thumb.right() - z.right());
    assert_eq!(l.y - thumb.y, z.y - thumb.y);
}
