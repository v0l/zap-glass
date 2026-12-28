use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs};
use glass_bench::core::SizeClass;
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::browse::Social;
use zap_glass::chat_screen::{list, zap_close, zap_pay};
use zap_glass::model::{RawEvent, show_titled, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::stream_page::{chat, zap};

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
        zap_glass::theme::app_look(),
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
fn every_field_of_the_stream_page_stays_above_a_raised_keyboard() {
    use glass_bench::core::input::{Event, Point, TouchPhase};
    use zap_glass::chat_screen::{composer, zap_amount, zap_comment};
    for (w, h) in [(360.0, 800.0), (390.0, 844.0), (412.0, 900.0)] {
        for (view, id) in [
            (StillView::Chat, composer()),
            (StillView::Zap, zap_amount()),
            (StillView::Zap, zap_comment()),
        ] {
            let mut app = app_at(w, h, view);
            let mut m = FixedMeasure::default();
            let r = rect(&app, id);
            assert!(r.h > 0.0, "{id:?} missing at {w}");
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                let at = Point {
                    x: r.x + r.w / 2.0,
                    y: r.y + r.h / 2.0,
                };
                app.frame(&[Event::Touch { id: 1, phase, at }], 1.0 / 60.0, &mut m);
            }
            let keyboard = h * 0.4;
            app.set_safe_area([0.0, 0.0, 0.0, keyboard]);
            for _ in 0..120 {
                app.frame(&[], 1.0 / 60.0, &mut m);
            }
            let r = rect(&app, id);
            assert!(
                r.h > 0.0 && r.y >= 0.0 && r.bottom() <= h - keyboard + 0.5,
                "{id:?} at {r:?} under the keyboard at {w}x{h}"
            );
        }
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
fn the_phone_zap_action_covers_no_chat_part_and_takes_a_tap() {
    use glass_bench::core::input::{Event, Point, TouchPhase};
    for (w, h) in [(390.0, 844.0), (412.0, 900.0)] {
        let mut events: Vec<RawEvent> =
            serde_json::from_str(include_str!("fixtures/site/stream.events.json")).unwrap();
        let now = events.iter().map(|e| e.created_at).max().unwrap();
        let title = "Blockfill: the weekly highscore chase in the browser";
        let id = show_titled(&mut events, title, now).unwrap();
        let mut app = App::with_view(
            zap_glass::theme::app_look(),
            scale_for(w, h, 1.0),
            Page::Stream(id),
            streams_from(&events),
            now,
        );
        app.set_social(Social::from_events(&events, now, None));
        app.seed_chat(&events, false);
        app.ui.inspect = true;
        let mut m = FixedMeasure::default();
        for _ in 0..24 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let action = rect(&app, zap());
        assert!(action.w > 0.0 && action.bottom() <= h, "{w}: {action:?}");
        let parts: Vec<(String, Rect)> = app
            .ui
            .named_parts()
            .map(|p| (p.name.to_string(), p.node.rect))
            .filter(|p| p.0 == "chat" || p.0.starts_with("chat."))
            .collect();
        assert!(parts.iter().any(|p| p.0.starts_with("chat.zappers.")));
        let list_rect = rect(&app, list());
        for (name, part) in parts {
            let part = if name.starts_with("chat.marker") {
                let top = part.y.max(list_rect.y);
                let bottom = part.bottom().min(list_rect.bottom());
                Rect::new(part.x, top, part.w, (bottom - top).max(0.0))
            } else {
                part
            };
            let apart = part.h <= 0.0
                || action.right() <= part.x
                || part.right() <= action.x
                || action.bottom() <= part.y
                || part.bottom() <= action.y;
            assert!(apart, "{w}: zap {action:?} covers {name} {part:?}");
        }
        let at = Point {
            x: action.x + action.w / 2.0,
            y: action.y + action.h / 2.0,
        };
        assert!(!app.chat.zap.open);
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            app.frame(&[Event::Touch { id: 1, phase, at }], 1.0 / 60.0, &mut m);
        }
        app.frame(&[], 1.0 / 60.0, &mut m);
        assert!(
            app.chat.zap.open,
            "{w}: the tap did not open the zap dialog"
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
