mod common;

use std::io::Write;
use std::net::TcpListener;
use std::time::{Duration, Instant};

use common::LocalRelay;
use nostr::prelude::*;
use zap_glass::auth::Auth;
use zap_glass::chat::{ChatLog, Delivery, Scope};
use zap_glass::chat_net::{ChatFeed, publish_each};
use zap_glass::chat_screen::{ChatIntent, ChatScreen};
use zap_glass::event_cache::EventCache;
use zap_glass::session::{ChatContext, Controller};
use zap_glass::vault::MemoryStore;

const PROMPT: Duration = Duration::from_secs(3);

fn silent_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    format!("ws://127.0.0.1:{port}")
}

#[test]
fn chat_shows_the_first_relays_messages_while_another_relay_hangs() {
    common::need("nak");
    zap_glass::tls::init_crypto();
    let host = Keys::generate();
    let coordinate = format!("30311:{}:live", host.public_key().to_hex());
    let message = EventBuilder::new(Kind::from(1311), "hello")
        .tag(Tag::parse(["a", coordinate.as_str()]).unwrap())
        .finalize(&host)
        .unwrap();
    let mut seed = tempfile::NamedTempFile::new().unwrap();
    writeln!(seed, "{}", message.as_json()).unwrap();
    let relay = LocalRelay::start(Some(seed.path()));
    let scope = Scope::parse(&coordinate, None).unwrap();

    let started = Instant::now();
    let relays = vec![silent_relay(), relay.url.clone()];
    let wait = Duration::from_secs(10);
    let feed = ChatFeed::start(relays, scope, None, wait, EventCache::none()).unwrap();
    while !feed.drain().iter().any(|e| e.kind == 1311) {
        assert!(
            started.elapsed() < PROMPT,
            "no message {:?} after opening the chat",
            started.elapsed()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_sent_message_shows_at_once_and_turns_sent_or_failed() {
    common::need("nak");
    zap_glass::tls::init_crypto();
    let relay = LocalRelay::start(None);
    let me = Keys::generate();
    let coordinate = format!("30311:{}:live", me.public_key().to_hex());
    let scope = Scope::parse(&coordinate, None).unwrap();
    for (relays, end) in [
        (vec![silent_relay(), relay.url.clone()], Delivery::Sent),
        (vec![silent_relay()], Delivery::Failed),
    ] {
        let auth = Auth::new(Box::new(MemoryStore::default()));
        auth.login_local(&me).unwrap();
        let wait = Duration::from_secs(5);
        let controller = Controller::new(auth, wait, wait, relays.clone()).unwrap();
        let mut screen = ChatScreen {
            log: ChatLog::new(scope.clone()),
            ..ChatScreen::default()
        };
        controller.chat_action(
            ChatIntent::Send("hello".to_string()),
            ChatContext {
                scope: scope.clone(),
                relays,
                lud16: None,
                emoji: Vec::new(),
                about: None,
            },
        );
        controller.pump_chat(&mut screen);
        let id = screen.log.visible()[0].id().to_string();
        assert_eq!(screen.log.delivery(&id), Some(Delivery::Sending));
        let started = Instant::now();
        while screen.log.delivery(&id) != Some(end) {
            assert!(
                started.elapsed() < Duration::from_secs(12),
                "still {:?}, wanted {end:?}",
                screen.log.delivery(&id)
            );
            std::thread::sleep(Duration::from_millis(10));
            controller.pump_chat(&mut screen);
        }
        if end == Delivery::Sent {
            assert!(started.elapsed() < PROMPT, "{:?}", started.elapsed());
        }
        assert_eq!(screen.log.visible().len(), 1);
    }
}

#[test]
fn a_sent_message_is_accepted_while_another_relay_hangs() {
    common::need("nak");
    zap_glass::tls::init_crypto();
    let relay = LocalRelay::start(None);
    let event = EventBuilder::new(Kind::from(1311), "hello")
        .finalize(&Keys::generate())
        .unwrap();
    let relays = vec![silent_relay(), relay.url.clone()];
    let rt = tokio::runtime::Runtime::new().unwrap();

    let started = Instant::now();
    let mut accepted = None;
    let all = rt
        .block_on(publish_each(&relays, &event, Duration::from_secs(5), |p| {
            if p.ok {
                accepted.get_or_insert(started.elapsed());
            }
        }))
        .unwrap();
    let accepted = accepted.expect("no relay accepted");
    assert!(accepted < PROMPT, "accepted after {accepted:?}");
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all.iter().any(|p| !p.ok));
}
