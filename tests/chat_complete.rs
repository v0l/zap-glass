use glass_bench::Rect;
use glass_bench::core::input::{Button, Event, KeyName, Mods, Point, TouchPhase};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::event::{Event as Signed, FinalizeEvent};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::chat::{ChatLog, Seg, message_builder, sample_scope, segments};
use zap_glass::chat_screen::{ChatIntent, composer, send, suggestion};
use zap_glass::complete::{WEB_APP_SUGGESTION_ROWS, complete};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::stream_page::chat;

mod common;

#[test]
fn the_chat_command_prints_what_a_typed_prefix_would_offer() {
    if !common::have("nak") {
        return;
    }
    let relay = common::LocalRelay::start_with(83, None);
    common::loopback_only(std::slice::from_ref(&relay.url));
    let host = Keys::generate();
    let coordinate = format!("30311:{}:x", host.public_key().to_hex());
    let scope = zap_glass::chat::Scope::parse(&coordinate, None).unwrap();
    let events = [
        nostr::event::EventBuilder::new(nostr::event::Kind::Metadata, r#"{"name":"Ada"}"#),
        nostr::event::EventBuilder::new(nostr::event::Kind::Custom(30030), "").tags(
            [
                ["d", "p"].as_slice(),
                &["emoji", "soon", "https://e.example/soon.png"],
            ]
            .map(|t| nostr::event::Tag::parse(t.iter().copied()).unwrap()),
        ),
        message_builder(&scope, "hello", &[]).unwrap(),
    ];
    let rt = tokio::runtime::Runtime::new().unwrap();
    for b in events {
        let e = b.finalize(&host).unwrap();
        let sent = rt
            .block_on(zap_glass::chat_net::publish(
                std::slice::from_ref(&relay.url),
                &e,
                std::time::Duration::from_secs(5),
            ))
            .unwrap();
        assert!(sent[0].ok, "{}", sent[0].detail);
    }
    let home = tempfile::tempdir().unwrap();
    let npub = host.public_key().to_bech32().unwrap();
    for (typed, line) in [
        ("hi @ad", format!("suggest: Ada -> @{npub}")),
        (":so", "suggest: :soon: -> :soon:".to_string()),
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_zap-glass"))
            .arg("--home")
            .arg(home.path())
            .args(["chat", "--stream", &coordinate, "--seconds", "2"])
            .args(["--relay", &relay.url, "--suggest", typed])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{text}");
        assert!(text.contains("suggestions: 1"), "{text}");
        assert!(text.contains(&line), "{text}");
    }
}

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
    frames(&mut app, &[]);
    app
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..24 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn key(app: &mut App, key: KeyName) {
    let press = |down| Event::Key {
        key,
        down,
        mods: Mods::default(),
        repeat: false,
    };
    frames(app, &[press(true), press(false)]);
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.responses.get(id).rect;
    assert!(r.w > 0.0, "{id:?} is not on screen");
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(at)]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn rect(app: &App, id: Id) -> Rect {
    app.ui.responses.get(id).rect
}

fn typed(app: &App) -> String {
    app.ui.field_text(composer()).to_string()
}

#[test]
fn the_list_stays_on_screen_above_the_composer() {
    for (w, h) in [(390.0, 844.0), (412.0, 900.0), (1280.0, 800.0)] {
        for view in [StillView::Mention, StillView::Emoji] {
            let app = app_at(w, h, view);
            let panel = rect(&app, chat());
            let field = rect(&app, composer());
            let n = app.chat.suggest.items.len();
            assert!(n > 1, "{w}: {n}");
            let mut above = 0.0;
            for i in 0..n {
                let r = rect(&app, suggestion(i));
                assert!(r.w > 0.0 && r.h >= 40.0, "{w} row {i}: {r:?}");
                assert!(r.x >= 0.0 && r.right() <= w + 0.5, "{w}: {r:?}");
                assert!(r.y >= panel.y && r.y >= above, "{w}: {r:?} {panel:?}");
                assert!(r.bottom() <= field.y + 0.5, "{w}: {r:?} {field:?}");
                above = r.bottom() - 0.5;
            }
            assert!(field.bottom() <= h + 0.5, "{w}: {field:?}");
            assert!(rect(&app, send()).bottom() <= h + 0.5, "{w}");
        }
    }
}

#[test]
fn down_up_and_enter_pick_a_row_without_sending() {
    let mut app = app_at(1280.0, 800.0, StillView::Chat);
    tap(&mut app, composer());
    frames(&mut app, &[Event::Text("nice :so".to_string())]);
    assert_eq!(app.chat.suggest.items.len(), 2);
    key(&mut app, KeyName::Down);
    assert_eq!(app.chat.highlighted, 1);
    key(&mut app, KeyName::Down);
    key(&mut app, KeyName::Up);
    assert_eq!(app.chat.highlighted, 1);
    key(&mut app, KeyName::Enter);
    assert_eq!(typed(&app), "nice :sob: ");
    assert!(app.chat.suggest.items.is_empty());
    assert!(app.chat.intents.is_empty());
    frames(&mut app, &[Event::Text("x".to_string())]);
    assert_eq!(typed(&app), "nice :sob: x");
}

#[test]
fn escape_closes_the_list_until_the_text_changes() {
    let mut app = app_at(1280.0, 800.0, StillView::Chat);
    tap(&mut app, composer());
    frames(&mut app, &[Event::Text(":so".to_string())]);
    assert!(!app.chat.suggest.items.is_empty());
    key(&mut app, KeyName::Escape);
    assert!(app.chat.suggest.items.is_empty());
    assert_eq!(typed(&app), ":so");
    assert_eq!(app.ui.focus(), Some(composer()));
    frames(&mut app, &[Event::Text("o".to_string())]);
    assert!(!app.chat.suggest.items.is_empty());
}

#[test]
fn a_tap_picks_the_row_and_keeps_typing_in_the_composer() {
    let mut app = app_at(390.0, 844.0, StillView::Mention);
    let insert = app.chat.suggest.items[0].insert.clone();
    tap(&mut app, suggestion(0));
    assert_eq!(typed(&app), format!("hi {insert} "));
    assert_eq!(app.ui.focus(), Some(composer()));
    assert!(
        !app.chat
            .intents
            .iter()
            .any(|i| matches!(i, ChatIntent::Send(_)))
    );
}

fn touch(app: &mut App, id: Id) {
    let r = rect(app, id);
    assert!(r.w > 0.0, "{id:?} is not on screen");
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        frames(app, &[Event::Touch { id: 1, phase, at }]);
    }
}

