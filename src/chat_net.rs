use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use nostr_sdk::prelude::*;
use serde::Serialize;
use tokio::sync::mpsc::unbounded_channel;
use tokio::task::JoinHandle;

use crate::chat::{
    CHAT_KIND, EMOJI_LIST_KIND, GOAL_KIND, MUTE_KIND, PACK_KIND, REACTION_KIND, Scope,
    ZAP_RECEIPT_KIND,
};
use crate::event_cache::EventCache;
use crate::feed::{Ask, Feed, Growth, Plan, Word, chunked, each};
use crate::fetch::{Nip11Limits, fetch_limits, raw};
use crate::model::RawEvent;

pub const WEB_APP_CHAT_LIMIT: usize = 200;
const CHAT_SLOT: &str = "chat";

fn tag(letter: char) -> SingleLetterTag {
    SingleLetterTag::from_char(letter).expect("a lowercase ascii letter")
}

pub fn filters(scope: &Scope, viewer: Option<&str>) -> Result<Vec<Filter>> {
    let host = PublicKey::parse(&scope.host).map_err(|e| anyhow!("host key: {e}"))?;
    let mut people = vec![host];
    if let Some(v) = viewer.and_then(|v| PublicKey::parse(v).ok()) {
        people.push(v);
    }
    let mut out = vec![
        Filter::new()
            .kind(Kind::Custom(CHAT_KIND))
            .custom_tag(tag('a'), scope.coordinate.clone())
            .limit(WEB_APP_CHAT_LIMIT),
        zap_receipt_filter([scope.coordinate.clone()]).limit(WEB_APP_CHAT_LIMIT),
        Filter::new()
            .authors(people.clone())
            .kind(Kind::Custom(MUTE_KIND)),
        Filter::new()
            .authors(people.clone())
            .kinds([Kind::Custom(PACK_KIND), Kind::Custom(EMOJI_LIST_KIND)]),
    ];
    if let Some(goal) = &scope.goal {
        out.push(
            Filter::new()
                .kind(Kind::Custom(ZAP_RECEIPT_KIND))
                .custom_tag(tag('e'), goal.clone())
                .limit(WEB_APP_CHAT_LIMIT),
        );
        if let Ok(id) = EventId::parse(goal) {
            out.push(Filter::new().id(id).kind(Kind::Custom(GOAL_KIND)));
        }
    }
    Ok(out)
}

pub fn zap_receipt_filter(coordinates: impl IntoIterator<Item = String>) -> Filter {
    Filter::new()
        .kind(Kind::Custom(ZAP_RECEIPT_KIND))
        .custom_tags(tag('a'), coordinates)
}

pub(crate) const TALK_KINDS: [u16; 4] = [
    crate::talk::NOTE_KIND,
    REACTION_KIND,
    crate::talk::REPOST_KIND,
    ZAP_RECEIPT_KIND,
];

pub fn talk_filter(letter: char, about: Vec<String>) -> Filter {
    Filter::new()
        .kinds(TALK_KINDS.map(Kind::Custom))
        .custom_tags(tag(letter), about)
}

pub fn received_zaps_filter(key: PublicKey) -> Filter {
    Filter::new()
        .kind(Kind::Custom(ZAP_RECEIPT_KIND))
        .pubkey(key)
}

pub fn reaction_filter(message_ids: &[String]) -> Filter {
    Filter::new()
        .kind(Kind::Custom(REACTION_KIND))
        .custom_tags(tag('e'), message_ids.iter().cloned())
}

pub fn profile_filter(authors: Vec<PublicKey>) -> Filter {
    Filter::new().kind(Kind::Metadata).authors(authors)
}

#[derive(Clone, Debug, Serialize)]
pub struct RelayReport {
    pub relay: String,
    pub connected: bool,
    pub events: usize,
    pub first_event_ms: Option<u64>,
    pub eose_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReadReport {
    pub seconds: f64,
    pub subscribed_ms: u64,
    pub first_message_ms: Option<u64>,
    pub relays: Vec<RelayReport>,
    pub filters: Vec<String>,
}

pub struct ChatFeed {
    rt: tokio::runtime::Runtime,
    rx: Receiver<RawEvent>,
    task: Option<JoinHandle<()>>,
    wake: crate::wake::WakeSlot,
}

impl ChatFeed {
    pub fn start(
        relays: Vec<String>,
        scope: Scope,
        viewer: Option<String>,
        wait: Duration,
        cache: EventCache,
    ) -> Result<ChatFeed> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = channel();
        let wake = crate::wake::WakeSlot::new();
        let hook = wake.clone();
        let task = rt.spawn(async move {
            let out = crate::wake::Outbox::new(tx, hook);
            if let Err(e) = follow(relays, scope, viewer, (wait, cache), out, None).await {
                tracing::error!("chat feed: {e:#}");
            }
        });
        Ok(ChatFeed {
            rt,
            rx,
            task: Some(task),
            wake,
        })
    }

