use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs};
use glass_bench::core::SizeClass;
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, Canned, StillView, scale_for};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::stream_page::{XL_VIDEO_MAX_H_72_DVH, chat, video_area};

const SIZES: [(f32, f32, SizeClass); 4] = [
    (390.0, 844.0, SizeClass::Compact),
    (412.0, 900.0, SizeClass::Compact),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
];

fn app_at(w: f32, h: f32) -> App {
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
    app.show(StillView::Watch);
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn rect(app: &App, id: glass_bench::widgets::Id) -> Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn the_size_class_decides_where_the_chat_goes() {
    for (w, h, class) in SIZES {
        let app = app_at(w, h);
        let v = rect(&app, video_area());
        let c = rect(&app, chat());
        assert!(v.w > 0.0 && c.w > 0.0, "{w}");
        if class.side_nav() {
            assert!(c.x >= v.right() - 0.5, "chat beside the video at {w}");
        } else {
            assert!(c.y >= v.bottom() - 0.5, "chat below the video at {w}");
            assert!((v.w - w).abs() < 1.0, "video spans the phone at {w}");
        }
    }
}

#[test]
fn the_video_keeps_sixteen_by_nine_within_its_height_bound() {
    for (w, h, _) in SIZES {
        let app = app_at(w, h);
        let v = rect(&app, video_area());
        assert!(v.h <= v.w * 9.0 / 16.0 + 1.0, "{w}: {v:?}");
        assert!(v.h <= h * XL_VIDEO_MAX_H_72_DVH + 1.0, "{w}");
    }
}

#[test]
fn nothing_sticks_out_sideways_and_controls_do_not_overlap() {
    for (w, h, class) in SIZES {
        let app = app_at(w, h);
        let window = Rect::new(0.0, 0.0, w, h);
        let mut controls = Vec::new();
        for (i, n) in app.ui.tree.nodes.iter().enumerate() {
            if n.rect.w <= 0.0 {
                continue;
            }
            assert!(
                n.rect.x >= -0.5 && n.rect.right() <= w + 0.5,
                "{:?}#{i} {:?} sideways at {w} ({})",
                n.kind,
                n.rect,
                class.name()
            );
            if n.focusable() && n.rect.y >= 0.0 && n.rect.bottom() <= h {
                controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
            }
        }
        for c in &controls {
            assert!(
                outside(c.value, window, 0.5).is_none(),
                "{} at {w}",
                c.label
            );
        }
        assert!(
            overlapping_pairs(&controls, 0.5).is_empty(),
            "overlap at {w}"
        );
    }
}

#[test]
fn the_full_window_video_takes_what_the_controls_leave() {
    use zap_glass::stream_page::controls_id;
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.watch.as_mut().unwrap().theatre = true;
        let mut m = FixedMeasure::default();
        for _ in 0..4 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let v = rect(&app, video_area());
        let c = rect(&app, controls_id());
        assert!(v.h > 0.0 && c.h > 0.0, "{w}: video {v:?} controls {c:?}");
        assert!(c.y >= v.bottom() - 0.5, "controls under the video at {w}");
        assert!(c.bottom() <= h + 0.5, "controls inside the window at {w}");
        assert!(v.bottom() + c.h <= h + 0.5, "{w}");
    }
}

#[test]
fn a_canned_frame_paints_at_every_size() {
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.show_canned(Canned::gradient(64, 36));
        let p = app.paint(w, h, None);
        assert!(!p.items.is_empty());
    }
}

#[test]
fn a_stopped_stream_offers_a_retry_over_its_last_picture() {
    use zap_glass::player_state::Phase;
    use zap_glass::stream_page::retry;
    for phase in Phase::samples() {
        let stopped = matches!(phase, Phase::Failed { .. } | Phase::Ended);
        for (w, h, _) in SIZES {
            let mut app = app_at(w, h);
            app.show_canned(Canned::gradient(64, 36));
            let state = &mut app.watch.as_mut().unwrap().state;
            state.frames = 3;
            state.phase = phase.clone();
            let mut m = FixedMeasure::default();
            for _ in 0..3 {
                app.frame(&[], 1.0 / 60.0, &mut m);
            }
            let b = rect(&app, retry());
            assert_eq!(
                b.w > 0.0 && b.h > 0.0,
                stopped,
                "{} at {w}: {b:?}",
                phase.name()
            );
        }
    }
}

#[test]
fn the_video_backdrop_never_covers_the_status_or_the_retry_button() {
    use glass_bench::render::Item;
    use zap_glass::player_state::Phase;
    use zap_glass::stream_page::retry;
    for phase in Phase::samples() {
        for (w, h, _) in SIZES {
            let mut app = app_at(w, h);
            app.watch.as_mut().unwrap().canned = false;
            let state = &mut app.watch.as_mut().unwrap().state;
            state.frames = 0;
            state.phase = phase.clone();
            let status = state.status_line();
            let mut m = FixedMeasure::default();
            for _ in 0..3 {
                app.frame(&[], 1.0 / 60.0, &mut m);
            }
            let painted = app.paint(w, h, None);
            let v = rect(&app, video_area());
            let at = |want: &dyn Fn(&Item) -> bool| painted.items.iter().position(want);
            let backdrop = at(&|i| {
                matches!(i, Item::Quad(q, _)
                    if q.rect == [v.x, v.y, v.w, v.h] && q.c0 == [0.0, 0.0, 0.0, 1.0])
            })
            .expect("no backdrop");
            let text = at(&|i| matches!(i, Item::Text(t) if t.text == status))
                .unwrap_or_else(|| panic!("{status} not painted at {w}"));
            assert!(backdrop < text, "{status} is under the backdrop at {w}");
            if rect(&app, retry()).w > 0.0 {
                let button = at(&|i| matches!(i, Item::Text(t) if t.text == "Try again"))
                    .expect("no button text");
                assert!(backdrop < button, "Try again is under the backdrop at {w}");
            }
        }
    }
}

#[test]
fn every_phase_has_a_sample_and_a_layout_at_every_size() {
    use zap_glass::player_state::{PHASE_NAMES, Phase};
    let samples = Phase::samples();
    let mut names: Vec<_> = samples.iter().map(|p| p.name()).collect();
    names.sort();
    let mut want = PHASE_NAMES.to_vec();
    want.sort();
    assert_eq!(names, want, "a Phase has no sample");
    for phase in samples {
        for (w, h, _) in SIZES {
            let mut app = app_at(w, h);
            app.watch.as_mut().unwrap().state.phase = phase.clone();
            let mut m = FixedMeasure::default();
            for _ in 0..3 {
                app.frame(&[], 1.0 / 60.0, &mut m);
            }
            assert!(rect(&app, video_area()).w > 0.0, "{} at {w}", phase.name());
            let painted = app.paint(w, h, None);
            assert!(!painted.items.is_empty(), "{} at {w}", phase.name());
        }
    }
}