#[test]
fn a_touch_picks_the_row() {
    let mut app = app_at(390.0, 844.0, StillView::Emoji);
    touch(&mut app, suggestion(1));
    assert_eq!(typed(&app), "nice :sob: ");
    assert_eq!(app.ui.focus(), Some(composer()));
}

fn publish(content: &str, emoji: &[(String, String)]) -> Signed {
    message_builder(&sample_scope(), content, emoji)
        .unwrap()
        .finalize(&Keys::generate())
        .unwrap()
}

fn tags(e: &Signed) -> Vec<Vec<String>> {
    e.tags.iter().map(|t| t.as_slice().to_vec()).collect()
}

fn raw(b: nostr::event::EventBuilder, k: &Keys) -> RawEvent {
    zap_glass::fetch::raw(&b.finalize(k).unwrap())
}

fn profile(log: &mut ChatLog, json: &str) -> String {
    let k = Keys::generate();
    let b = nostr::event::EventBuilder::new(nostr::event::Kind::Metadata, json);
    assert!(log.ingest(&raw(b, &k)));
    k.public_key().to_bech32().unwrap()
}

fn labels(log: &ChatLog, text: &str) -> Vec<String> {
    complete(log, text, text.len())
        .items
        .into_iter()
        .map(|s| s.label)
        .collect()
}

