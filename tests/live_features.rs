use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nostr::event::FinalizeEvent;
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::account_screen::Intent;
use zap_glass::auth::Auth;
use zap_glass::clipboard::{ClipboardSink, MemorySink, NoClipboard};
use zap_glass::live_screen::{LiveIntent, LiveScreen};
use zap_glass::live_stream::{ZAP_RECEIPT_KIND, stream_state, zap_total_sats};
use zap_glass::model::{RawEvent, Status};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Capture;
    fn make_writer(&'a self) -> Capture {
        self.clone()
    }
}

fn controller(sink: Arc<dyn ClipboardSink>) -> Controller {
    let c = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(1),
        Duration::from_secs(1),
        vec!["ws://127.0.0.1:1".to_string()],
    )
    .unwrap();
    c.configure_live_with("http://127.0.0.1:1", Duration::from_secs(1), sink);
    c
}

#[test]
fn pressing_copy_sets_the_clipboard_sink_with_the_exact_text_and_never_logs_it() {
    let cap = Capture::default();
    let sub = tracing_subscriber::fmt()
        .with_writer(cap.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let sink = Arc::new(MemorySink::default());
    let c = controller(sink.clone());
    let mut screen = LiveScreen::default();
    let key = "CANARY-COPY-KEY-81c2";
    tracing::subscriber::with_default(sub, || {
        screen.intents.push(LiveIntent::Copy(key.to_string()));
        c.pump_live(&mut screen);
    });
    assert_eq!(sink.last.lock().unwrap().as_deref(), Some(key));
    assert_eq!(screen.notice, "Copied");
    let log = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(!log.contains(key), "{log}");
}

fn stub_api() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = vec![0u8; 16384];
            let n = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..n]);
            let line = request.lines().next().unwrap_or_default();
            let body = if line.starts_with("POST /api/v1/keys") {
                "{\"key\":\"made\"}".to_string()
            } else if line.contains("/keys") {
                "[]".to_string()
            } else if line.contains("/forward") {
                "{\"id\":1}".to_string()
            } else {
                serde_json::json!({
                    "endpoints": [],
                    "balance": 5,
                    "tos": {"accepted": true, "link": "l"},
                    "forwards": [],
                    "details": null,
                    "has_nwc": false
                })
                .to_string()
            };
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });
    url
}

fn pump_on_wake(
    c: &Controller,
    screen: &mut LiveScreen,
    woken: &Receiver<()>,
    done: impl Fn(&LiveScreen) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        c.pump_live(screen);
        if done(screen) {
            return true;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if woken.recv_timeout(left).is_err() {
            return false;
        }
    }
}

#[test]
fn the_account_wakes_the_window_while_the_relays_are_still_silent() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = format!("ws://{}", silent.local_addr().unwrap());
    let c = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(1),
        Duration::from_secs(60),
        vec![relay],
    )
    .unwrap();
    c.configure_live_with(&stub_api(), Duration::from_secs(5), Arc::new(NoClipboard));
    let (wake, woken) = channel();
    let wake = Mutex::new(wake);
    c.set_wake(Arc::new(move || {
        let _ = wake.lock().unwrap().send(());
    }));
    let nsec = Keys::generate().secret_key().to_bech32().unwrap();
    c.handle(Intent::Nsec(nsec));
    let mut screen = LiveScreen::default();
    assert!(
        pump_on_wake(&c, &mut screen, &woken, |s| s.account.is_some()),
        "first load"
    );
    let refreshing = [
        LiveIntent::Refresh,
        LiveIntent::Save(screen.form.clone()),
        LiveIntent::AcceptTos,
        LiveIntent::AddForward {
            name: "n".to_string(),
            target: "rtmp://h/live".to_string(),
        },
        LiveIntent::RemoveForward(7),
    ];
    for intent in refreshing {
        let name = format!("{intent:?}");
        let saves = matches!(intent, LiveIntent::Save(_));
        screen.account = None;
        screen.intents.push(intent);
        assert!(
            pump_on_wake(&c, &mut screen, &woken, |s| s.account.is_some()
                && (!saves || s.notice == "Saved")),
            "{name}: {:?}",
            screen.notice
        );
    }
}

