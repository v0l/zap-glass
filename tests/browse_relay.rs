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