fn sample_log() -> ChatLog {
    let mut log = ChatLog::new(sample_scope());
    log.ingest_all(zap_glass::chat::sample_events(&sample_scope()).iter());
    log
}

#[test]
fn at_matches_name_display_name_and_nip05_after_whitespace_only() {
    let mut log = ChatLog::new(sample_scope());
    let ada = profile(&mut log, r#"{"display_name":"Ada","name":"lovelace"}"#);
    profile(&mut log, r#"{"name":"bo","nip05":"bo@analytical.example"}"#);
    assert_eq!(labels(&log, "@ad"), ["Ada"]);
    assert_eq!(labels(&log, "hi @LOVE"), ["Ada"]);
    assert_eq!(labels(&log, "@analytical"), ["bo"]);
    assert_eq!(labels(&log, "@a"), ["Ada", "bo"]);
    for none in ["", "@", "ada", "mail@ad", "@ad ", "@zzz"] {
        assert!(labels(&log, none).is_empty(), "{none:?}");
    }
    let text = "hé @ad then";
    let caret = text.find(" then").unwrap();
    let c = complete(&log, text, caret);
    let (out, at) = c.apply(text, 0).unwrap();
    assert_eq!(out, format!("hé @{ada} then"));
    assert_eq!(&out[at..], "then");
}

#[test]
fn colon_matches_custom_emoji_and_offers_at_most_the_web_rows() {
    let log = sample_log();
    assert_eq!(labels(&log, "yes:so"), [":soon:", ":sob:"]);
    assert_eq!(labels(&log, ":OON"), [":soon:"]);
    assert!(labels(&log, ":soon:").is_empty());
    let c = complete(&log, ":soo", 4);
    assert_eq!(c.apply(":soo", 0).unwrap(), (":soon: ".to_string(), 7));

    let mut many = ChatLog::new(sample_scope());
    for i in 0..WEB_APP_SUGGESTION_ROWS + 3 {
        profile(&mut many, &format!(r#"{{"name":"user{i}"}}"#));
    }
    assert_eq!(labels(&many, "@user").len(), WEB_APP_SUGGESTION_ROWS);
}

#[test]
fn a_hashtag_is_published_as_a_lowercase_t_tag_once_and_a_link_fragment_is_not() {
    let e = publish("#Rust and #nostr and #rust", &[]);
    let t: Vec<Vec<String>> = tags(&e).into_iter().filter(|t| t[0] == "t").collect();
    assert_eq!(
        t,
        [
            vec!["t".to_string(), "rust".to_string()],
            vec!["t".to_string(), "nostr".to_string()],
        ]
    );
    let link = publish("see https://example.com/#Rust", &[]);
    assert!(tags(&link).iter().all(|t| t[0] != "t"));
}

#[test]
fn a_mention_and_a_custom_emoji_are_published_as_the_web_app_publishes_them() {
    let who = Keys::generate().public_key();
    let npub = who.to_bech32().unwrap();
    let emoji = vec![
        ("soon".to_string(), "https://e.example/soon.png".to_string()),
        (
            "unused".to_string(),
            "https://e.example/unused.png".to_string(),
        ),
    ];
    let e = publish(&format!("hi @{npub} :soon: @{npub} @nobody"), &emoji);
    assert_eq!(
        e.content,
        format!("hi nostr:{npub} :soon: nostr:{npub} @nobody")
    );
    assert_eq!(
        tags(&e)[1..],
        [
            vec!["p".to_string(), who.to_hex()],
            vec![
                "emoji".to_string(),
                "soon".to_string(),
                "https://e.example/soon.png".to_string()
            ],
        ]
    );
    assert!(segments(&e.content, &emoji).contains(&Seg::Mention(who.to_hex())));
}
