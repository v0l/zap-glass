use std::sync::{Arc, Mutex};

use glasswork::Rect;
use glasswork::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::dashboard_live::{end_stream, open_raid, pop_out, raid_go, raid_target};
use zap_glass::live_dashboard::{Modal, open_settings, stream_choice};
use zap_glass::live_screen::LiveIntent;
use zap_glass::stream_page;

const SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

fn frames(app: &mut App) {
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

fn streaming(w: f32, h: f32, manual: bool) -> App {
    let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
    app.ui.inspect = true;
    app.show(StillView::Streaming { manual });
    frames(&mut app);
    app
}

fn rect(app: &App, id: Id) -> Option<Rect> {
    let i = app.ui.tree.find(id)?;
    Some(app.ui.tree.nodes[i as usize].rect)
}

fn named(app: &App, name: &str) -> Rect {
    let found = app.ui.named_parts().find(|p| p.name == name);
    found.unwrap_or_else(|| panic!("{name} shown")).node.rect
}

#[test]
fn a_click_in_the_selector_switches_between_live_streams() {
    for (w, h) in SIZES {
        let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
        app.ui.inspect = true;
        app.show(StillView::StreamingTwo);
        frames(&mut app);
        let other = app.live.live_streams[0].coordinate.clone();
        for i in 0..2 {
            let row = named(&app, &format!("live.streams.{i}"));
            assert!(
                row.x >= 0.0 && row.x + row.w <= app.ui.tree.width,
                "{w}: {row:?}"
            );
        }
        click(&mut app, stream_choice(0));
        frames(&mut app);
        assert_eq!(app.live.current.as_ref().unwrap().coordinate, other, "{w}");
    }
    assert!(rect(&streaming(390.0, 844.0, false), stream_choice(0)).is_none());
}

fn click(app: &mut App, id: Id) {
    use glasswork::core::input::{Button, Event, Point};
    let (x, y) = rect(app, id).expect("control shown").center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    for e in [
        Event::PointerMoved(Point { x, y }),
        button(true),
        button(false),
    ] {
        app.frame(&[e], 1.0 / 60.0, &mut FixedMeasure::default());
    }
    frames(app);
}

#[test]
fn the_live_view_stacks_below_1280_and_has_three_columns_from_there() {
    for (w, h) in SIZES {
        let app = streaming(w, h, false);
        let [player, chatters, zaps, chat] =
            ["live.player", "live.chatters", "live.zaps", "live.chat"].map(|n| named(&app, n));
        for r in [player, chatters, zaps, chat] {
            assert!(r.x >= 0.0 && r.right() <= w + 0.5, "{w}: {r:?}");
        }
        if w >= 1280.0 {
            assert!(player.right() <= zaps.x && zaps.right() <= chat.x, "{w}");
            assert!((chat.w - 380.0).abs() < 1.0, "{w}: {}", chat.w);
            if w == 1280.0 {
                assert!((player.w - 335.5).abs() < 1.0, "{w}: {}", player.w);
                assert!((zaps.w - 268.5).abs() < 1.0, "{w}: {}", zaps.w);
            }
        } else {
            assert!(player.bottom() <= chatters.y && chatters.bottom() <= zaps.y);
            assert!(zaps.bottom() <= chat.y, "{w}");
        }
    }
}

#[test]
fn a_manual_stream_offers_end_and_a_provider_stream_offers_settings() {
    for (w, h) in SIZES {
        let manual = streaming(w, h, true);
        assert!(rect(&manual, end_stream()).is_some());
        assert!(rect(&manual, open_settings()).is_none());
        let hosted = streaming(w, h, false);
        assert!(rect(&hosted, end_stream()).is_none());
        assert!(rect(&hosted, open_settings()).is_some());
        for app in [&manual, &hosted] {
            let raid = rect(app, open_raid()).expect("raid shown");
            assert!(raid.right() <= w + 0.5, "{w}: {raid:?}");
            assert!(rect(app, stream_page::play()).is_some(), "{w}: player");
        }
    }
}

#[test]
fn the_dashboard_player_goes_to_full_screen_and_back() {
    for (w, h) in SIZES {
        let mut app = streaming(w, h, true);
        click(&mut app, stream_page::fullscreen());
        frames(&mut app);
        assert_eq!(app.take_fullscreen(), Some(true), "{w}");
        let v = rect(&app, stream_page::video_area()).expect("video");
        assert!((v.w - w).abs() < 0.5 && (v.h - h).abs() < 0.5, "{w}: {v:?}");
        click(&mut app, stream_page::fullscreen());
        frames(&mut app);
        assert_eq!(app.take_fullscreen(), Some(false), "{w}");
        click(&mut app, stream_page::surface());
        click(&mut app, stream_page::surface());
        frames(&mut app);
        assert_eq!(app.take_fullscreen(), Some(true), "{w} double");
        key(&mut app, glasswork::core::input::KeyName::Escape);
        assert_eq!(app.take_fullscreen(), Some(false), "{w} escape");
        key(&mut app, glasswork::core::input::KeyName::Char('f'));
        assert_eq!(app.take_fullscreen(), Some(true), "{w} f");
    }
}

fn key(app: &mut App, key: glasswork::core::input::KeyName) {
    use glasswork::core::input::{Event, Mods};
    for down in [true, false] {
        let event = Event::Key {
            key,
            down,
            mods: Mods::default(),
            repeat: false,
        };
        app.frame(&[event], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

#[test]
fn end_stream_and_pop_out_act_on_the_current_stream() {
    let mut app = streaming(1280.0, 800.0, true);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let sink = opened.clone();
    app.open_url = Box::new(move |url| {
        sink.lock().unwrap().push(url.to_string());
        Ok(())
    });
    click(&mut app, pop_out());
    let urls = opened.lock().unwrap().clone();
    assert!(
        urls.len() == 1 && urls[0].starts_with("https://zap.stream/chat/naddr1"),
        "pop out opens the chat page: {urls:?}"
    );
    click(&mut app, end_stream());
    assert!(
        matches!(app.live.intents.last(), Some(LiveIntent::End(_))),
        "{:?}",
        app.live.intents
    );
}

#[test]
fn a_raid_needs_a_stream_address_and_its_dialog_fits_every_size() {
    for (w, h) in SIZES {
        let mut app = streaming(w, h, false);
        click(&mut app, open_raid());
        for id in [raid_target(), raid_go()] {
            let r = rect(&app, id).expect("raid control shown");
            assert!(r.x >= 0.0 && r.right() <= w + 0.5, "{w}: {r:?}");
            assert!(r.y >= 0.0 && r.bottom() <= h + 0.5, "{w}: {r:?}");
        }
    }
    let mut app = streaming(1280.0, 800.0, false);
    click(&mut app, open_raid());
    assert_eq!(app.live.modal, Some(Modal::Raid));
    app.ui.field_mut(raid_target()).set_text("nonsense");
    click(&mut app, raid_go());
    assert_eq!(app.live.modal, Some(Modal::Raid));
    assert!(app.live.intents.is_empty());
}
