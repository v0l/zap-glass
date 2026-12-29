mod support;

use glasswork::Rect;
use glasswork::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glasswork::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::browse::Social;
use zap_glass::model::RawEvent;
use zap_glass::player_state::Phase;
use zap_glass::screen::{Page, list, route, video_card};
use zap_glass::shorts_page::{self, reel};
use zap_glass::{comments, stream_page};

const NOW: u64 = 1_800_000_000;
const PHONE: (f32, f32) = (390.0, 844.0);
const DESK: (f32, f32) = (1280.0, 800.0);

fn hex(n: usize) -> String {
    format!("{n:064x}")
}

fn event(n: usize, kind: u16, content: &str, tags: &[&[&str]]) -> RawEvent {
    RawEvent {
        id: hex(n),
        pubkey: "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798".into(),
        created_at: NOW - n as u64,
        kind,
        tags: tags
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect(),
        content: content.into(),
        sig: String::new(),
    }
}

fn clips(kind: u16, count: usize) -> Vec<RawEvent> {
    let mut all: Vec<RawEvent> = (1..=count)
        .map(|n| {
            let media = format!("url https://clips.invalid/{n}.mp4");
            let long = "A caption long enough to need a second line and then some more words";
            event(
                n,
                kind,
                "The whole story behind this clip",
                &[
                    &["title", &format!("Clip {n}. {long}")],
                    &["imeta", &media, "m video/mp4", "dim 1080x1920"],
                ],
            )
        })
        .collect();
    let first = hex(1);
    all.push(event(900, 1, "Nice one", &[&["e", &first, "", "root"]]));
    all.push(event(901, 7, "+", &[&["e", &first]]));
    all.push(event(
        902,
        0,
        r#"{"name":"maker","lud16":"maker@example.com"}"#,
        &[],
    ));
    all
}

fn step(app: &mut App, events: &[Event]) {
    app.frame(events, 1.0 / 60.0, &mut FixedMeasure::default());
}

fn settle(app: &mut App) {
    for _ in 0..90 {
        step(app, &[]);
    }
}

fn app(page: Page, kind: u16, (w, h): (f32, f32)) -> App {
    let look = zap_glass::theme::app_look();
    let mut app = App::with_view(look, scale_for(w, h, 1.0), page.clone(), Vec::new(), NOW);
    app.set_social(Social::from_events(&clips(kind, 40), NOW, None));
    app.shell.all_videos = Some(if kind == 22 {
        Page::Shorts
    } else {
        Page::Videos
    });
    for _ in 0..4 {
        step(&mut app, &[]);
    }
    app
}

fn rect(app: &App, id: Id) -> Rect {
    let i = app.ui.tree.find(id).unwrap_or_else(|| panic!("no {id:?}"));
    app.ui.tree.nodes[i as usize].rect
}

fn touch(app: &mut App, phase: TouchPhase, x: f32, y: f32) {
    let at = Point { x, y };
    step(app, &[Event::Touch { id: 1, phase, at }]);
}

fn tap(app: &mut App, id: Id) {
    let (x, y) = rect(app, id).center();
    touch(app, TouchPhase::Started, x, y);
    touch(app, TouchPhase::Ended, x, y);
}

fn key(app: &mut App, key: KeyName) {
    for down in [true, false] {
        let mods = Mods::default();
        step(
            app,
            &[Event::Key {
                key,
                down,
                mods,
                repeat: false,
            }],
        );
    }
}

fn urls(app: &App) -> &[String] {
    &app.watch.as_ref().expect("a player").urls
}

#[test]
fn a_video_card_and_a_short_open_the_player_with_their_file() {
    for size in [PHONE, DESK] {
        let cases = [
            (Page::Videos, 21, Page::Video(hex(2))),
            (Page::Shorts, 22, Page::Short(hex(2))),
        ];
        for (from, kind, to) in cases {
            let mut app = app(from, kind, size);
            tap(&mut app, video_card(1));
            step(&mut app, &[]);
            assert_eq!(app.shell.page, to, "{size:?}");
            assert_eq!(urls(&app), ["https://clips.invalid/2.mp4"]);
        }
    }
}

#[test]
fn back_returns_to_the_list_at_the_same_place() {
    for (from, kind) in [(Page::Videos, 21), (Page::Shorts, 22)] {
        let mut app = app(from.clone(), kind, PHONE);
        app.ui.start_scroll(list(), 900.0);
        settle(&mut app);
        let left = app.ui.offset(list());
        assert_eq!(left, 900.0);
        let card = (0..40)
            .map(video_card)
            .find(|id| {
                let shown = app.ui.tree.find(*id).is_some();
                shown && rect(&app, *id).y > 100.0
            })
            .unwrap();
        tap(&mut app, card);
        settle(&mut app);
        assert!(app.shell.page.clip().is_some());
        key(&mut app, KeyName::Escape);
        step(&mut app, &[]);
        assert_eq!(app.shell.page, from);
        assert_eq!(app.ui.offset(list()), left);
    }
}

