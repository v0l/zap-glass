mod support;

use std::sync::{Arc, Mutex};

use glasswork::core::input::{Button, Event, Point};
use glasswork::widgets::FixedMeasure;
use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use zap_glass::app::App;
use zap_glass::browse::Social;
use zap_glass::home::has_side;
use zap_glass::links::Target;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::Page;

const URL: &str = "https://example.com/page";
const PERSON: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const HOST: &str = "63fe6318dc58583cfe16810f86dd09e18bfd76aabc24a0081ce2856f330504ed";
const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

type Opened = Arc<Mutex<Vec<String>>>;

fn npub() -> String {
    nostr::nips::nip19::ToBech32::to_bech32(&nostr::key::PublicKey::from_hex(PERSON).unwrap())
        .unwrap()
}

fn text() -> String {
    format!("see {URL} by nostr:{}", npub())
}

fn event(id: char, kind: u16, tags: &[&[&str]], content: &str) -> RawEvent {
    RawEvent {
        id: id.to_string().repeat(64),
        pubkey: HOST.to_string(),
        kind,
        created_at: support::feed_now(),
        tags: tags
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect(),
        content: content.to_string(),
        sig: String::new(),
    }
}

fn frames(app: &mut App, events: &[Event]) {
    let mut meas = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut meas);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut meas);
    }
}

fn app_on(page: Page, w: f32, h: f32) -> (App, Opened) {
    let mut app = support::app_with("app", w, h, None);
    let opened = Opened::default();
    let sink = opened.clone();
    app.open_url = Box::new(move |url| {
        sink.lock().unwrap().push(url.to_string());
        Ok(())
    });
    app.shell.page = page;
    frames(&mut app, &[]);
    (app, opened)
}

fn press(app: &mut App, target: &Target) {
    let rect = app.ui.responses.get(target.id()).rect;
    assert!(
        rect.w > 0.0 && rect.y < app.view.size_dp.1,
        "no link on screen for {target:?}: {rect:?} {:?}",
        app.view.size_dp
    );
    let at = Point {
        x: rect.x + 2.0,
        y: rect.y + rect.h.min(20.0) / 2.0,
    };
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(at)]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn follows_both(mut make: impl FnMut() -> (App, Opened), place: &str) {
    let (mut app, opened) = make();
    press(&mut app, &Target::Url(URL.to_string()));
    assert_eq!(*opened.lock().unwrap(), [URL], "{place}: link");
    let (mut app, _) = make();
    press(&mut app, &Target::Profile(PERSON.to_string()));
    assert_eq!(app.shell.page, Page::Profile(PERSON.to_string()), "{place}");
}

fn stream() -> zap_glass::model::Stream {
    streams_from(&support::all_events()).remove(0)
}

fn chat_app(e: RawEvent, w: f32, h: f32, signed_in: bool) -> (App, Opened) {
    let s = stream();
    let mut e = e;
    for t in &mut e.tags {
        if t[0] == "a" {
            t[1] = zap_glass::chat::Scope::of(&s).coordinate;
        }
    }
    let (mut app, opened) = app_on(Page::Stream(s.id.clone()), w, h);
    app.seed_chat(&[e], signed_in);
    assert!(!app.chat.rows().is_empty(), "chat event not taken");
    frames(&mut app, &[]);
    (app, opened)
}

fn tap(app: &mut App, id: glasswork::widgets::Id) {
    let rect = app.ui.responses.get(id).rect;
    assert!(rect.w > 0.0, "{id:?} is not on screen");
    let at = Point {
        x: rect.x + rect.w / 2.0,
        y: rect.y + rect.h / 2.0,
    };
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(at)]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

#[test]
fn a_link_and_a_mention_in_a_zap_message_can_be_clicked() {
    let keys = Keys::generate();
    let request = EventBuilder::new(Kind::from_u16(9734), text())
        .tags([
            Tag::parse(["p", HOST]).unwrap(),
            Tag::parse(["amount", "21000"]).unwrap(),
        ])
        .finalize(&keys)
        .unwrap();
    let description = request.as_json();
    let receipt = event(
        'b',
        9735,
        &[&["a", ""], &["p", HOST], &["description", &description]],
        "",
    );
    for (w, h) in SIZES {
        follows_both(|| chat_app(receipt.clone(), w, h, false), "zap");
    }
}

#[test]
fn a_link_and_a_mention_in_a_stream_summary_can_be_clicked() {
    for (w, h) in SIZES.into_iter().filter(|(w, _)| has_side(*w)) {
        for long in [false, true] {
            follows_both(
                || {
                    let summary = if long {
                        format!("{}\n{}", "word ".repeat(30), text())
                    } else {
                        format!("{URL} nostr:{}", npub())
                    };
                    let id = stream().id;
                    let (mut app, opened) = app_on(Page::Stream(id.clone()), w, h);
                    for shown in app.view.streams.iter_mut().filter(|x| x.id == id) {
                        shown.summary = summary.clone();
                    }
                    frames(&mut app, &[]);
                    if long {
                        tap(&mut app, zap_glass::stream_page::about());
                    }
                    (app, opened)
                },
                "stream summary",
            );
        }
    }
}

#[test]
fn a_link_and_a_mention_in_a_video_summary_and_comment_can_be_clicked() {
    for (w, h) in SIZES.map(|(w, h)| (w, h * 2.0)) {
        for (in_comment, long) in [(false, false), (false, true), (true, false)] {
            follows_both(
                || {
                    let mut events = support::all_events();
                    let video = zap_glass::browse::videos_from(&events)
                        .into_iter()
                        .find(|v| !v.short)
                        .unwrap();
                    if in_comment {
                        events.push(event('c', 1, &[&["e", &video.id]], &text()));
                    }
                    let (mut app, opened) = app_on(Page::Video(video.key.clone()), w, h);
                    app.set_social(Social::from_events(&events, support::feed_now(), None));
                    for v in &mut app.view.social.videos {
                        v.summary = match (in_comment, long) {
                            (true, _) => String::new(),
                            (false, true) => format!("a\nb\nc\nd\n{}", text()),
                            (false, false) => format!("{URL} nostr:{}", npub()),
                        };
                    }
                    frames(&mut app, &[]);
                    if long && !in_comment {
                        tap(&mut app, zap_glass::stream_page::about());
                    }
                    (app, opened)
                },
                if in_comment {
                    "comment"
                } else {
                    "video summary"
                },
            );
        }
    }
}

#[test]
fn a_link_and_a_mention_in_a_profile_about_can_be_clicked() {
    for (w, h) in SIZES {
        follows_both(
            || {
                let (mut app, opened) = app_on(Page::Profile(HOST.to_string()), w, h);
                let person = app.view.social.people.entry(HOST.to_string()).or_default();
                person.about = Some(text());
                frames(&mut app, &[]);
                (app, opened)
            },
            "profile about",
        );
    }
}

#[test]
fn only_web_addresses_are_opened() {
    assert_eq!(Target::web("file:///etc/passwd"), None);
    assert_eq!(Target::web("javascript://x"), None);
    assert!(Target::web("HTTPS://zap.stream").is_some());
}

#[test]
fn a_link_and_a_mention_in_chat_can_be_clicked() {
    for (w, h) in SIZES {
        for signed_in in [false, true] {
            follows_both(
                || chat_app(event('a', 1311, &[&["a", ""]], &text()), w, h, signed_in),
                "chat",
            );
        }
    }
}
