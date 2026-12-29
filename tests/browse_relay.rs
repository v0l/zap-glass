mod common;

use common::need;

use std::io::Write;
use std::time::Duration;

use common::{LocalRelay, loopback_only};
use zap_glass::config::{SETTINGS_LIST, parse_relays};
use zap_glass::loader::{Loader, Need, Setup};
use zap_glass::model::{LIVE_EVENT_KIND, RawEvent};
use zap_glass::screen::Page;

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
fn a_video_opened_by_link_also_brings_videos_from_other_channels() {
    need("nak");
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/videos.json")).unwrap();
    let watched = events.iter().find(|e| e.kind == 21).unwrap();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start(Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let mut loader = Loader::start(Setup {
        relays: urls.clone(),
        search_relays: urls,
        provider_relays: Vec::new(),
        wait: Duration::from_secs(10),
    })
    .unwrap();
    let need_video = Need::Video(watched.id.clone());
    loader.need(need_video.clone());
    let others = |loader: &mut Loader| {
        loader.poll();
        let videos = &loader.latest().social.videos;
        videos.iter().any(|v| v.host != watched.pubkey)
    };
    loader.wait_settled(&need_video);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !others(&mut loader) {
        assert!(std::time::Instant::now() < deadline, "only the channel");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_browse_fetch_reads_the_recorded_events_back_from_a_local_relay() {
    need("nak");
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start(Some(jsonl.path()));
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
    need("nak");
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start(Some(jsonl.path()));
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
    need("nak");
    let events = fixture_events();
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start(Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let found = zap_glass::fetch::search_all(&urls, "a", Duration::from_secs(10)).unwrap();
    assert!(found.len() <= zap_glass::fetch::SEARCH_LIMIT);
    assert!(found.iter().all(|e| e.kind == LIVE_EVENT_KIND));
}

#[test]
fn a_category_page_ranks_streamers_by_every_zap_it_ever_got() {
    use nostr::nips::nip57::ZapRequestData;
    use nostr::prelude::*;
    need("nak");
    let (host, zapper) = (Keys::generate(), Keys::generate());
    let then = zap_glass::loader::unix_now() - 40 * 24 * 60 * 60;
    let tag = |parts: &[&str]| Tag::parse(parts.iter().copied()).unwrap();
    let sign = |keys: &Keys, builder: EventBuilder| {
        let e = builder
            .custom_created_at(Timestamp::from_secs(then))
            .finalize(keys)
            .unwrap();
        zap_glass::fetch::raw(&e)
    };
    let request = ZapRequestData::new(
        host.public_key(),
        [RelayUrl::parse("ws://127.0.0.1:1").unwrap()],
    )
    .amount(5_000_000)
    .into_event_builder()
    .finalize(&zapper)
    .unwrap();
    let events = vec![
        sign(
            &host,
            EventBuilder::new(Kind::Custom(LIVE_EVENT_KIND), "").tags([
                tag(&["d", "old"]),
                tag(&["status", "ended"]),
                tag(&["t", "internal:gaming"]),
            ]),
        ),
        sign(
            &zapper,
            EventBuilder::new(Kind::ZapReceipt, "").tags([
                tag(&["p", &host.public_key().to_hex()]),
                tag(&["a", &format!("30311:{}:old", host.public_key().to_hex())]),
                tag(&["description", &request.as_json()]),
            ]),
        ),
        sign(
            &host,
            EventBuilder::new(Kind::Metadata, r#"{"name":"Old Favourite"}"#),
        ),
    ];
    let jsonl = write_jsonl(&events);
    let relay = LocalRelay::start(Some(jsonl.path()));
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let mut loader = Loader::start(Setup {
        relays: urls.clone(),
        search_relays: urls,
        provider_relays: Vec::new(),
        wait: Duration::from_secs(10),
    })
    .unwrap();
    let wanted = Need::of(&Page::Category("gaming".into()));
    loader.need(wanted.clone());
    let view = loader.wait_settled(&wanted);
    let coordinate = format!("30311:{}:old", host.public_key().to_hex());
    let hex = host.public_key().to_hex();
    assert_eq!(
        view.social.zaps.top_recipients([coordinate.as_str()], 6),
        vec![(hex.clone(), 5_000)]
    );
    assert_eq!(view.social.zaps.sats(&coordinate), 0);
    assert_eq!(view.social.name(&hex), "Old Favourite");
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
