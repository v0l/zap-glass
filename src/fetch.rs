use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::Result;
use nostr_sdk::prelude::*;
use serde::Serialize;

use crate::event_cache::EventCache;
use crate::model::{FEED_WINDOW_SECS, LIVE_EVENT_KIND, RawEvent};

pub const SEARCH_KINDS: [u16; 2] = [LIVE_EVENT_KIND, 21];
pub const SEARCH_LIMIT: usize = 50;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Nip11Limits {
    pub max_limit: Option<u64>,
    pub default_limit: Option<u64>,
    pub max_content_length: Option<u64>,
    pub max_message_length: Option<u64>,
    pub max_subscriptions: Option<u64>,
}

static LIMITS: Mutex<BTreeMap<String, Nip11Limits>> = Mutex::new(BTreeMap::new());

pub fn known_limits(relay: &str) -> Option<Nip11Limits> {
    LIMITS.lock().ok()?.get(relay).cloned()
}

#[derive(Clone, Debug, Serialize)]
pub struct FetchReport {
    pub relay: String,
    pub filter: String,
    pub requested_limit: Option<u64>,
    pub limits: Nip11Limits,
    pub count: usize,
    pub first_ms: Option<u64>,
    pub millis: u128,
    pub error: Option<String>,
}

pub fn http_url(relay: &str) -> String {
    relay
        .replacen("wss://", "https://", 1)
        .replacen("ws://", "http://", 1)
}

pub fn parse_limits(body: &str) -> Nip11Limits {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let l = &v["limitation"];
    Nip11Limits {
        max_limit: l["max_limit"].as_u64(),
        default_limit: l["default_limit"].as_u64(),
        max_content_length: l["max_content_length"].as_u64(),
        max_message_length: l["max_message_length"].as_u64(),
        max_subscriptions: l["max_subscriptions"].as_u64(),
    }
}