    pub fn set_wake(&self, wake: crate::wake::Wake) {
        self.wake.set(wake);
    }

    pub fn drain(&self) -> Vec<RawEvent> {
        self.rx.try_iter().collect()
    }

    pub fn runtime(&self) -> &tokio::runtime::Handle {
        self.rt.handle()
    }

    pub fn stop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
    }
}

impl Drop for ChatFeed {
    fn drop(&mut self) {
        self.stop();
    }
}

pub async fn follow(
    relays: Vec<String>,
    scope: Scope,
    viewer: Option<String>,
    (wait, cache): (Duration, EventCache),
    tx: crate::wake::Outbox<RawEvent>,
    stop_after: Option<Duration>,
) -> Result<ReadReport> {
    let started = Instant::now();
    let (news_tx, mut news_rx) = unbounded_channel();
    let mut feed = Feed::new(wait, cache, move |news| {
        let _ = news_tx.send(news);
    });
    let first = filters(&scope, viewer.as_deref())?;
    let described: Vec<String> = first.iter().map(|f| f.as_json()).collect();
    let ask = |slot: &str, items: Vec<String>, plan: Plan, growth: Growth| Ask {
        slot: slot.to_string(),
        generation: 0,
        items,
        plan,
        growth,
    };
    tracing::info!(relays = relays.len(), filters = first.len(), coordinate = %scope.coordinate, "chat subscribed");
    feed.ask(
        &relays,
        ask(CHAT_SLOT, Vec::new(), each(first), Growth::Replaces),
    );
    let mut timing = Timing {
        subscribed_ms: millis(started),
        first_message_ms: None,
        relays: relays
            .iter()
            .map(|r| (r.clone(), RelayTiming::default()))
            .collect(),
    };
    let mut seen: BTreeSet<EventId> = BTreeSet::new();
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut authors: Vec<String> = Vec::new();
    for key in std::iter::once(&scope.host).chain(viewer.as_ref()) {
        if let Ok(pk) = PublicKey::parse(key)
            && asked.insert(pk.to_hex())
        {
            authors.push(pk.to_hex());
        }
    }
    let mut messages: Vec<String> = Vec::new();
    let deadline = stop_after.map(|d| started + d);
    loop {
        if !messages.is_empty() {
            let items = std::mem::take(&mut messages);
            let plan: Plan =
                Arc::new(|items, limits| chunked(items, limits, |c| reaction_filter(&c)));
            feed.ask(
                &relays,
                ask("reactions", items, plan, Growth::AddsAndFollows),
            );
        }
        if !authors.is_empty() {
            let items = std::mem::take(&mut authors);
            feed.ask(
                &relays,
                ask("names", items, crate::hub::people_plan(), Growth::Adds),
            );
        }
        let next = match deadline {
            Some(d) => tokio::time::timeout_at(d.into(), news_rx.recv())
                .await
                .unwrap_or_default(),
            None => news_rx.recv().await,
        };
        let Some(mut news) = next else { break };
        loop {
            if let Word::Event(e) = &news.word {
                timing.heard(&news.relay, started);
                if seen.insert(e.id) {
                    if e.kind.as_u16() == CHAT_KIND {
                        if timing.first_message_ms.is_none() {
                            timing.first_message_ms = Some(millis(started));
                            tracing::info!(relay = %news.relay, millis = millis(started), "chat first message");
                        }
                        messages.push(e.id.to_hex());
                        if asked.insert(e.pubkey.to_hex()) {
                            authors.push(e.pubkey.to_hex());
                        }
                    }
                    let event = raw(e);
                    if e.kind.as_u16() == ZAP_RECEIPT_KIND
                        && let Some(sender) = crate::chat::parse_zap(&event).and_then(|z| z.sender)
                        && PublicKey::parse(&sender).is_ok()
                        && asked.insert(sender.clone())
                    {
                        authors.push(sender);
                    }
                    if tx.send(event).is_err() {
                        return Ok(report(started, timing, described));
                    }
                }
            } else if matches!(news.word, Word::Stored) && news.slot == CHAT_SLOT {
                timing.ended(&news.relay, started);
            }
            match news_rx.try_recv() {
                Ok(more) => news = more,
                Err(_) => break,
            }
        }
    }
    let report = report(started, timing, described);
    tracing::info!(
        seconds = report.seconds,
        events = seen.len(),
        "chat read finished"
    );
    Ok(report)
}

fn millis(since: Instant) -> u64 {
    since.elapsed().as_millis() as u64
}

#[derive(Default)]
struct RelayTiming {
    events: usize,
    first_event_ms: Option<u64>,
    eose_ms: Option<u64>,
}

struct Timing {
    subscribed_ms: u64,
    first_message_ms: Option<u64>,
    relays: std::collections::BTreeMap<String, RelayTiming>,
}

