use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use base64::Engine;
use nostr::event::Event;
use nostr::key::Keys;
use zap_glass::live_api::{ENDPOINTS, LiveApi, Verb};
use zap_glass::signer::{LocalSigner, Signer};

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

const CANARY: &str = "CANARY-STREAM-KEY-5f3a9c";

fn serve_once(body: String) -> (String, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = vec![0u8; 8192];
        let n = s.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(reply.as_bytes()).unwrap();
        req
    });
    (url, h)
}

fn account_body() -> String {
    serde_json::json!({
        "endpoints": [{"name": "Good", "url": "rtmp://h/live", "key": CANARY,
            "capabilities": [], "cost": {"unit": "min", "rate": 1.0}}],
        "balance": 5,
        "tos": {"accepted": true, "link": "l"},
        "forwards": [],
        "details": null,
        "has_nwc": false
    })
    .to_string()
}

#[test]
fn every_signed_endpoint_sends_its_verb_with_a_matching_nip98_event() {
    let cap = Capture::default();
    let sub = tracing_subscriber::fmt()
        .with_writer(cap.clone())
        .with_ansi(false)
        .finish();
    let _log = tracing::subscriber::set_default(sub);
    let signer = LocalSigner::new(Keys::generate());
    let rt = tokio::runtime::Runtime::new().unwrap();
    let mut sent = Vec::new();
    for spec in ENDPOINTS.iter().filter(|e| e.auth) {
        let (url, server) = serve_once("{}".to_string());
        let api = LiveApi::new(&url, std::time::Duration::from_secs(5));
        let id = spec.path.contains("{id}").then_some("7");
        rt.block_on(api.call::<serde_json::Value>(&signer, spec, id, &[], None))
            .unwrap_or_else(|e| panic!("{}: {e:#}", spec.name));
        let req = server.join().unwrap();
        let path = format!("/api/v1{}", spec.path.replace("{id}", "7"));
        let verb = spec.verb.name();
        assert!(req.starts_with(&format!("{verb} {path} ")), "{req}");
        let event = auth_event(&req);
        assert_eq!(tag(&event, "u"), format!("{url}{path}"));
        assert_eq!(tag(&event, "method"), verb);
        sent.push(spec.verb);
    }
    for verb in [Verb::Get, Verb::Post, Verb::Patch, Verb::Delete] {
        assert!(sent.contains(&verb), "no endpoint covers {}", verb.name());
    }
}

fn auth_event(req: &str) -> Event {
    let auth = req
        .lines()
        .find_map(|l| {
            l.strip_prefix("authorization: ")
                .or(l.strip_prefix("Authorization: "))
        })
        .expect("authorization header");
    let token = auth.strip_prefix("Nostr ").expect("Nostr scheme");
    let json = base64::engine::general_purpose::STANDARD
        .decode(token.trim())
        .unwrap();
    let event = Event::from_json(&json).unwrap();
    event.verify().unwrap();
    assert_eq!(event.kind.as_u16(), 27235);
    event
}

fn tag(event: &Event, name: &str) -> String {
    event
        .tags
        .iter()
        .find(|t| t.as_slice().first().map(String::as_str) == Some(name))
        .and_then(|t| t.as_slice().get(1).cloned())
        .unwrap()
}

#[test]
fn the_account_call_signs_nip98_for_the_exact_url_and_logs_no_key_or_auth_header() {
    let cap = Capture::default();
    let sub = tracing_subscriber::fmt()
        .with_writer(cap.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let (url, server) = serve_once(account_body());
    let keys = Keys::generate();
    let signer = LocalSigner::new(keys.clone());
    let api = LiveApi::new(&url, std::time::Duration::from_secs(5));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let info = tracing::subscriber::with_default(sub, || {
        rt.block_on(async { api.account(&signer).await.unwrap() })
    });
    assert_eq!(info.endpoints[0].key, CANARY);
    let req = server.join().unwrap();
    assert!(req.starts_with("GET /api/v1/account "), "{req}");
    let event = auth_event(&req);
    assert_eq!(event.pubkey, keys.public_key());
    assert_eq!(tag(&event, "u"), format!("{url}/api/v1/account"));
    assert_eq!(tag(&event, "method"), "GET");
    let token = req
        .lines()
        .find_map(|l| l.split_once("Nostr "))
        .expect("Nostr scheme")
        .1;

    let log = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(
        log.contains("GET") && log.contains("/api/v1/account") && log.contains("200"),
        "{log}"
    );
    for secret in [
        CANARY,
        token.trim(),
        "Nostr ",
        "authorization",
        "Authorization",
    ] {
        assert!(!log.contains(secret), "the log holds {secret:?}: {log}");
    }
    let _: &dyn Signer = &signer;
}
