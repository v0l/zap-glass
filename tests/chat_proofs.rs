use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nostr::key::Keys;
use zap_glass::auth::Auth;
use zap_glass::chat::{ChatLog, Item, message_builder, sample_scope, sign_builder};
use zap_glass::chat_net;
use zap_glass::signer::{FakeSigner, Signer};
use zap_glass::vault::MemoryStore;
use zap_glass::zap;

mod common;
use common::{LocalRelay, have};

const SPEC_INVOICE_MSAT: u64 = 2_000_000_000;
const LOCAL_RELAY_CONNECT_SECS: f64 = 2.0;
const SPEC_INVOICE: &str = "lnbc20m1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqhp58yjmdan79s6qqdhdzgynm4zwqd5d7xmw5fk98klysy043l2ahrqs9qrsgq7ea976txfraylvgzuxs8kgcw23ezlrszfnh8r6qtfpr6cxga50aj6txm9rxrydzd06dfeawfk6swupvz4erwnyutnjq7x39ymw6j38gp7ynn44";

fn serve_lnurl(invoice: &'static str) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let b = base.clone();
    let h = std::thread::spawn(move || {
        let mut paths = Vec::new();
        for _ in 0..2 {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 16384];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let body = if path.starts_with("/pay") {
                format!(
                    r#"{{"callback":"{b}/cb","maxSendable":10000000000,"minSendable":1000,"tag":"payRequest","metadata":"[[\"text/plain\",\"x\"]]","allowsNostr":true,"nostrPubkey":"79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"}}"#
                )
            } else {
                format!(r#"{{"pr":"{invoice}","routes":[]}}"#)
            };
            paths.push(path);
            write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
        paths
    });
    (base, h)
}

fn target() -> zap::ZapTarget {
    zap::ZapTarget {
        recipient: Keys::generate().public_key(),
        coordinate: Some(
            nostr::nips::nip01::Coordinate::parse(&sample_scope().coordinate).unwrap(),
        ),
        pay: String::new(),
        relays: vec!["wss://relay.example.com".to_string()],
    }
}

#[test]
fn the_lnurl_stub_gets_the_pay_request_then_a_callback_carrying_the_signed_zap_request() {
    let (base, handle) = serve_lnurl(SPEC_INVOICE);
    let (url, pay) = zap::resolve(&format!("{base}/pay"), Duration::from_secs(5)).unwrap();
    assert!(url.ends_with("/pay"));
    let t = target();
    let plan = zap::plan(&t, SPEC_INVOICE_MSAT, "gm", Some(&url));
    let signer = FakeSigner::new();
    let request = pollster::block_on(zap::sign_request(&signer, &plan, &t)).unwrap();
    let info =
        zap::request_invoice(&pay, SPEC_INVOICE_MSAT, &request, Duration::from_secs(5)).unwrap();
    assert_eq!(info.amount_msat, SPEC_INVOICE_MSAT);
    let paths = handle.join().unwrap();
    assert!(paths[1].starts_with("/cb?"));
    assert!(paths[1].contains("amount=2000000000"));
    assert!(paths[1].contains("nostr="));
}

#[test]
fn an_invoice_for_the_wrong_amount_is_refused() {
    let (base, handle) = serve_lnurl(SPEC_INVOICE);
    let (url, pay) = zap::resolve(&format!("{base}/pay"), Duration::from_secs(5)).unwrap();
    let t = target();
    let plan = zap::plan(&t, 3_000_000_000, "", Some(&url));
    let signer = FakeSigner::new();
    let request = pollster::block_on(zap::sign_request(&signer, &plan, &t)).unwrap();
    assert!(zap::request_invoice(&pay, 3_000_000_000, &request, Duration::from_secs(5)).is_err());
    let _ = handle.join();
}

#[test]
fn a_chat_message_published_to_a_local_relay_is_read_back_and_the_publish_is_reported() {
    if !have("nak") {
        return;
    }
    let relay = LocalRelay::start_with(61, None);
    let scope = sample_scope();
    let signer = FakeSigner::new();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ev = rt
        .block_on(sign_builder(
            &signer,
            message_builder(&scope, "hello local relay", &[]).unwrap(),
        ))
        .unwrap();
    let results = rt
        .block_on(chat_net::publish(
            std::slice::from_ref(&relay.url),
            &ev,
            Duration::from_secs(5),
        ))
        .unwrap();
    assert_eq!(results.len(), 1);
    assert!(results[0].ok, "{results:?}");
    assert_eq!(results[0].kind, 1311);
    assert_eq!(results[0].event, ev.id.to_hex());
    let (events, report) = rt
        .block_on(chat_net::read_for(
            vec![relay.url.clone()],
            scope.clone(),
            None,
            2.0,
            Duration::from_secs_f64(LOCAL_RELAY_CONNECT_SECS),
        ))
        .unwrap();
    assert_eq!(report.relays[0].events, 1);
    let mut log = ChatLog::new(scope);
    log.ingest_all(events.iter());
    assert!(matches!(&log.all()[0], Item::Message(m) if m.content == "hello local relay"));
}

#[test]
fn the_viewers_own_mute_list_from_a_local_relay_hides_that_pubkeys_chat() {
    if !have("nak") {
        return;
    }
    let relay = LocalRelay::start_with(62, None);
    let scope = sample_scope();
    let viewer = FakeSigner::new();
    let spammer = FakeSigner::new();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let wait = Duration::from_secs(2);
    let say = |who: &FakeSigner, text: &str| {
        let ev = rt
            .block_on(sign_builder(
                who,
                message_builder(&scope, text, &[]).unwrap(),
            ))
            .unwrap();
        rt.block_on(chat_net::publish(
            std::slice::from_ref(&relay.url),
            &ev,
            wait,
        ))
        .unwrap();
    };
    say(&spammer, "buy now");
    say(&viewer, "hello");
    let spam_key = rt.block_on(spammer.public_key()).unwrap();
    let mute = rt
        .block_on(sign_builder(
            &viewer,
            nostr::event::EventBuilder::new(nostr::event::Kind::MuteList, "")
                .tag(nostr::event::Tag::public_key(spam_key)),
        ))
        .unwrap();
    rt.block_on(chat_net::publish(
        std::slice::from_ref(&relay.url),
        &mute,
        wait,
    ))
    .unwrap();
    let viewer_hex = rt.block_on(viewer.public_key()).unwrap().to_hex();
    let read = |who: Option<String>| {
        let (events, _) = rt
            .block_on(chat_net::read_for(
                vec![relay.url.clone()],
                scope.clone(),
                who,
                1.5,
                wait,
            ))
            .unwrap();
        let mut log = ChatLog::new(scope.clone());
        log.ingest_all(events.iter());
        log.visible()
            .iter()
            .filter_map(|i| match i {
                Item::Message(m) => Some(m.content.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(read(None).len(), 2);
    assert_eq!(read(Some(viewer_hex)), vec!["hello".to_string()]);
}

#[test]
fn a_message_over_the_relay_nip11_content_limit_is_refused_with_the_number_and_source() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = s.read(&mut buf).unwrap();
        let body = r#"{"limitation":{"max_content_length":10}}"#;
        write!(
            s,
            "HTTP/1.1 200 OK\r\ncontent-type: application/nostr+json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    let url = format!("ws://127.0.0.1:{port}");
    let signer = FakeSigner::new();
    let ev = pollster::block_on(sign_builder(
        &signer,
        message_builder(&sample_scope(), "this message is longer than ten", &[]).unwrap(),
    ))
    .unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let out = rt
        .block_on(chat_net::publish(&[url], &ev, Duration::from_secs(2)))
        .unwrap();
    server.join().unwrap();
    assert_eq!(out.len(), 1);
    assert!(!out[0].ok);
    assert!(
        out[0].detail.contains("over the 10 allowed"),
        "{}",
        out[0].detail
    );
    assert!(out[0].detail.contains("max_content_length"));
}

#[test]
fn the_signed_message_and_reaction_carry_the_nip30_emoji_tags() {
    let emoji = vec![("soon".to_string(), "https://e.example/soon.png".to_string())];
    let signer = FakeSigner::new();
    let msg = pollster::block_on(sign_builder(
        &signer,
        message_builder(&sample_scope(), "go :soon:", &emoji).unwrap(),
    ))
    .unwrap();
    let react = pollster::block_on(sign_builder(
        &signer,
        zap_glass::chat::reaction_builder(&"a".repeat(64), &"b".repeat(64), ":soon:", &emoji)
            .unwrap(),
    ))
    .unwrap();
    for ev in [msg, react] {
        let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
        assert!(
            tags.iter()
                .any(|t| t == &["emoji", "soon", "https://e.example/soon.png"]),
            "{tags:?}"
        );
    }
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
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

#[test]
fn the_wallet_connection_secret_never_reaches_the_log_or_an_error() {
    let canary = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";
    let wallet = Keys::generate().public_key().to_hex();
    let uri =
        format!("nostr+walletconnect://{wallet}?relay=ws%3A%2F%2F127.0.0.1%3A1&secret={canary}");
    let cap = Capture::default();
    let sub = tracing_subscriber::fmt()
        .with_writer(cap.clone())
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let (shown, error, stored_status) = tracing::subscriber::with_default(sub, || {
        let auth = Auth::new(Box::new(MemoryStore::default()));
        auth.set_nwc(&uri).unwrap();
        let parsed = zap::parse_nwc(&uri).unwrap();
        let summary = zap::nwc_summary(&parsed);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt
            .block_on(zap::pay_with_nwc(
                parsed,
                SPEC_INVOICE,
                Duration::from_millis(300),
            ))
            .unwrap_err();
        (summary, format!("{err:#}"), auth.nwc().unwrap().is_some())
    });
    assert!(stored_status);
    let log = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("wallet connection stored"), "{log}");
    assert!(!log.contains(canary), "secret in the log");
    assert!(!shown.contains(canary));
    assert!(!error.contains(canary), "secret in the error: {error}");
}
