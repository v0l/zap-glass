use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use futures::StreamExt;
use nostr_sdk::prelude::*;
use serde::Serialize;
use tokio::task::JoinHandle;

use crate::chat::{
    CHAT_KIND, GOAL_KIND, MUTE_KIND, REACTION_KIND, Scope, ZAP_RECEIPT_KIND,
};
use crate::fetch::raw;
use crate::model::RawEvent;

pub const WEB_APP_CHAT_LIMIT: usize = 200;
const REACTION_RESUBSCRIBE_EVERY: usize = 25;
const PROFILE_BATCH: usize = 20;
const PROFILE_FLUSH_EVERY: Duration = Duration::from_secs(2);

fn tag(letter: char) -> SingleLetterTag {
    SingleLetterTag::from_char(letter).expect("a lowercase ascii letter")
}

pub fn filters(scope: &Scope, viewer: Option<&str>, reaction_targets: &[String]) -> Result<Vec<Filter>> {
    let coordinate = Coordinate::parse(&scope.coordinate).map_err(|e| anyhow!("coordinate: {e}"))?;
    let host = PublicKey::parse(&scope.host).map_err(|e| anyhow!("host key: {e}"))?;
    let mut out = vec![
        Filter::new()
            .kind(Kind::Custom(CHAT_KIND))
            .custom_tag(tag('a'), scope.coordinate.clone())
            .limit(WEB_APP_CHAT_LIMIT),
        Filter::new()
            .kind(Kind::Custom(ZAP_RECEIPT_KIND))
            .custom_tag(tag('a'), scope.coordinate.clone())
            .limit(WEB_APP_CHAT_LIMIT),
        Filter::new().author(host).kind(Kind::Custom(MUTE_KIND)).limit(1),
    ];
    let _ = coordinate;
    if let Some(v) = viewer.and_then(|v| PublicKey::parse(v).ok()) {
        out.push(Filter::new().author(v).kind(Kind::Custom(MUTE_KIND)).limit(1));
    }
    if let Some(goal) = &scope.goal {
        out.push(
            Filter::new()
                .kind(Kind::Custom(ZAP_RECEIPT_KIND))
                .custom_tag(tag('e'), goal.clone())
                .limit(WEB_APP_CHAT_LIMIT),
        );
        if let Ok(id) = nostr::event::EventId::parse(goal) {
            out.push(Filter::new().id(id).kind(Kind::Custom(GOAL_KIND)));
        }
    }
    if !reaction_targets.is_empty() {
        out.push(
            Filter::new()
                .kind(Kind::Custom(REACTION_KIND))
                .custom_tags(tag('e'), reaction_targets.iter().cloned()),
        );
    }
    Ok(out)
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
}

impl ChatFeed {
    pub fn start(relays: Vec<String>, scope: Scope, viewer: Option<String>) -> Result<ChatFeed> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = channel();
        let task = rt.spawn(async move {
            if let Err(e) = follow(relays, scope, viewer, tx, None).await {
                tracing::error!("chat feed: {e:#}");
            }
        });
        Ok(ChatFeed {
            rt,
            rx,
            task: Some(task),
        })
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
    tx: Sender<RawEvent>,
    stop_after: Option<Duration>,
) -> Result<ReadReport> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let started = Instant::now();
    let client = Client::default();
    for r in &relays {
        client
            .add_relay(r.as_str())
            .await
            .map_err(|e| anyhow!("relay {r}: {e}"))?;
    }
    let mut notifications = client.notifications();
    client.connect().and_wait(Duration::from_secs(5)).await;
    let first = filters(&scope, viewer.as_deref(), &[])?;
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
    let mut message_ids: Vec<String> = Vec::new();
    let mut reaction_sub_at = 0usize;
    let mut requested_authors: BTreeSet<String> = BTreeSet::new();
    let mut pending_authors: Vec<PublicKey> = Vec::new();
    if let Ok(host) = PublicKey::parse(&scope.host) {
        requested_authors.insert(host.to_hex());
        pending_authors.push(host);
    }
    let mut idle = tokio::time::interval(PROFILE_FLUSH_EVERY);
    let deadline = stop_after.map(|d| started + d);
    loop {
        let wait = match deadline {
            Some(d) => match d.checked_duration_since(Instant::now()) {
                Some(w) => w,
                None => break,
            },
            None => Duration::from_secs(3600),
        };
        let next = tokio::select! {
            _ = idle.tick() => {
                if !pending_authors.is_empty() {
                    let batch = std::mem::take(&mut pending_authors);
                    let _ = client
                        .subscribe(Filter::new().kind(Kind::Metadata).authors(batch))
                        .await;
                }
                continue;
            }
            n = tokio::time::timeout(wait, notifications.next()) => n,
        };
        let Ok(Some(n)) = next else {
            if deadline.is_some() {
                break;
            }
            continue;
        };
        if let ClientNotification::Event {
            relay_url, event, ..
        } = n
        {
            *per_relay.entry(relay_url.to_string()).or_default() += 1;
            let e: Event = *event;
            if !seen.insert(e.id.to_hex()) {
                continue;
            }
            if e.kind.as_u16() == CHAT_KIND {
                message_ids.push(e.id.to_hex());
                if requested_authors.insert(e.pubkey.to_hex()) {
                    pending_authors.push(e.pubkey);
                }
            }
            if e.kind.as_u16() == ZAP_RECEIPT_KIND
                && let Some(sender) = crate::chat::parse_zap(&raw(&e)).and_then(|z| z.sender)
                && let Ok(pk) = PublicKey::parse(&sender)
                && requested_authors.insert(sender)
            {
                pending_authors.push(pk);
            }
            if tx.send(raw(&e)).is_err() {
                break;
            }
            if message_ids.len() >= reaction_sub_at + REACTION_RESUBSCRIBE_EVERY {
                reaction_sub_at = message_ids.len();
                let f = filters(&scope, None, &message_ids[message_ids.len().saturating_sub(WEB_APP_CHAT_LIMIT)..])?;
                if let Some(reactions) = f.last() {
                    let _ = client.subscribe(reactions.clone()).await;
                }
            }
            if pending_authors.len() >= PROFILE_BATCH {
                let batch = std::mem::take(&mut pending_authors);
                let _ = client
                    .subscribe(Filter::new().kind(Kind::Metadata).authors(batch))
                    .await;
            }
        }
    }
    client.shutdown().await;
    let report = ReadReport {
        seconds: started.elapsed().as_secs_f64(),
        relays: per_relay
            .into_iter()
            .map(|(relay, events)| RelayReport {
                connected: events > 0,
                relay,
                events,
            })
            .collect(),
        filters: described,
    };
    tracing::info!(seconds = report.seconds, events = seen.len(), "chat read finished");
    Ok(report)
}

pub async fn read_for(
    relays: Vec<String>,
    scope: Scope,
    seconds: f64,
) -> Result<(Vec<RawEvent>, ReadReport)> {
    let (tx, rx) = channel();
    let report = follow(relays, scope, None, tx, Some(Duration::from_secs_f64(seconds))).await?;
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

pub async fn publish(relays: &[String], event: &Event, wait: Duration) -> Result<Vec<PublishResult>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = Client::default();
    for r in relays {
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
    let mut out = Vec::new();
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

pub fn since_now_minus(secs: u64) -> Timestamp {
    Timestamp::from_secs(Timestamp::now().as_secs().saturating_sub(secs))
}
