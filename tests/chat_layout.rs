use glass_bench::check::{Labelled, outside, overlapping_pairs};
use glass_bench::core::SizeClass;
use glass_bench::widgets::{FixedMeasure, Look};
use glass_bench::{Rect, Theme};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::chat_screen::{list, zap_close, zap_pay};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::stream_page::chat;

const SIZES: [(f32, f32, SizeClass); 4] = [
    (390.0, 844.0, SizeClass::Compact),
    (412.0, 900.0, SizeClass::Compact),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
];

fn app_at(w: f32, h: f32, view: StillView) -> App {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut app = App::with_view(
        Look::from_theme(Theme::zap_stream()),
        scale_for(w, h, 1.0),
        Page::Stream(SAMPLE_STREAM_ID.to_string()),
        streams_from(&events),
        now,
    );
    app.show(view);
    let mut m = FixedMeasure::default();
    for _ in 0..24 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn rect(app: &App, id: glass_bench::widgets::Id) -> Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn the_chat_sits_beside_the_video_wide_and_below_it_compact() {
    for (w, h, class) in SIZES {
        let app = app_at(w, h, StillView::Chat);
        let c = rect(&app, chat());
        assert!(c.w > 0.0 && c.h > 0.0, "{w}");
        assert!(c.right() <= w + 0.5 && c.bottom() <= h + 0.5, "{w}: {c:?}");
        if class.side_nav() {
            assert!(c.x > w / 2.0, "chat column at {w}");
        } else {
            assert!(c.x < 24.0 && c.w > w - 48.0, "chat sheet spans {w}");
        }
        assert!(rect(&app, list()).h > 0.0, "{w}");
    }
}

#[test]
fn chat_controls_stay_inside_the_window_and_do_not_overlap() {
    for (w, h, _) in SIZES {
        let app = app_at(w, h, StillView::Chat);
        let window = Rect::new(0.0, 0.0, w, h);
        let list_rect = rect(&app, list());
        let mut controls = Vec::new();
        for (i, n) in app.ui.tree.nodes.iter().enumerate() {
            if n.rect.w <= 0.0 || !n.focusable() {
                continue;
            }
            if n.rect.y < 0.0 || n.rect.bottom() > h {
                continue;
            }
            if n.rect.bottom() > list_rect.y
                && n.rect.y < list_rect.bottom()
                && n.rect.x >= list_rect.x
                && n.rect.bottom() > list_rect.bottom() + 0.5
            {
                panic!("a row control sticks out of the list at {w}: {:?}", n.rect);
            }
            assert!(outside(n.rect, window, 0.5).is_none(), "{w}");
            controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
        }
        let clipped: Vec<_> = controls
            .iter()
            .filter(|c| c.value.y >= list_rect.y && c.value.bottom() <= list_rect.bottom())
            .cloned()
            .collect();
        assert!(
            overlapping_pairs(&clipped, 0.5).is_empty(),
            "overlap at {w}"
        );
    }
}

#[test]
fn the_zap_sheet_fits_and_keeps_its_buttons_above_the_bottom_nav() {
    for (w, h, class) in SIZES {
        let app = app_at(w, h, StillView::Zap);
        let pay = rect(&app, zap_pay());
        let close = rect(&app, zap_close());
        assert!(pay.w > 0.0 && close.w > 0.0, "{w}");
        let floor = if class.side_nav() { h } else { h - 64.0 };
        assert!(pay.bottom() <= floor, "pay under the nav at {w}: {pay:?}");
        assert!(close.right() <= w + 0.5, "{w}");
        assert!(
            overlapping_pairs(
                &[Labelled::new("pay", pay), Labelled::new("close", close)],
                0.5
            )
            .is_empty()
        );
    }
}