fn window_filled(app: &App, id: Id, (w, h): (f32, f32)) -> bool {
    let r = rect(app, id);
    r.x < 0.5 && r.y < 0.5 && (r.w - w).abs() < 0.5 && (r.h - h).abs() < 0.5
}

#[test]
fn a_video_has_one_full_screen_button_that_fills_the_window() {
    for size in [PHONE, DESK] {
        let mut app = app(Page::Video(hex(1)), 21, size);
        settle(&mut app);
        assert!(app.ui.tree.find(Id::new("stream-wide")).is_none());
        tap(&mut app, stream_page::fullscreen());
        settle(&mut app);
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?}");
        assert!(window_filled(&app, stream_page::video_area(), size));
        key(&mut app, KeyName::Escape);
        step(&mut app, &[]);
        assert_eq!(app.take_fullscreen(), Some(false), "{size:?}");
        assert_eq!(app.shell.page, Page::Video(hex(1)));
        settle(&mut app);
        tap_picture_twice(&mut app, stream_page::surface());
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?} double");
    }
}

#[test]
fn a_short_goes_to_full_screen_by_its_button_and_f_and_back() {
    for size in [PHONE, DESK] {
        let mut app = app(Page::Short(hex(3)), 22, size);
        settle(&mut app);
        tap(&mut app, stream_page::fullscreen());
        settle(&mut app);
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?}");
        assert!(window_filled(&app, shorts_page::video(2), size), "{size:?}");
        key(&mut app, KeyName::Down);
        settle(&mut app);
        assert_eq!(app.take_fullscreen(), None, "{size:?}");
        assert!(window_filled(&app, shorts_page::video(3), size), "{size:?}");
        key(&mut app, KeyName::Escape);
        settle(&mut app);
        assert_eq!(app.take_fullscreen(), Some(false), "{size:?}");
        assert_eq!(app.shell.page, Page::Short(hex(4)));
        key(&mut app, KeyName::Char('f'));
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?}");
        key(&mut app, KeyName::Char('f'));
        assert_eq!(app.take_fullscreen(), Some(false), "{size:?}");
        settle(&mut app);
        tap_picture_twice(&mut app, shorts_page::surface(0));
        assert_eq!(app.take_fullscreen(), Some(true), "{size:?} double");
    }
}

fn tap_picture_twice(app: &mut App, id: Id) {
    let (x, y) = rect(app, id).center();
    let at = Point { x, y };
    step(app, &[Event::PointerMoved(at)]);
    for down in [true, false, true, false] {
        let button = Button::Left;
        step(app, &[Event::PointerButton { button, down }]);
    }
    step(app, &[]);
}

#[test]
fn a_video_with_no_address_says_so() {
    for kind in [21, 22] {
        let bare = event(5, kind, "", &[&["title", "No file"]]);
        let page = if kind == 21 {
            Page::Video(hex(5))
        } else {
            Page::Short(hex(5))
        };
        let mut app = app(page, kind, PHONE);
        app.set_social(Social::from_events(&[bare], NOW, None));
        app.watch = None;
        settle(&mut app);
        let state = &app.watch.as_ref().unwrap().state;
        assert!(matches!(state.phase, Phase::Failed { .. }), "{kind}");
        assert!(rect(&app, stream_page::retry()).w > 0.0, "{kind}");
    }
}

fn named(app: &App, name: &str) -> Rect {
    app.ui
        .named_parts()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .node
        .rect
}

fn player(size: (f32, f32), view: StillView) -> App {
    let mut app = app(Page::Short(hex(1)), 22, size);
    app.ui.inspect = true;
    app.show(view);
    settle(&mut app);
    app
}

fn apart(a: Rect, b: Rect) -> bool {
    a.intersect(&b).is_none_or(|r| r.w < 0.5 || r.h < 0.5)
}

#[test]
fn the_shorts_player_is_laid_out_like_the_reference() {
    for size in [PHONE, DESK] {
        let app = player(size, StillView::Watch);
        let video = named(&app, "reel.video");
        let actions: Vec<Rect> = (0..4)
            .map(|i| named(&app, &format!("reel.action.{i}")))
            .collect();
        let author = named(&app, "reel.author");
        let caption = named(&app, "reel.caption");
        if size == PHONE {
            assert_eq!(
                (video.x, video.y, video.w, video.h),
                (0.0, 0.0, 390.0, 844.0)
            );
            assert!(actions.iter().all(|a| a.right() <= video.right()));
        } else {
            assert!((video.w / video.h - 9.0 / 16.0).abs() < 0.002, "{video:?}");
            let main = 208.0..=1280.0;
            assert!(main.contains(&video.x) && main.contains(&video.right()));
            assert_eq!(video.y, 64.0);
            assert!(actions.iter().all(|a| a.x >= video.right()));
        }
        for pair in actions.windows(2) {
            assert!(pair[0].bottom() <= pair[1].y, "{pair:?}");
        }
        assert!(author.bottom() <= caption.y && caption.bottom() < video.bottom());
        for a in &actions {
            assert!(apart(*a, author) && apart(*a, caption), "{size:?} {a:?}");
            assert!(a.y > 0.0 && a.bottom() <= size.1);
        }
        let line = named(&app, "reel.progress");
        assert!((line.bottom() - video.bottom()).abs() < 0.5);
        assert!(line.w >= video.w - 16.0);
    }
}

