mod common;

use std::io::Write;
use std::time::Duration;

use common::{LocalRelay, have, loopback_only};
use zap_glass::config::{SETTINGS_LIST, parse_relays};
use zap_glass::model::{LIVE_EVENT_KIND, RawEvent};

fn fixture_events() -> Vec<RawEvent> {
    serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap()
}

fn write_jsonl(events: &[RawEvent]) -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    for e in events {
        let line = serde_json::json!({
            "id": e.id, "pubkey": e.pubkey, "created_at": e.created_at,
            "kind": e.kind, "tags": e.tags, "content": e.content, "sig": e.sig,
        });
        writeln!(f, "{line}").unwrap();
    }
    f
}

#[test]
fn the_browse_fetch_reads_the_recorded_events_back_from_a_local_relay() {
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start_with(0, Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
    let newest = events.iter().map(|e| e.created_at).max().unwrap();
    let (read, reports) =
        zap_glass::fetch::fetch_all_at(&refs, None, None, None, Duration::from_secs(10), newest)
            .unwrap();
    println!("fixture events {} read back {}", events.len(), read.len());
    assert!(reports.iter().all(|r| r.error.is_none()), "{reports:?}");
    assert!(read.iter().all(|e| e.kind == LIVE_EVENT_KIND));
    assert!(read.len() > 100, "read only {}", read.len());
    assert!(read.len() <= events.len());
}

#[test]
fn the_relay_cap_of_500_is_the_relay_query_limit_and_the_count_is_exact() {
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start_with(3, Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let newest = events.iter().map(|e| e.created_at).max().unwrap();
    let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
    let (read, reports) =
        zap_glass::fetch::fetch_all_at(&refs, None, None, None, Duration::from_secs(10), newest)
            .unwrap();
    assert_eq!(reports[0].limits.max_limit, None);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let counted = rt
        .block_on(zap_glass::fetch::count_one(
            &relay.url,
            zap_glass::fetch::live_filter(None, None, 0, None),
            Duration::from_secs(10),
        ))
        .unwrap();
    assert_eq!(counted, events.len());
    assert_eq!(counted, 956);
    assert_eq!(read.len(), 500);
}

#[test]
fn search_asks_the_configured_nip50_relays_with_the_web_app_filter() {
    let filter = zap_glass::fetch::search_filter("music");
    let json: serde_json::Value = serde_json::from_str(&filter.as_json()).unwrap();
    assert_eq!(json["search"], "music");
    assert_eq!(json["kinds"], serde_json::json!([21, 30311]));
    assert_eq!(json["limit"], 50);
    let default = SETTINGS_LIST
        .iter()
        .find(|s| s.key == "account.search_relays")
        .unwrap()
        .default;
    assert_eq!(
        zap_glass::config::parse_relay_list("account.search_relays", default).unwrap(),
        vec![
            "wss://search.nos.today",
            "wss://relay.noswhere.com",
            "wss://relay.ditto.pub",
            "wss://nostr.polyserv.xyz"
        ]
    );
}

#[test]
fn search_sends_the_filter_to_a_local_relay() {
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start_with(4, Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let found = zap_glass::fetch::search_all(&urls, "a", Duration::from_secs(10)).unwrap();
    assert!(found.len() <= zap_glass::fetch::SEARCH_LIMIT);
    assert!(found.iter().all(|e| e.kind == LIVE_EVENT_KIND));
}

#[test]
fn the_browse_relay_setting_is_the_one_account_relays_list() {
    let default = SETTINGS_LIST
        .iter()
        .find(|s| s.key == "account.relays")
        .unwrap()
        .default;
    assert_eq!(parse_relays(default).unwrap().len(), 7);
    let public = parse_relays(default).unwrap();
    assert!(std::panic::catch_unwind(|| loopback_only(&public)).is_err());
}
