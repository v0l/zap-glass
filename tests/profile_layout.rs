mod support;

use glasswork::check::tap_target_ok;
use glasswork::core::input::{Button, Event, Point};
use glasswork::core::scale::MIN_TOUCH_DP;
use glasswork::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::chat_screen::zap_dialog;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::profile_page;
use zap_glass::relations;
use zap_glass::screen::{
    Page, card_host, list, popular_avatar, route, video_avatar, video_filter, video_host,
};
use zap_glass::stream_page::owner_links;

const PUBKEY: &str = "df42e03e89c3b2a05a895b7c0ce46e0c1ce10518926dcd9dca8e203e494d249c";
const SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];
const NOW: u64 = 1_798_386_622;

fn events() -> Vec<RawEvent> {
    serde_json::from_str(include_str!("fixtures/site/profile.events.json")).unwrap()
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn open(page: Page, w: f32, h: f32) -> App {
    let events = events();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        NOW,
    );
    app.set_social(Social::from_events(&events, NOW, None));
    app.seed_chat(&events, false);
    frames(&mut app, &[]);
    app
}

fn profile(w: f32, h: f32) -> App {
    open(Page::Profile(PUBKEY.to_string()), w, h)
}

fn rect(app: &App, id: Id) -> glasswork::Rect {
    app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect
}