impl Timing {
    fn heard(&mut self, relay: &str, started: Instant) {
        if let Some(t) = self.relays.get_mut(relay) {
            t.events += 1;
            t.first_event_ms.get_or_insert(millis(started));
        }
    }

    fn ended(&mut self, relay: &str, started: Instant) {
        if let Some(t) = self.relays.get_mut(relay)
            && t.eose_ms.is_none()
        {
            t.eose_ms = Some(millis(started));
            tracing::info!(relay, millis = millis(started), "chat eose");
        }
    }
}

fn report(started: Instant, timing: Timing, filters: Vec<String>) -> ReadReport {
    ReadReport {
        seconds: started.elapsed().as_secs_f64(),
        subscribed_ms: timing.subscribed_ms,
        first_message_ms: timing.first_message_ms,
        relays: timing
            .relays
            .into_iter()
            .map(|(relay, t)| RelayReport {
                connected: t.events > 0 || t.eose_ms.is_some(),
                relay,
                events: t.events,
                first_event_ms: t.first_event_ms,
                eose_ms: t.eose_ms,
            })
            .collect(),
        filters,
    }
}

pub async fn read_for(
    relays: Vec<String>,
    scope: Scope,
    viewer: Option<String>,
    seconds: f64,
) -> Result<(Vec<RawEvent>, ReadReport)> {
    let (tx, rx) = channel();
    let time = Duration::from_secs_f64(seconds);
    let report = follow(
        relays,
        scope,
        viewer,
        (time, EventCache::none()),
        crate::wake::Outbox::new(tx, crate::wake::WakeSlot::new()),
        Some(time),
    )
    .await?;
    Ok((rx.try_iter().collect(), report))
}

#[derive(Clone, Debug, Serialize)]
pub struct PublishResult {
    pub kind: u16,
    pub event: String,
    pub relay: String,
    pub ok: bool,
    pub detail: String,
    pub millis: u64,
}

pub fn over_limit(limits: &Nip11Limits, relay: &str, event: &Event) -> Option<String> {
    let chars = event.content.chars().count() as u64;
    if let Some(max) = limits.max_content_length
        && chars > max
    {
        return Some(format!(
            "message is {chars} characters, over the {max} allowed by {relay} (NIP-11 limitation.max_content_length)"
        ));
    }
    let bytes = event.as_json().len() as u64;
    if let Some(max) = limits.max_message_length
        && bytes > max
    {
        return Some(format!(
            "event is {bytes} bytes, over the {max} allowed by {relay} (NIP-11 limitation.max_message_length)"
        ));
    }
    None
}

pub async fn publish_each(
    relays: &[String],
    event: &Event,
    wait: Duration,
    mut each: impl FnMut(&PublishResult),
) -> Result<Vec<PublishResult>> {
    let client = Client::default();
    for r in relays {
        client
            .add_relay(r.as_str())
            .await
            .map_err(|e| anyhow!("relay {r}: {e}"))?;
    }
    let started = Instant::now();
    let mut sending: FuturesUnordered<_> = relays
        .iter()
        .map(|r| publish_one(&client, r, event, wait))
        .collect();
    let mut out = Vec::new();
    while let Some((ok, detail, relay)) = sending.next().await {
        let o = PublishResult {
            kind: event.kind.as_u16(),
            event: event.id.to_hex(),
            relay,
            ok,
            detail,
            millis: millis(started),
        };
        if o.ok {
            tracing::info!(kind = o.kind, relay = %o.relay, event = %o.event, result = "ok", millis = o.millis, "publish");
        } else {
            tracing::warn!(kind = o.kind, relay = %o.relay, event = %o.event, result = %o.detail, millis = o.millis, "publish failed");
        }
        each(&o);
        out.push(o);
    }
    drop(sending);
    client.shutdown().await;
    Ok(out)
}

async fn publish_one(
    client: &Client,
    relay: &str,
    event: &Event,
    wait: Duration,
) -> (bool, String, String) {
    let sent = async {
        let url = relay.to_string();
        let limits = tokio::task::spawn_blocking(move || fetch_limits(&url, wait))
            .await
            .unwrap_or_default();
        if let Some(why) = over_limit(&limits, relay, event) {
            return Err(format!("not sent: {why}"));
        }
        client
            .try_connect_relay(relay, wait)
            .await
            .map_err(|e| format!("not connected: {e}"))?;
        let sent = client
            .send_event(event)
            .to([relay])
            .ok_timeout(wait)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(why) = sent.failed.into_values().next() {
            return Err(why);
        }
        match sent.success.into_values().next() {
            Some(status) => Ok(format!("{status:?}")),
            None => Err("no answer".to_string()),
        }
    };
    match sent.await {
        Ok(detail) => (true, detail, relay.to_string()),
        Err(why) => (false, why, relay.to_string()),
    }
}

pub async fn publish(
    relays: &[String],
    event: &Event,
    wait: Duration,
) -> Result<Vec<PublishResult>> {
    publish_each(relays, event, wait, |_| {}).await
}
