use std::sync::{Arc, Mutex};
use std::time::Duration;

use zap_glass::event_cache::EventCache;
use zap_glass::feed::read;

fn record_panics() -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    std::panic::set_hook(Box::new(move |info| {
        sink.lock().unwrap().push(info.to_string());
    }));
    seen
}

#[test]
fn relays_connect_does_not_panic_building_the_tls_client() {
    zap_glass::tls::init_crypto();
    let seen = record_panics();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming().flatten() {
                held.push(stream);
            }
        });
        let urls = [format!("wss://127.0.0.1:{port}")];
        let none = EventCache::none();
        let mut reading = read(&urls, Vec::new(), Duration::from_secs(2), &none);
        assert!(reading.next().await.is_none());
        assert!(reading.failure(&urls[0]).is_some());
    });
    let panics = seen.lock().unwrap().clone();
    let _ = std::panic::take_hook();
    assert!(panics.is_empty(), "{panics:?}");
}

#[test]
#[ignore]
fn real_relays_connect() {
    zap_glass::tls::init_crypto();
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let urls: Vec<String> = [
            "wss://relay.snort.social",
            "wss://nos.lol",
            "wss://relay.damus.io",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let filter = nostr::filter::Filter::new().limit(1);
        let none = EventCache::none();
        let mut reading = read(&urls, vec![filter], Duration::from_secs(15), &none);
        assert!(reading.next().await.is_some());
    });
}