fn tap(app: &mut App, id: Id) {
    let (x, y) = rect(app, id).center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn clip_event(n: usize) -> RawEvent {
    serde_json::from_value(serde_json::json!({
        "id": format!("{n:064x}"),
        "pubkey": PUBKEY,
        "kind": 1313,
        "created_at": NOW - n as u64,
        "content": "",
        "sig": "",
        "tags": [["p", PUBKEY], ["r", format!("https://clips.invalid/{n}.mp4")], ["title", "A clip"]],
    }))
    .unwrap()
}

#[test]
fn the_clips_tab_lists_twelve_clips_and_a_click_plays_one_in_place() {
    for (w, h) in SIZES {
        let mut app = profile(w, h);
        let mut all = events();
        all.extend((0..15).map(clip_event));
        app.set_social(Social::from_events(&all, NOW, None));
        assert_eq!(app.view.social.clips_of(PUBKEY).count(), 12);
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = opened.clone();
        app.open_url = Box::new(move |u| {
            seen.borrow_mut().push(u.to_string());
            Ok(())
        });
        app.shell.profile_tab = (PUBKEY.to_string(), 2);
        frames(&mut app, &[]);
        let card = rect(&app, profile_page::clip_card(0));
        assert!(card.x >= 0.0 && card.right() <= w, "{w}: {card:?}");
        assert!((card.w / card.h - 16.0 / 9.0).abs() < 0.05, "{card:?}");
        if card.bottom() > h {
            continue;
        }
        tap(&mut app, profile_page::clip_card(0));
        assert_eq!(app.view.clip_playing, Some(0));
        assert!(!app.clip_paused());
        assert!(opened.borrow().is_empty());
        tap(&mut app, profile_page::clip_card(0));
        assert_eq!(app.view.clip_playing, Some(0));
        assert!(app.clip_paused());
        tap(&mut app, profile_page::clip_card(1));
        assert_eq!(app.view.clip_playing, Some(1));
        assert!(!app.clip_paused());
    }
}

#[test]
fn follow_and_mute_show_only_when_signed_in_and_stay_inside_the_page() {
    for (w, h) in SIZES {
        let mut app = profile(w, h);
        assert!(app.ui.tree.find(relations::follow()).is_none());
        app.set_social(Social::from_events(&events(), NOW, Some(PUBKEY)));
        frames(&mut app, &[]);
        for id in [profile_page::zap(), relations::follow(), relations::mute()] {
            let r = rect(&app, id);
            assert!(r.x >= 0.0 && r.right() <= w, "{w}: {r:?}");
        }
        app.view.lists.problem = Some(relations::Problem::Failed);
        frames(&mut app, &[]);
        let close = rect(&app, relations::list_close());
        assert!(close.right() <= w && close.bottom() <= h, "{w}: {close:?}");
        tap(&mut app, relations::list_close());
        assert!(app.view.lists.problem.is_none());
    }
}

#[test]
fn controls_stay_inside_the_page_and_are_tappable() {
    for (w, h) in SIZES {
        let app = profile(w, h);
        let page = rect(&app, list());
        let mut ids = vec![profile_page::zap(), profile_page::live()];
        ids.extend((0..3).map(profile_page::tab));
        ids.extend((0..10).map(profile_page::supporter));
        for id in ids {
            let r = rect(&app, id);
            assert!(
                r.x >= page.x && r.right() <= page.right() + 0.5,
                "{w}x{h}: {r:?} leaves {page:?}"
            );
            assert!(r.w > 0.0 && r.h > 0.0, "{w}x{h}: {r:?} is empty");
        }
        for i in 0..10 {
            let r = rect(&app, profile_page::supporter(i));
            assert!(
                tap_target_ok(r, 1.0, MIN_TOUCH_DP),
                "{w}x{h}: row {i} {r:?}"
            );
        }
    }
}

#[test]
fn zap_opens_the_dialog_for_the_profile() {
    let mut app = profile(1280.0, 800.0);
    assert!(!app.chat.zap.open);
    tap(&mut app, profile_page::zap());
    assert!(app.chat.zap.open);
    assert!(app.ui.tree.find(zap_dialog()).is_some());
}

#[test]
fn watch_stream_opens_the_live_stream() {
    let mut app = profile(1280.0, 800.0);
    tap(&mut app, profile_page::live());
    assert!(matches!(app.page(), Page::Stream(_)), "{:?}", app.page());
    tap(&mut app, owner_links()[0]);
    assert_eq!(*app.page(), Page::Profile(PUBKEY.to_string()));
}

#[test]
fn a_supporter_opens_their_profile() {
    let mut app = profile(1280.0, 1400.0);
    tap(&mut app, profile_page::supporter(0));
    assert!(
        matches!(app.page(), Page::Profile(k) if k != PUBKEY),
        "{:?}",
        app.page()
    );
}

#[test]
fn tabs_switch_between_past_streams_and_empty_boxes() {
    let mut app = profile(1280.0, 1400.0);
    assert!(app.ui.tree.find(profile_page::past_card(0)).is_some());
    tap(&mut app, profile_page::tab(2));
    assert!(app.ui.tree.find(profile_page::past_card(0)).is_none());
    tap(&mut app, profile_page::tab(0));
    assert!(app.ui.tree.find(profile_page::past_card(0)).is_some());
}

#[test]
fn video_and_most_zapped_pictures_open_profiles() {
    for (page, id) in [
        (Page::Videos, video_avatar(0)),
        (Page::Category("gaming".to_string()), popular_avatar(0)),
    ] {
        let mut app = support::app_with("home", 1280.0, 1400.0, None);
        app.open(page.clone());
        frames(&mut app, &[]);
        if page == Page::Videos {
            tap(&mut app, video_filter(0));
        }
        assert!(app.ui.tree.find(id).is_some(), "{page:?} has no picture");
        tap(&mut app, id);
        assert!(
            matches!(app.page(), Page::Profile(_)),
            "{page:?} opened {:?}",
            app.page()
        );
    }
}

#[test]
fn host_names_on_cards_open_profiles() {
    for (w, h) in SIZES {
        for (page, id) in [
            (Page::Home, card_host(0)),
            (Page::Videos, video_host(0)),
            (Page::Search("a".to_string()), card_host(0)),
            (Page::Search("Scrooge".to_string()), card_host(0)),
        ] {
            let mut app = support::app_with("home", w, 3000.0, None);
            app.open(page.clone());
            frames(&mut app, &[]);
            if page == Page::Videos {
                tap(&mut app, video_filter(0));
            }
            assert!(
                app.ui.tree.find(id).is_some(),
                "{w}x{h} {page:?}: no {id:?}"
            );
            tap(&mut app, id);
            assert!(
                matches!(app.page(), Page::Profile(_)),
                "{w}x{h} {page:?} {id:?} opened {:?}",
                app.page()
            );
        }
    }
}

#[test]
fn the_web_address_of_a_profile_opens_it() {
    let npub = "npub1mapwq05fcwe2qk5ftd7qeerwpswwzpgcjfkum8w23csruj2dyjwq6lu3y5";
    assert_eq!(
        route(&format!("/p/{npub}")),
        Some(Page::Profile(PUBKEY.to_string()))
    );
    assert_eq!(route("/p/nonsense"), Some(Page::NotFound));
}