#[test]
fn comments_open_beside_the_video_or_as_a_sheet_over_it() {
    let app = player(DESK, StillView::Comments);
    let video = named(&app, "reel.video");
    let panel = named(&app, "reel.comments");
    assert!(panel.x >= named(&app, "reel.action.0").right(), "{panel:?}");
    assert!(panel.right() <= DESK.0 && panel.w >= 300.0);
    assert_eq!((panel.y, panel.h), (video.y, video.h));
    let mut app = player(PHONE, StillView::Comments);
    let sheet = named(&app, "reel.comments");
    assert_eq!((sheet.x, sheet.w, sheet.bottom()), (0.0, 390.0, 844.0));
    assert!(sheet.y > 200.0);
    assert!(
        app.ui
            .tree
            .find(comments::act(0, comments::Act::Like))
            .is_some()
    );
    key(&mut app, KeyName::Escape);
    settle(&mut app);
    assert!(app.ui.tree.find(shorts_page::sheet()).is_none());
    assert!(matches!(app.shell.page, Page::Short(_)));
}

#[test]
fn a_swipe_a_key_and_the_side_buttons_each_turn_one_short() {
    let at = |app: &App| match &app.shell.page {
        Page::Short(key) => usize::from_str_radix(key, 16).unwrap(),
        other => panic!("{other:?}"),
    };
    let mut phone = app(Page::Short(hex(1)), 22, PHONE);
    touch(&mut phone, TouchPhase::Started, 150.0, 500.0);
    for y in [440.0, 380.0, 320.0] {
        touch(&mut phone, TouchPhase::Moved, 150.0, y);
    }
    touch(&mut phone, TouchPhase::Ended, 150.0, 320.0);
    settle(&mut phone);
    assert_eq!(at(&phone), 2);
    assert_eq!(urls(&phone), ["https://clips.invalid/2.mp4"]);
    assert_eq!(phone.ui.offset(reel()), 844.0);

    let mut desk = app(Page::Short(hex(1)), 22, DESK);
    key(&mut desk, KeyName::Down);
    settle(&mut desk);
    assert_eq!(at(&desk), 2);
    tap(&mut desk, shorts_page::turn(true));
    settle(&mut desk);
    assert_eq!(at(&desk), 3);
    let depth = desk.nav.depth();
    key(&mut desk, KeyName::Up);
    settle(&mut desk);
    assert_eq!((at(&desk), desk.nav.depth()), (2, depth));
}

#[test]
fn a_tap_pauses_and_a_signed_out_like_asks_to_sign_in() {
    let mut app = player(PHONE, StillView::Watch);
    tap(&mut app, shorts_page::surface(0));
    step(&mut app, &[]);
    assert_eq!(app.watch.as_ref().unwrap().state.phase, Phase::Paused);
    assert!(app.reel.as_ref().unwrap().flash.is_some());
    tap(&mut app, shorts_page::surface(0));
    step(&mut app, &[]);
    assert_eq!(app.watch.as_ref().unwrap().state.phase, Phase::Playing);
    tap(&mut app, shorts_page::like());
    step(&mut app, &[]);
    assert!(app.account.login.open);
}

#[test]
fn links_to_videos_and_shorts_open_their_pages() {
    use nostr::nips::nip19::{Nip19Coordinate, Nip19Event, ToBech32};
    let id = nostr::event::EventId::parse(&hex(7)).unwrap();
    let link = |kind: u16| {
        let e = Nip19Event::new(id).kind(nostr::event::Kind::from(kind));
        format!("/{}", e.to_bech32().unwrap())
    };
    assert_eq!(route(&link(21)), Some(Page::Video(hex(7))));
    assert_eq!(route(&link(22)), Some(Page::Short(hex(7))));
    assert_eq!(route(&link(1)), Some(Page::NotFound));
    let author = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let key = format!("34236:{author}:a:b");
    let at = nostr::nips::nip01::Coordinate::parse(&key).unwrap();
    let naddr = Nip19Coordinate::new(at, []).to_bech32().unwrap();
    assert_eq!(route(&format!("/{naddr}")), Some(Page::Short(key)));
}