pub fn fetch_limits(relay: &str, timeout: Duration) -> Nip11Limits {
    let started = Instant::now();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    let got = agent
        .get(&http_url(relay))
        .header("Accept", "application/nostr+json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string());
    match got {
        Ok(body) => {
            let l = parse_limits(&body);
            tracing::info!(
                relay,
                ?l,
                ms = started.elapsed().as_millis() as u64,
                "nip11"
            );
            if let Ok(mut known) = LIMITS.lock() {
                known.insert(relay.to_string(), l.clone());
            }
            l
        }
        Err(e) => {
            tracing::warn!(relay, error = %e, "nip11 failed");
            Nip11Limits::default()
        }
    }
}

pub fn raw(e: &Event) -> RawEvent {
    RawEvent {
        id: e.id.to_hex(),
        pubkey: e.pubkey.to_hex(),
        created_at: e.created_at.as_secs(),
        kind: e.kind.as_u16(),
        tags: e.tags.iter().map(|t| t.clone().to_vec()).collect(),
        content: e.content.clone(),
        sig: e.sig.to_string(),
    }
}

pub fn raw_unsigned(e: &UnsignedEvent) -> RawEvent {
    RawEvent {
        id: e.id.map(|id| id.to_hex()).unwrap_or_default(),
        pubkey: e.pubkey.to_hex(),
        created_at: e.created_at.as_secs(),
        kind: e.kind.as_u16(),
        tags: e.tags.iter().map(|t| t.clone().to_vec()).collect(),
        content: e.content.clone(),
        sig: String::new(),
    }
}

pub fn live_filter(
    tag: Option<&str>,
    search: Option<&str>,
    since: u64,
    limit: Option<u64>,
) -> Filter {
    let mut f = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .since(Timestamp::from_secs(since));
    if let Some(t) = tag {
        f = f.hashtag(t);
    }
    if let Some(s) = search {
        f = f.search(s);
    }
    if let Some(l) = limit {
        f = f.limit(l as usize);
    }
    f
}

pub fn describe_filter(
    tag: Option<&str>,
    search: Option<&str>,
    since: u64,
    limit: Option<u64>,
) -> String {
    format!(
        "kind={LIVE_EVENT_KIND} since={since} tag={} search={} limit={}",
        tag.unwrap_or("-"),
        search.unwrap_or("-"),
        limit.map(|l| l.to_string()).unwrap_or_else(|| "-".into())
    )
}

pub async fn fetch_one(
    relay: &str,
    tag: Option<&str>,
    search: Option<&str>,
    now: u64,
    limit: Option<u64>,
    timeout: Duration,
) -> (Vec<RawEvent>, FetchReport) {
    let started = Instant::now();
    let limits = tokio::task::block_in_place(|| fetch_limits(relay, timeout));
    let requested = match (limit, limits.max_limit) {
        (Some(l), Some(m)) => Some(l.min(m)),
        (Some(l), None) => Some(l),
        (None, m) => m,
    };
    let since = now.saturating_sub(FEED_WINDOW_SECS);
    let filter_text = describe_filter(tag, search, since, requested);
    let filter = live_filter(tag, search, since, requested);
    let relays = [relay.to_string()];
    let mut reading = crate::feed::read(&relays, vec![filter], timeout, &EventCache::none());
    let mut events = Vec::new();
    let mut first_ms = None;
    while let Some(e) = reading.next().await {
        first_ms.get_or_insert(started.elapsed().as_millis() as u64);
        events.push(raw(&e));
    }
    let error = reading.failure(relay);
    let report = FetchReport {
        relay: relay.to_string(),
        filter: filter_text,
        requested_limit: requested,
        limits,
        count: events.len(),
        first_ms,
        millis: started.elapsed().as_millis(),
        error,
    };
    match &report.error {
        None => tracing::info!(
            relay = %report.relay,
            filter = %report.filter,
            count = report.count,
            ms = report.millis as u64,
            "fetch"
        ),
        Some(e) => tracing::error!(
            relay = %report.relay,
            filter = %report.filter,
            ms = report.millis as u64,
            error = %e,
            tls_provider_installed = crate::tls::installed(),
            "fetch failed"
        ),
    }
    (events, report)
}

pub async fn read_filters(
    relays: &[String],
    filters: Vec<Filter>,
    wait: Duration,
) -> Vec<RawEvent> {
    let reading = crate::feed::read(relays, filters, wait, &EventCache::none());
    let answer = reading.until_every_relay_ends().await;
    answer.events.iter().map(raw).collect()
}

pub fn search_filter(term: &str) -> Filter {
    Filter::new()
        .kinds(SEARCH_KINDS.map(Kind::Custom))
        .search(term)
        .limit(SEARCH_LIMIT)
}

pub fn fetch_all(
    relays: &[&str],
    tag: Option<&str>,
    search: Option<&str>,
    limit: Option<u64>,
    timeout: Duration,
) -> Result<(Vec<RawEvent>, Vec<FetchReport>)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    fetch_all_at(relays, tag, search, limit, timeout, now)
}

pub fn fetch_all_at(
    relays: &[&str],
    tag: Option<&str>,
    search: Option<&str>,
    limit: Option<u64>,
    timeout: Duration,
    now: u64,
) -> Result<(Vec<RawEvent>, Vec<FetchReport>)> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let results = rt.block_on(async {
        futures::future::join_all(
            relays
                .iter()
                .map(|r| fetch_one(r, tag, search, now, limit, timeout)),
        )
        .await
    });
    let mut seen = std::collections::BTreeSet::new();
    let mut all = Vec::new();
    let mut reports = Vec::new();
    for (events, report) in results {
        for e in events {
            if seen.insert(e.id.clone()) {
                all.push(e);
            }
        }
        reports.push(report);
    }
    Ok((all, reports))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nip11_limits_are_read_from_the_limitation_block() {
        let l = parse_limits(r#"{"limitation":{"max_limit":500,"default_limit":100}}"#);
        assert_eq!((l.max_limit, l.default_limit), (Some(500), Some(100)));
        assert_eq!(parse_limits("not json").max_limit, None);
    }

    #[test]
    fn relay_urls_map_to_their_nip11_http_url() {
        assert_eq!(http_url("wss://nos.lol"), "https://nos.lol");
        assert_eq!(http_url("ws://localhost:8081"), "http://localhost:8081");
    }

    #[test]
    fn filter_text_names_every_part() {
        let t = describe_filter(Some("music"), None, 5, Some(9));
        assert_eq!(t, "kind=30311 since=5 tag=music search=- limit=9");
    }
}
