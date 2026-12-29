mod support;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glasswork::core::input::{Button, Event, Point};
use glasswork::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::app::App;
use zap_glass::auth::{Auth, parse_secret_key};
use zap_glass::browse::Social;
use zap_glass::download_page::{STORES, store_badge, store_plate};
use zap_glass::model::RawEvent;
use zap_glass::providers_page::{Info, NO_SIGNER, load_button};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

fn step(app: &mut App, events: &[Event]) {
    app.frame(events, 1.0 / 60.0, &mut FixedMeasure::default());
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    step(app, &[Event::PointerMoved(Point { x, y })]);
    step(app, &[button(true)]);
    step(app, &[button(false)]);
    for _ in 0..3 {
        step(app, &[]);
    }
}

fn provider_app(website: &str) -> App {
    let event = serde_json::json!({
        "id": "1".repeat(64),
        "pubkey": "2".repeat(64),
        "kind": 31990,
        "created_at": 10,
        "tags": [["d", "p"], ["k", "30311"], ["i", "api:zap-stream"]],
        "content": serde_json::json!({"name": "Made up", "website": website}).to_string(),
    });
    let events: Vec<RawEvent> = serde_json::from_value(serde_json::json!([event])).unwrap();
    let mut app = support::app_with("providers", 1280.0, 800.0, None);
    app.set_social(Social::from_events(&events, 20, None));
    step(&mut app, &[]);
    step(&mut app, &[]);
    app
}

fn serve_once(body: &'static str) -> (String, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(String::new()));
    let requests = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            requests.lock().unwrap().push_str(&head);
            write!(
                stream,
                "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (url, seen)
}

#[test]
fn loading_a_provider_without_a_signer_shows_the_error_on_its_card() {
    let mut app = provider_app("https://provider.example/api/v1");
    tap(&mut app, load_button(0));
    assert_eq!(
        app.providers.info.values().next(),
        Some(&Info::Failed(NO_SIGNER.to_string()))
    );
    assert!(app.ui.tree.find(load_button(0)).is_none());
}

#[test]
fn loading_a_provider_signed_in_asks_its_account_and_shows_what_it_answered() {
    let (url, seen) = serve_once("made up failure");
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let nsec = Keys::generate().secret_key().to_bech32().unwrap();
    auth.login_local(&parse_secret_key(&nsec).unwrap()).unwrap();
    let wait = Duration::from_secs(5);
    let controller = Controller::new(auth, wait, wait, Vec::new()).unwrap();
    controller.configure_live("http://127.0.0.1:1", wait);
    let mut app = provider_app("https://provider.example/api/v1");
    app.view.social.providers[0].url = format!("{url}/api/v1");
    app.controller = Some(controller);
    let social = app.view.social.clone();
    tap(&mut app, load_button(0));
    let started = Instant::now();
    loop {
        app.view.social = social.clone();
        step(&mut app, &[]);
        match app.providers.info.values().next() {
            Some(Info::Failed(cause)) => {
                assert!(cause.contains("made up failure"), "{cause}");
                break;
            }
            _ => assert!(started.elapsed() < wait, "{:?}", app.providers.info),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let head = seen.lock().unwrap().clone();
    assert!(head.starts_with("GET /api/v1/account"), "{head}");
    assert!(head.contains("Nostr "), "{head}");
}

#[test]
fn a_store_code_and_a_store_badge_open_the_store_link() {
    let mut app = support::app_with("app", 1280.0, 800.0, None);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let sink = opened.clone();
    app.open_url = Box::new(move |url| {
        sink.lock().unwrap().push(url.to_string());
        Ok(())
    });
    step(&mut app, &[]);
    for (i, store) in STORES.iter().enumerate() {
        for id in [store_plate(i), store_badge(i)] {
            tap(&mut app, id);
            assert_eq!(opened.lock().unwrap().pop().as_deref(), Some(store.link));
            assert!(opened.lock().unwrap().is_empty());
        }
    }
}
