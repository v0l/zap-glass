use glasswork::Rect;
use glasswork::check::{Labelled, outside, overlapping_pairs};
use glasswork::core::SizeClass;
use glasswork::widgets::FixedMeasure;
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

fn rect(app: &App, id: glasswork::widgets::Id) -> Rect {
    app.ui.responses.get(id).rect
}

fn tap(app: &mut App, id: glasswork::widgets::Id) {
    let r = rect(app, id);
    assert!(r.w > 0.0, "{id:?} is not on screen");
    click(app, r.x + r.w / 2.0, r.y + r.h / 2.0);
}

fn click(app: &mut App, x: f32, y: f32) {
    use glasswork::core::input::{Button, Event, Point};
    let at = Point { x, y };
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    let mut m = FixedMeasure::default();
    for events in [
        vec![Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
        vec![],
        vec![],
    ] {
        app.frame(&events, 1.0 / 60.0, &mut m);
    }
}

#[test]
fn the_quality_button_opens_the_list_and_a_choice_closes_it() {
    use zap_glass::player_state::Quality;
    use zap_glass::stream_page::{quality, quality_option};
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.watch.as_mut().unwrap().state.qualities = vec![Quality {
            index: 7,
            height: Some(720),
            bitrate: 0,
        }];
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        tap(&mut app, quality());
        assert!(app.watch.as_ref().unwrap().qualities_open, "{w}");
        tap(&mut app, quality_option(1));
        let watch = app.watch.as_ref().unwrap();
        assert_eq!(watch.state.quality, Some(7), "{w}");
        assert!(!watch.qualities_open, "{w}");
    }
}

#[test]
fn the_quality_list_closes_on_escape_and_on_a_click_outside() {
    use glasswork::core::input::{Event, KeyName, Mods};
    use zap_glass::player_state::Quality;
    use zap_glass::stream_page::{quality, quality_list, quality_option};
    let escape = |app: &mut App| {
        for down in [true, false, false] {
            let key = Event::Key {
                key: KeyName::Escape,
                down,
                mods: Mods::default(),
                repeat: false,
            };
            app.frame(&[key], 1.0 / 60.0, &mut FixedMeasure::default());
        }
    };
    for (w, h, _) in SIZES {
        for full_screen in [false, true] {
            let mut app = app_at(w, h);
            let watch = app.watch.as_mut().unwrap();
            watch.full_screen = full_screen;
            watch.state.qualities = vec![Quality {
                index: 7,
                height: Some(720),
                bitrate: 0,
            }];
            app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            let page = app.shell.page.clone();
            let open = |app: &App| app.watch.as_ref().unwrap().qualities_open;

            tap(&mut app, quality());
            assert!(open(&app), "{w} {full_screen}");
            let (list, button) = (rect(&app, quality_option(1)), rect(&app, quality()));
            assert!(list.bottom() <= button.y, "{w} {list:?} {button:?}");
            assert!(list.right() <= w, "{w} {list:?}");
            let menu = rect(&app, quality_list());
            click(&mut app, menu.x + 1.0, menu.y + 1.0);
            assert!(open(&app), "inside the list {w} {full_screen}");
            escape(&mut app);
            assert!(!open(&app), "escape {w} {full_screen}");
            assert_eq!(app.shell.page, page, "{w}");
            assert_eq!(app.watch.as_ref().unwrap().full_screen, full_screen, "{w}");

            for at in [(w / 2.0, 2.0), (2.0, h - 2.0)] {
                tap(&mut app, quality());
                assert!(open(&app), "{w} {full_screen}");
                click(&mut app, at.0, at.1);
                assert!(!open(&app), "outside {at:?} {w} {full_screen}");
                assert_eq!(app.shell.page, page, "{w}");
            }

            tap(&mut app, quality());
            tap(&mut app, quality());
            assert!(!open(&app), "button again {w} {full_screen}");
            assert_eq!(app.watch.as_ref().unwrap().state.quality, None, "{w}");
        }
    }
}

#[test]
fn the_summary_opens_and_closes_on_a_tap() {
    use zap_glass::stream_page::about;
    for (w, h, class) in SIZES {
        if !class.side_nav() {
            continue;
        }
        let mut app = app_at(w, h);
        let id = app.watch.as_ref().unwrap().id.clone();
        let s = app.view.streams.iter_mut().find(|s| s.id == id).unwrap();
        s.summary = "long words ".repeat(30);
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        let closed = rect(&app, about()).h;
        tap(&mut app, about());
        assert!(rect(&app, about()).h > closed, "{w}");
        tap(&mut app, about());
        assert!((rect(&app, about()).h - closed).abs() < 0.5, "{w}");
    }
}

