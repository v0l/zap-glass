use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use nostr_sdk::prelude::*;
use nostr_sqlite::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::chat::{CHAT_KIND, REACTION_KIND, ZAP_RECEIPT_KIND};
use crate::model::{FEED_WINDOW_SECS, LIVE_EVENT_KIND};
use crate::talk::{NOTE_KIND, REPOST_KIND};

type Find = (Vec<Filter>, oneshot::Sender<Vec<Event>>);

#[derive(Clone, Debug, Default)]
pub struct EventCache(Option<Desk>);

#[derive(Clone, Debug)]
struct Desk {
    saves: UnboundedSender<Event>,
    finds: UnboundedSender<Find>,
}

impl EventCache {
    pub fn none() -> EventCache {
        EventCache::default()
    }

    pub fn open(path: &Path) -> Result<EventCache> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (saves, save_rx) = unbounded_channel();
        let (finds, find_rx) = unbounded_channel();
        let path = path.to_path_buf();
        std::thread::Builder::new()
            .name("event-cache".to_string())
            .spawn(move || rt.block_on(serve(path, save_rx, find_rx)))?;
        Ok(EventCache(Some(Desk { saves, finds })))
    }

    pub fn save(&self, event: &Event) {
        if let Some(desk) = &self.0 {
            let _ = desk.saves.send(event.clone());
        }
    }

    pub async fn find(&self, filters: Vec<Filter>) -> Vec<Event> {
        let Some(desk) = &self.0 else {
            return Vec::new();
        };
        let (tx, rx) = oneshot::channel();
        if desk.finds.send((filters, tx)).is_err() {
            return Vec::new();
        }
        rx.await.unwrap_or_default()
    }
}

const PASSING: [u16; 6] = [
    LIVE_EVENT_KIND,
    CHAT_KIND,
    ZAP_RECEIPT_KIND,
    REACTION_KIND,
    NOTE_KIND,
    REPOST_KIND,
];

async fn open(path: &Path) -> Result<NostrSqlite> {
    let db = NostrSqlite::builder().in_file(path).build().await?;
    let oldest = Timestamp::now() - FEED_WINDOW_SECS;
    db.delete(Filter::new().kinds(PASSING.map(Kind::Custom)).until(oldest))
        .await?;
    Ok(db)
}

async fn serve(
    path: PathBuf,
    mut saves: UnboundedReceiver<Event>,
    mut finds: UnboundedReceiver<Find>,
) {
    let started = Instant::now();
    let db = match open(&path).await {
        Ok(db) => db,
        Err(e) => {
            tracing::error!(path = %path.display(), error = %format!("{e:#}"), "event cache not opened");
            return;
        }
    };
    tracing::info!(
        ms = started.elapsed().as_millis() as u64,
        "event cache open"
    );
    let mut held: HashSet<EventId> = HashSet::new();
    loop {
        tokio::select! {
            biased;
            find = finds.recv() => {
                let Some((filters, reply)) = find else { break };
                let _ = reply.send(query(&db, filters).await);
            }
            save = saves.recv() => {
                let Some(event) = save else { break };
                if held.insert(event.id)
                    && let Err(e) = db.save_event(&event).await
                {
                    tracing::warn!(kind = event.kind.as_u16(), error = %e, "event not cached");
                }
            }
        }
    }
}

async fn query(db: &NostrSqlite, filters: Vec<Filter>) -> Vec<Event> {
    let started = Instant::now();
    let mut found = Vec::new();
    for filter in filters {
        match db.query(filter).await {
            Ok(events) => found.extend(events),
            Err(e) => tracing::warn!(error = %e, "event cache not read"),
        }
    }
    tracing::debug!(
        events = found.len(),
        ms = started.elapsed().as_millis() as u64,
        "event cache read"
    );
    found
}
