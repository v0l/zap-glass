use std::sync::{Arc, Mutex};
use std::time::Duration;

use nostr::event::FinalizeEvent;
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
