use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use futures::{FutureExt, StreamExt};
use nostr_sdk::prelude::*;
use serde::Serialize;
use tokio::task::JoinHandle;

use crate::chat::{
    CHAT_KIND, EMOJI_LIST_KIND, GOAL_KIND, MUTE_KIND, PACK_KIND, REACTION_KIND, Scope,
    ZAP_RECEIPT_KIND,
};
use crate::fetch::{Nip11Limits, fetch_limits, raw};
use crate::model::RawEvent;

pub const WEB_APP_CHAT_LIMIT: usize = 200;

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

const TALK_KINDS: [u16; 4] = [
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
}

#[derive(Clone, Debug, Serialize)]
pub struct ReadReport {
    pub seconds: f64,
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
        connect_wait: Duration,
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
            if let Err(e) = follow(relays, scope, viewer, out, None, connect_wait).await {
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
    tx: crate::wake::Outbox<RawEvent>,
    stop_after: Option<Duration>,
    connect_wait: Duration,
) -> Result<ReadReport> {
    let started = Instant::now();
    let client = Client::default();
    for r in &relays {
        client
            .add_relay(r.as_str())
            .await
            .map_err(|e| anyhow!("relay {r}: {e}"))?;
    }
    let mut notifications = client.notifications();
    client.connect().and_wait(connect_wait).await;
    let first = filters(&scope, viewer.as_deref())?;
    let described: Vec<String> = first.iter().map(|f| f.as_json()).collect();
    for f in &first {
        client
            .subscribe(f.clone())
            .await
            .map_err(|e| anyhow!("subscribe: {e}"))?;
    }
    tracing::info!(relays = relays.len(), filters = first.len(), coordinate = %scope.coordinate, "chat subscribed");
    let mut per_relay: std::collections::BTreeMap<String, usize> =
        relays.iter().map(|r| (r.clone(), 0)).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut requested_authors: BTreeSet<String> = BTreeSet::new();
    let mut new_messages: Vec<String> = Vec::new();
    let mut new_authors: Vec<PublicKey> = Vec::new();
    if let Ok(host) = PublicKey::parse(&scope.host) {
        requested_authors.insert(host.to_hex());
        new_authors.push(host);
    }
    let deadline = stop_after.map(|d| started + d);
    loop {
        if !new_messages.is_empty() || !new_authors.is_empty() {
            if !new_messages.is_empty() {
                let ids = std::mem::take(&mut new_messages);
                let _ = client.subscribe(reaction_filter(&ids)).await;
            }
            if !new_authors.is_empty() {
                let authors = std::mem::take(&mut new_authors);
                let _ = client.subscribe(profile_filter(authors)).await;
            }
        }
        let next = match deadline {
            Some(d) => {
                let Some(wait) = d.checked_duration_since(Instant::now()) else {
                    break;
                };
                match tokio::time::timeout(wait, notifications.next()).await {
                    Ok(n) => n,
                    Err(_) => break,
                }
            }
            None => notifications.next().await,
        };
        let Some(first_note) = next else { break };
        let mut burst = vec![first_note];
        while let Some(Some(more)) = notifications.next().now_or_never() {
            burst.push(more);
        }
        for n in burst {
            let ClientNotification::Event {
                relay_url, event, ..
            } = n
            else {
                continue;
            };
            *per_relay.entry(relay_url.to_string()).or_default() += 1;
            let e: Event = *event;
            if !seen.insert(e.id.to_hex()) {
                continue;
            }
            if e.kind.as_u16() == CHAT_KIND {
                new_messages.push(e.id.to_hex());
                if requested_authors.insert(e.pubkey.to_hex()) {
                    new_authors.push(e.pubkey);
                }
            }
            if e.kind.as_u16() == ZAP_RECEIPT_KIND
                && let Some(sender) = crate::chat::parse_zap(&raw(&e)).and_then(|z| z.sender)
                && let Ok(pk) = PublicKey::parse(&sender)
                && requested_authors.insert(sender)
            {
                new_authors.push(pk);
            }
            if tx.send(raw(&e)).is_err() {
                client.shutdown().await;
                return Ok(report(started, per_relay, described));
            }
        }
    }
    client.shutdown().await;
    let report = report(started, per_relay, described);
    tracing::info!(
        seconds = report.seconds,
        events = seen.len(),
        "chat read finished"
    );
    Ok(report)
}

fn report(
    started: Instant,
    per_relay: std::collections::BTreeMap<String, usize>,
    filters: Vec<String>,
) -> ReadReport {
    ReadReport {
        seconds: started.elapsed().as_secs_f64(),
        relays: per_relay
            .into_iter()
            .map(|(relay, events)| RelayReport {
                connected: events > 0,
                relay,
                events,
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
    connect_wait: Duration,
) -> Result<(Vec<RawEvent>, ReadReport)> {
    let (tx, rx) = channel();
    let report = follow(
        relays,
        scope,
        viewer,
        crate::wake::Outbox::new(tx, crate::wake::WakeSlot::new()),
        Some(Duration::from_secs_f64(seconds)),
        connect_wait,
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

pub async fn publish(
    relays: &[String],
    event: &Event,
    wait: Duration,
) -> Result<Vec<PublishResult>> {
    let mut out = Vec::new();
    let mut allowed = Vec::new();
    for r in relays {
        let url = r.clone();
        let limits = tokio::task::spawn_blocking(move || fetch_limits(&url, wait))
            .await
            .unwrap_or_default();
        match over_limit(&limits, r, event) {
            Some(why) => out.push(PublishResult {
                kind: event.kind.as_u16(),
                event: event.id.to_hex(),
                relay: r.clone(),
                ok: false,
                detail: format!("not sent: {why}"),
            }),
            None => allowed.push(r.clone()),
        }
    }
    if allowed.is_empty() {
        for o in &out {
            tracing::warn!(kind = o.kind, relay = %o.relay, event = %o.event, result = %o.detail, "publish refused");
        }
        return Ok(out);
    }
    let client = Client::default();
    for r in &allowed {
        client
            .add_relay(r.as_str())
            .await
            .map_err(|e| anyhow!("relay {r}: {e}"))?;
    }
    client.connect().and_wait(wait).await;
    let started = Instant::now();
    let sent = client
        .send_event(event)
        .await
        .map_err(|e| anyhow!("publish: {e}"))?;
    for (r, status) in sent.success {
        out.push(PublishResult {
            kind: event.kind.as_u16(),
            event: event.id.to_hex(),
            relay: r.to_string(),
            ok: true,
            detail: format!("{status:?}"),
        });
    }
    for (r, why) in sent.failed {
        out.push(PublishResult {
            kind: event.kind.as_u16(),
            event: event.id.to_hex(),
            relay: r.to_string(),
            ok: false,
            detail: why,
        });
    }
    for o in &out {
        if o.ok {
            tracing::info!(kind = o.kind, relay = %o.relay, event = %o.event, result = "ok", millis = started.elapsed().as_millis() as u64, "publish");
        } else {
            tracing::warn!(kind = o.kind, relay = %o.relay, event = %o.event, result = %o.detail, "publish failed");
        }
    }
    client.shutdown().await;
    Ok(out)
}
