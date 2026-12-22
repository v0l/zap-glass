use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use base64::Engine;
use nostr::event::Event;
use nostr::key::Keys;
use zap_glass::live_api::LiveApi;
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
    assert_eq!(event.pubkey, keys.public_key());
    let tag = |name: &str| {
        event
            .tags
            .iter()
            .find(|t| t.as_slice().first().map(String::as_str) == Some(name))
            .and_then(|t| t.as_slice().get(1).cloned())
            .unwrap()
    };
    assert_eq!(tag("u"), format!("{url}/api/v1/account"));
    assert_eq!(tag("method"), "GET");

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