#[test]
fn settings_actions_reach_the_api_and_come_back_to_the_dialog() {
    use zap_glass::dashboard_settings::{Secret, SettingsIntent, ShowDraft, Sub};
    let c = controller(Arc::new(NoClipboard));
    c.configure_live_with(&stub_api(), Duration::from_secs(5), Arc::new(NoClipboard));
    let (wake, woken) = channel();
    let wake = Mutex::new(wake);
    c.set_wake(Arc::new(move || {
        let _ = wake.lock().unwrap().send(());
    }));
    c.handle(Intent::Nsec(
        Keys::generate().secret_key().to_bech32().unwrap(),
    ));
    let mut screen = LiveScreen::default();
    let mut run = |intent, done: fn(&LiveScreen) -> bool| {
        let name = format!("{intent:?}");
        screen.intents.push(LiveIntent::Settings(intent));
        assert!(
            pump_on_wake(&c, &mut screen, &woken, done),
            "{name}: {:?}",
            screen.notice
        );
        screen.settings.shows = None;
        screen.settings.sub = None;
        screen.settings.nwc_done = None;
    };
    run(SettingsIntent::LoadKeys, |s| s.settings.shows.is_some());
    let draft = ShowDraft {
        title: "Show".to_string(),
        start: "2099-01-01 10:00".to_string(),
        ..ShowDraft::default()
    };
    run(SettingsIntent::Schedule(draft), |s| {
        matches!(s.settings.sub, Some(Sub::Scheduled { .. })) && s.settings.shows.is_some()
    });
    run(SettingsIntent::Delete("s1".to_string()), |s| {
        s.settings.shows.is_some()
    });
    run(
        SettingsIntent::SetNwc(Some(Secret("nostr+walletconnect://x".to_string()))),
        |s| s.settings.nwc_done.is_some() && s.account.is_some(),
    );
}

#[test]
fn without_a_clipboard_the_screen_says_to_copy_by_hand() {
    let c = controller(Arc::new(NoClipboard));
    let mut screen = LiveScreen::default();
    screen.intents.push(LiveIntent::Copy("x".to_string()));
    c.pump_live(&mut screen);
    assert!(screen.notice.contains("by hand"), "{}", screen.notice);
}

fn event(id: &str, kind: u16, created: u64, tags: &[&[&str]], pubkey: &str) -> RawEvent {
    RawEvent {
        id: id.to_string(),
        pubkey: pubkey.to_string(),
        created_at: created,
        kind,
        tags: tags
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect(),
        content: String::new(),
        sig: String::new(),
    }
}

#[test]
fn the_stream_state_comes_from_the_newest_30311_and_the_summary_from_the_last_ended_one() {
    let me = "a".repeat(64);
    let ended = event(
        "e1",
        30311,
        100,
        &[
            &["d", "one"],
            &["status", "ended"],
            &["title", "Last night"],
            &["starts", "1000"],
            &["ends", "5025"],
            &["current_participants", "42"],
        ],
        &me,
    );
    let live = event(
        "e2",
        30311,
        200,
        &[&["d", "two"], &["status", "live"], &["starts", "6000"]],
        &me,
    );
    let other = event(
        "e3",
        30311,
        300,
        &[&["d", "x"], &["status", "live"]],
        &"b".repeat(64),
    );
    let state = stream_state(&[ended.clone(), live, other], &me);
    assert_eq!(state.status, Status::Live);
    let s = state.summary.unwrap();
    assert_eq!(s.title, "Last night");
    assert_eq!(s.duration_secs, 4025);
    assert_eq!(s.viewers, Some(42));
    assert_eq!(s.coordinate, format!("30311:{me}:one"));
    assert_eq!(stream_state(&[], &me).status, Status::Unknown);
}

#[test]
fn the_zap_total_counts_each_receipt_once_from_the_request_amount() {
    let signer = nostr::key::Keys::generate();
    let recipient = nostr::key::Keys::generate().public_key().to_hex();
    let request = |msat: &str| {
        nostr::event::EventBuilder::new(nostr::event::Kind::Custom(9734), "")
            .tags([
                nostr::event::Tag::parse(["p", recipient.as_str()]).unwrap(),
                nostr::event::Tag::parse(["amount", msat]).unwrap(),
            ])
            .finalize(&signer)
            .unwrap()
            .as_json()
    };
    let receipt = |id: &str, msat: &str| {
        let d = request(msat);
        event(
            id,
            ZAP_RECEIPT_KIND,
            1,
            &[&["p", &recipient], &["description", &d]],
            &"c".repeat(64),
        )
    };
    let all = vec![
        receipt("r1", "21000"),
        receipt("r1", "21000"),
        receipt("r2", "1500"),
        event("n", 1, 1, &[], "d"),
    ];
    assert_eq!(zap_total_sats(&all), 22);
    assert_eq!(zap_total_sats(&[]), 0);
}