#[test]
fn every_tag_chip_opens_its_tag_page() {
    use zap_glass::stream_page::tag_chip;
    let tags = ["radio", "Music", "internal:art", "live"];
    let chips = ["radio", "Music", "live"];
    for (w, h, class) in SIZES {
        if !class.side_nav() {
            continue;
        }
        for summary in ["short".to_string(), "long words ".repeat(30)] {
            for (i, tag) in chips.iter().enumerate() {
                let mut app = app_at(w, h);
                let id = app.watch.as_ref().unwrap().id.clone();
                let s = app.view.streams.iter_mut().find(|s| s.id == id).unwrap();
                s.summary = summary.clone();
                s.tags = tags.iter().map(|t| t.to_string()).collect();
                settle(&mut app);
                scroll_to(&mut app, tag_chip(i), w, h);
                tap(&mut app, tag_chip(i));
                assert_eq!(app.page(), &Page::Tag(tag.to_string()), "{w} {i}");
            }
        }
    }
}

fn scroll_to(app: &mut App, id: glasswork::widgets::Id, width: f32, height: f32) {
    use glasswork::core::input::{Event, Point};
    let mut m = FixedMeasure::default();
    let at = Point {
        x: width * 0.4,
        y: height / 2.0,
    };
    for _ in 0..20 {
        let r = rect(app, id);
        if r.w > 0.0 && r.y + r.h < height - 80.0 {
            break;
        }
        let wheel = Event::Wheel {
            dx: 0.0,
            dy: -200.0,
            lines: false,
            mods: Default::default(),
        };
        app.frame(&[Event::PointerMoved(at), wheel], 0.1, &mut m);
        settle(app);
    }
}

#[test]
fn the_controls_hide_over_a_playing_picture_and_return_with_the_pointer() {
    use glasswork::core::input::{Event, Point};
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.show_canned(Canned::gradient(64, 36));
        let mut m = FixedMeasure::default();
        app.frame(&[], 1.0, &mut m);
        app.frame(&[], 1.5, &mut m);
        assert!(!app.watch.as_ref().unwrap().controls_shown(), "{w}");
        let at = Point { x: 10.0, y: 10.0 };
        app.frame(&[Event::PointerMoved(at)], 0.1, &mut m);
        assert!(app.watch.as_ref().unwrap().controls_shown(), "{w}");
    }
}

fn settle(app: &mut App) {
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

#[test]
fn a_loading_stream_shows_only_the_empty_player_box() {
    use zap_glass::screen::{back_streams, logo};
    for (w, h, class) in SIZES {
        let mut app = app_at(w, h);
        app.view.loading = true;
        app.open(Page::Stream("gone".to_string()));
        settle(&mut app);
        let video = rect(&app, video_area());
        assert!(video.w > 0.0 && video.h > 0.0, "{w}");
        if class == SizeClass::Compact {
            assert_eq!((video.x, video.y, video.w), (0.0, 0.0, w), "{w}");
            assert_eq!(rect(&app, logo()).w, 0.0, "{w}");
        }
        assert_eq!(rect(&app, chat()).w, 0.0, "{w}");
        assert_eq!(rect(&app, back_streams()).w, 0.0, "{w}");
    }
}

#[test]
fn an_unknown_stream_shows_the_not_found_page() {
    use zap_glass::screen::back_streams;
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.open(Page::Stream("gone".to_string()));
        settle(&mut app);
        assert!(rect(&app, back_streams()).w > 0.0, "{w}");
        assert_eq!(rect(&app, video_area()).w, 0.0, "{w}");
    }
}

#[test]
fn a_missing_stream_keeps_the_way_home_at_every_size() {
    use zap_glass::screen::logo;
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.open(Page::Stream("gone".to_string()));
        for _ in 0..3 {
            app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        }
        assert!(rect(&app, logo()).w > 0.0, "{w}");
    }
}

#[test]
fn the_video_corners_are_rounded_only_beside_the_chat() {
    use glasswork::Painter;
    use zap_glass::preview::round_corners;
    for (w, h, class) in SIZES {
        let mut app = app_at(w, h);
        app.show_canned(Canned::gradient(64, 36));
        let painted = app.paint(w, h, None);
        let mut corners = Painter::new(w, h);
        let ink = app.ui.look.theme.ink;
        round_corners(&mut corners, rect(&app, video_area()), 16.0, ink);
        let drawn: Vec<String> = painted.items.iter().map(|i| format!("{i:?}")).collect();
        let rounded = corners
            .items
            .iter()
            .all(|i| drawn.contains(&format!("{i:?}")));
        assert_eq!(rounded, class.side_nav(), "{w}");
    }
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
fn the_full_window_video_reaches_the_foot_with_the_controls_over_it() {
    use zap_glass::stream_page::controls_id;
    for (w, h, _) in SIZES {
        let mut app = app_at(w, h);
        app.watch.as_mut().unwrap().full_screen = true;
        let mut m = FixedMeasure::default();
        for _ in 0..4 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let v = rect(&app, video_area());
        let c = rect(&app, controls_id());
        assert!(
            (v.bottom() - h).abs() < 0.5,
            "video reaches the foot at {w}: {v:?}"
        );
        assert!((c.h - 44.0).abs() < 0.5, "{w}: {c:?}");
        assert!(
            (c.bottom() - v.bottom()).abs() < 0.5,
            "controls at the foot of the video at {w}: {c:?}"
        );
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
    use glasswork::render::Item;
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
