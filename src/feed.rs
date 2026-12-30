use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use nostr_sdk::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::event_cache::EventCache;
use crate::fetch::{Nip11Limits, fetch_limits, known_limits};

pub const FROM_CACHE: &str = "";

pub type Plan = Arc<dyn Fn(&[String], &Nip11Limits) -> Vec<Vec<Filter>> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    Replaces,
    Adds,
    AddsAndFollows,
}

#[derive(Clone)]
pub struct Ask {
    pub slot: String,
    pub generation: u64,
    pub items: Vec<String>,
    pub plan: Plan,
    pub growth: Growth,
}

#[derive(Clone, Debug)]
pub enum Word {
    Event(Box<Event>),
    Lull,
    Stored,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct News {
    pub relay: String,
    pub slot: String,
    pub generation: u64,
    pub word: Word,
}

type Tell = Arc<dyn Fn(News) + Send + Sync>;

pub struct Feed {
    wait: Duration,
    cache: EventCache,
    tell: Tell,
    links: BTreeMap<String, UnboundedSender<Ask>>,
}

pub fn fixed(filters: Vec<Filter>) -> Plan {
    Arc::new(move |_, limits| vec![filters.iter().cloned().map(|f| capped(f, limits)).collect()])
}

pub fn each(filters: Vec<Filter>) -> Plan {
    Arc::new(move |_, limits| {
        filters
            .iter()
            .cloned()
            .map(|f| vec![capped(f, limits)])
            .collect()
    })
}

pub fn capped(filter: Filter, limits: &Nip11Limits) -> Filter {
    match limits.max_limit {
        Some(max) => {
            let max = max as usize;
            let limit = filter.limit.map_or(max, |l| l.min(max));
            filter.limit(limit)
        }
        None => filter,
    }
}

pub fn chunked(
    items: &[String],
    limits: &Nip11Limits,
    build: impl Fn(Vec<String>) -> Filter,
) -> Vec<Vec<Filter>> {
    if items.is_empty() {
        return Vec::new();
    }
    let quoted = items.iter().map(String::len).max().unwrap_or(1) + r#"""","#.len();
    let room = limits.max_message_length.map(|max| {
        let envelope =
            build(Vec::new()).as_json().len() + r#"["REQ","",]"#.len() + u64::MAX.to_string().len();
        ((max as usize).saturating_sub(envelope) / quoted).max(1)
    });
    let count = limits.max_limit.map(|max| (max as usize).max(1));
    let size = room.into_iter().chain(count).min().unwrap_or(items.len());
    items
        .chunks(size)
        .map(|c| vec![build(c.to_vec())])
        .collect()
}

impl Feed {
    pub fn new(
        wait: Duration,
        cache: EventCache,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> Feed {
        Feed {
            wait,
            cache,
            tell: Arc::new(tell),
            links: BTreeMap::new(),
        }
    }

    pub fn ask(&mut self, relays: &[String], ask: Ask) {
        self.recall(ask.clone());
        for relay in relays {
            self.send(relay, ask.clone());
        }
    }

    fn send(&mut self, relay: &str, ask: Ask) {
        let link = self.links.entry(relay.to_string()).or_insert_with(|| {
            let (tx, rx) = unbounded_channel();
            let link = Link {
                url: relay.to_string(),
                wait: self.wait,
                cache: self.cache.clone(),
                tell: self.tell.clone(),
                limits: known_limits(relay),
                latency: Duration::ZERO,
                refused_at: None,
                down: None,
                waves: BTreeMap::new(),
                queued: BTreeMap::new(),
                last_sent: BTreeMap::new(),
                followed: BTreeMap::new(),
                counter: 0,
            };
            tokio::spawn(link.run(rx));
            tx
        });
        let _ = link.send(ask);
    }

    fn recall(&self, ask: Ask) {
        let (cache, tell) = (self.cache.clone(), self.tell.clone());
        tokio::spawn(async move {
            let say = |word| {
                tell(News {
                    relay: FROM_CACHE.to_string(),
                    slot: ask.slot.clone(),
                    generation: ask.generation,
                    word,
                })
            };
            let filters = (ask.plan)(&ask.items, &Nip11Limits::default());
            for event in cache.find(filters.concat()).await {
                say(Word::Event(Box::new(event)));
            }
            say(Word::Stored);
        });
    }
}

struct Wave {
    slot: String,
    generations: Vec<u64>,
    items: Vec<String>,
    plan: Plan,
    growth: Growth,
    sent: Vec<Vec<Filter>>,
    open: BTreeSet<SubscriptionId>,
    ids: Vec<SubscriptionId>,
    started: Instant,
    since: Timestamp,
    first_ms: Option<u64>,
    last: Option<Instant>,
    events: usize,
    told: bool,
    over: bool,
}

struct Queued {
    generations: Vec<u64>,
    items: Vec<String>,
    plan: Plan,
    growth: Growth,
}

struct Followed {
    items: BTreeSet<String>,
    ids: Vec<SubscriptionId>,
}

struct Link {
    url: String,
    wait: Duration,
    cache: EventCache,
    tell: Tell,
    limits: Option<Nip11Limits>,
    latency: Duration,
    refused_at: Option<usize>,
    down: Option<String>,
    waves: BTreeMap<u64, Wave>,
    queued: BTreeMap<String, Queued>,
    last_sent: BTreeMap<String, Instant>,
    followed: BTreeMap<String, Followed>,
    counter: u64,
}

impl Link {
    fn say(&self, slot: &str, generation: u64, word: Word) {
        (self.tell)(News {
            relay: self.url.clone(),
            slot: slot.to_string(),
            generation,
            word,
        });
    }

    fn fail(&self, slot: &str, generations: &[u64], cause: &str) {
        tracing::warn!(relay = %self.url, subscription = slot, error = cause, "subscription failed");
        for g in generations {
            self.say(slot, *g, Word::Failed(cause.to_string()));
        }
    }

    async fn refuse(&self, mut asks: UnboundedReceiver<Ask>, cause: String) {
        while let Some(a) = asks.recv().await {
            self.fail(&a.slot, &[a.generation], &cause);
        }
    }

    fn told_limits(&self) -> Nip11Limits {
        self.limits.clone().unwrap_or_default()
    }

    async fn run(mut self, mut asks: UnboundedReceiver<Ask>) {
        let (limits_tx, mut limits_rx) = tokio::sync::oneshot::channel();
        let mut limits_due = self.limits.is_none();
        if limits_due {
            let (url, wait) = (self.url.clone(), self.wait);
            std::thread::spawn(move || {
                let _ = limits_tx.send(fetch_limits(&url, wait));
            });
        }
        let client = Client::default();
        if let Err(e) = client.add_relay(self.url.as_str()).await {
            return self.refuse(asks, format!("{e}")).await;
        }
        let relay = match client.relay(self.url.as_str()).await {
            Ok(Some(r)) => r,
            Ok(None) => return self.refuse(asks, "relay not in the pool".into()).await,
            Err(e) => return self.refuse(asks, format!("{e}")).await,
        };
        let mut notes = client.notifications();
        let started = Instant::now();
        match relay.try_connect().timeout(self.wait).await {
            Ok(()) => {
                self.latency = started.elapsed();
                tracing::info!(
                    relay = %self.url,
                    ms = self.latency.as_millis() as u64,
                    "relay connected"
                );
            }
            Err(e) => {
                tracing::warn!(relay = %self.url, error = %e, "relay not connected");
                self.down = Some(format!("{e}"));
                relay.connect();
            }
        }
        loop {
            if relay.status().is_connected() {
                self.down = None;
            }
            self.flush(&client).await;
            let deadline = self.deadline();
            tokio::select! {
                ask = asks.recv() => {
                    let Some(ask) = ask else { break };
                    self.accept(ask, &client).await;
                    while let Ok(more) = asks.try_recv() {
                        self.accept(more, &client).await;
                    }
                }
                got = &mut limits_rx, if limits_due => {
                    limits_due = false;
                    self.limits = Some(got.unwrap_or_default());
                    self.replan(&client).await;
                }
                note = notes.next() => {
                    let Some(note) = note else { break };
                    if let ClientNotification::Message { message, .. } = note {
                        self.message(*message, &client).await;
                    }
                }
                _ = sleep_until(deadline) => {
                    self.lull();
                    self.expire();
                }
            }
        }
        client.shutdown().await;
    }

    fn growing(&self) -> impl Iterator<Item = &Wave> {
        self.waves
            .values()
            .filter(|w| !w.over && w.growth != Growth::Replaces)
    }

    fn open_count(&self) -> usize {
        let open: usize = self
            .waves
            .values()
            .map(|w| w.open.len().max(w.ids.len()))
            .sum();
        let following: usize = self.followed.values().map(|f| f.ids.len()).sum();
        open + following
    }

    fn room(&self) -> bool {
        if self.down.is_some() || self.growing().next().is_none() {
            return true;
        }
        let told = self.told_limits().max_subscriptions.map(|max| max as usize);
        let most = told.into_iter().chain(self.refused_at).min();
        most.is_none_or(|max| self.open_count() < max)
    }

    fn due(&self, slot: &str, now: Instant) -> Option<Instant> {
        let at = self
            .last_sent
            .get(slot)
            .map_or(now, |last| *last + self.latency);
        self.room().then_some(at)
    }

    fn deadline(&self) -> Option<Instant> {
        let expiring = self
            .waves
            .values()
            .filter(|w| !w.told && !w.over)
            .map(|w| w.started + self.wait);
        let now = Instant::now();
        let waiting = self.queued.keys().filter_map(|slot| self.due(slot, now));
        let quiet = self
            .waves
            .values()
            .filter(|w| !w.told)
            .filter_map(|w| w.last)
            .map(|last| last + self.latency);
        expiring.chain(waiting).chain(quiet).min()
    }

    fn lull(&mut self) {
        let now = Instant::now();
        let latency = self.latency;
        let mut quiet = Vec::new();
        for w in self.waves.values_mut().filter(|w| !w.told) {
            if w.last.is_some_and(|last| last + latency <= now) {
                w.last = None;
                quiet.extend(w.generations.iter().map(|g| (w.slot.clone(), *g)));
            }
        }
        for (slot, generation) in quiet {
            self.say(&slot, generation, Word::Lull);
        }
    }

    async fn accept(&mut self, ask: Ask, client: &Client) {
        if ask.growth == Growth::Replaces {
            let old: Vec<u64> = self
                .waves
                .iter()
                .filter(|(_, w)| w.slot == ask.slot)
                .map(|(n, _)| *n)
                .collect();
            for n in old {
                self.drop_wave(n, client).await;
            }
            self.queued.remove(&ask.slot);
            if let Some(f) = self.followed.remove(&ask.slot) {
                Self::unsubscribe(&f.ids, client).await;
            }
            self.open(
                ask.slot,
                Queued {
                    generations: vec![ask.generation],
                    items: ask.items,
                    plan: ask.plan,
                    growth: ask.growth,
                },
                client,
            )
            .await;
            return;
        }
        self.queue(
            ask.slot,
            Queued {
                generations: vec![ask.generation],
                items: ask.items,
                plan: ask.plan,
                growth: ask.growth,
            },
        );
    }

    fn queue(&mut self, slot: String, more: Queued) {
        match self.queued.get_mut(&slot) {
            Some(q) => {
                q.generations.extend(more.generations);
                q.items.extend(more.items);
                q.plan = more.plan;
            }
            None => {
                self.queued.insert(slot, more);
            }
        }
    }

    async fn make_room(&mut self, client: &Client) {
        while !self.queued.is_empty() && !self.room() {
            let overdue = self
                .waves
                .iter()
                .find(|(_, w)| w.told && !w.over && w.growth != Growth::Replaces)
                .map(|(n, _)| *n);
            let Some(n) = overdue else { break };
            self.close(n, client).await;
        }
    }

    async fn flush(&mut self, client: &Client) {
        self.make_room(client).await;
        let now = Instant::now();
        let slots: Vec<String> = self.queued.keys().cloned().collect();
        for slot in slots {
            if self.due(&slot, now).is_some_and(|at| at <= now)
                && let Some(q) = self.queued.remove(&slot)
            {
                self.last_sent.insert(slot.clone(), now);
                self.open(slot, q, client).await;
            }
        }
    }

    async fn open(&mut self, slot: String, q: Queued, client: &Client) {
        self.counter += 1;
        let n = self.counter;
        self.waves.insert(
            n,
            Wave {
                slot,
                generations: q.generations,
                items: q.items,
                plan: q.plan,
                growth: q.growth,
                sent: Vec::new(),
                open: BTreeSet::new(),
                ids: Vec::new(),
                started: Instant::now(),
                since: Timestamp::now(),
                first_ms: None,
                last: None,
                events: 0,
                told: false,
                over: false,
            },
        );
        self.request(n, client).await;
        if let Some(cause) = self.down.clone()
            && let Some(w) = self.waves.get_mut(&n)
        {
            w.told = true;
            let (slot, generations) = (w.slot.clone(), w.generations.clone());
            self.fail(&slot, &generations, &cause);
        }
    }

    async fn request(&mut self, n: u64, client: &Client) {
        let limits = self.told_limits();
        let Some(w) = self.waves.get_mut(&n) else {
            return;
        };
        w.sent = (w.plan)(&w.items, &limits);
        if w.sent.is_empty() {
            if let Some(w) = self.waves.remove(&n) {
                for g in w.generations {
                    self.say(&w.slot, g, Word::Stored);
                }
            }
            return;
        }
        let mut refused = None;
        for filters in w.sent.clone() {
            self.counter += 1;
            let id = SubscriptionId::new(format!("{}-{}", w.slot, self.counter));
            let target = ReqTarget::single(self.url.as_str(), filters);
            match client.subscribe(target).with_id(id.clone()).await {
                Ok(_) => {
                    w.open.insert(id.clone());
                    w.ids.push(id);
                }
                Err(e) => refused = Some(format!("{e}")),
            }
        }
        if let Some(cause) = refused {
            w.told = true;
            let (slot, generations) = (w.slot.clone(), w.generations.clone());
            let nothing_sent = w.ids.is_empty();
            self.fail(&slot, &generations, &cause);
            if nothing_sent {
                self.waves.remove(&n);
            }
        }
    }

    async fn unsubscribe(ids: &[SubscriptionId], client: &Client) {
        for id in ids {
            client.unsubscribe(id).await.ok();
        }
    }

    async fn drop_wave(&mut self, n: u64, client: &Client) {
        if let Some(w) = self.waves.remove(&n) {
            Self::unsubscribe(&w.ids, client).await;
        }
    }

    async fn replan(&mut self, client: &Client) {
        let limits = self.told_limits();
        let all: Vec<u64> = self.waves.keys().copied().collect();
        for n in all {
            let Some(w) = self.waves.get_mut(&n) else {
                continue;
            };
            if (w.plan)(&w.items, &limits) == w.sent {
                if w.over {
                    self.waves.remove(&n);
                }
                continue;
            }
            let old = std::mem::take(&mut w.ids);
            w.open.clear();
            w.over = false;
            w.started = Instant::now();
            Self::unsubscribe(&old, client).await;
            self.request(n, client).await;
        }
    }

    async fn close(&mut self, n: u64, client: &Client) {
        let Some(w) = self.waves.get_mut(&n) else {
            return;
        };
        if w.growth == Growth::Replaces {
            return;
        }
        w.over = true;
        w.open.clear();
        let ids = std::mem::take(&mut w.ids);
        let follow = (w.growth == Growth::AddsAndFollows)
            .then(|| (w.slot.clone(), w.items.clone(), w.plan.clone(), w.since));
        if self.limits.is_some() {
            self.waves.remove(&n);
        }
        if let Some((slot, items, plan, since)) = follow {
            self.follow(slot, items, plan, since, client).await;
        }
        Self::unsubscribe(&ids, client).await;
    }

    async fn follow(
        &mut self,
        slot: String,
        items: Vec<String>,
        plan: Plan,
        since: Timestamp,
        client: &Client,
    ) {
        let (mut all, old) = self
            .followed
            .remove(&slot)
            .map_or_else(Default::default, |f| (f.items, f.ids));
        all.extend(items);
        let listed: Vec<String> = all.iter().cloned().collect();
        let mut ids = Vec::new();
        for filters in plan(&listed, &self.told_limits()) {
            self.counter += 1;
            let id = SubscriptionId::new(format!("{slot}-{}", self.counter));
            let filters: Vec<Filter> = filters
                .into_iter()
                .map(|f| f.remove_limit().since(since))
                .collect();
            let target = ReqTarget::single(self.url.as_str(), filters);
            match client.subscribe(target).with_id(id.clone()).await {
                Ok(_) => ids.push(id),
                Err(e) => tracing::warn!(relay = %self.url, slot, error = %e, "follow failed"),
            }
        }
        Self::unsubscribe(&old, client).await;
        self.followed.insert(slot, Followed { items: all, ids });
    }

    fn wave_of(&self, id: &SubscriptionId) -> Option<u64> {
        self.waves
            .iter()
            .find(|(_, w)| w.ids.contains(id))
            .map(|(n, _)| *n)
    }

    async fn message(&mut self, message: RelayMessage<'_>, client: &Client) {
        match message {
            RelayMessage::Event {
                subscription_id,
                event,
            } => {
                let event = event.into_owned();
                self.cache.save(&event);
                let word = Word::Event(Box::new(event));
                if let Some(w) = self
                    .waves
                    .values_mut()
                    .find(|w| w.ids.contains(subscription_id.as_ref()))
                {
                    w.events += 1;
                    w.last = Some(Instant::now());
                    if w.first_ms.is_none() {
                        w.first_ms = Some(w.started.elapsed().as_millis() as u64);
                        self.latency = w.started.elapsed();
                    }
                    let (slot, generation) = (w.slot.clone(), w.generations.last().copied());
                    self.say(&slot, generation.unwrap_or_default(), word);
                } else if let Some(slot) = self
                    .followed
                    .iter()
                    .find(|(_, f)| f.ids.contains(subscription_id.as_ref()))
                    .map(|(slot, _)| slot.clone())
                {
                    self.say(&slot, 0, word);
                }
            }
            RelayMessage::EndOfStoredEvents(id) => {
                let Some(n) = self.wave_of(id.as_ref()) else {
                    return;
                };
                let Some(w) = self.waves.get_mut(&n) else {
                    return;
                };
                if !w.open.remove(id.as_ref()) || !w.open.is_empty() {
                    return;
                }
                w.told = true;
                if w.events == 0 {
                    self.latency = w.started.elapsed();
                }
                tracing::info!(
                    relay = %self.url,
                    subscription = %w.slot,
                    events = w.events,
                    first_event_ms = w.first_ms,
                    stored_end_ms = w.started.elapsed().as_millis() as u64,
                    "subscription stored events read"
                );
                let (slot, generations) = (w.slot.clone(), w.generations.clone());
                for g in generations {
                    self.say(&slot, g, Word::Stored);
                }
                self.close(n, client).await;
            }
            RelayMessage::Closed {
                subscription_id,
                message,
            } => {
                let Some(n) = self.wave_of(subscription_id.as_ref()) else {
                    return;
                };
                let crowded = self.growing().count() > 1;
                let Some(w) = self.waves.get_mut(&n) else {
                    return;
                };
                if w.growth != Growth::Replaces && crowded {
                    let again = Queued {
                        generations: w.generations.clone(),
                        items: w.items.clone(),
                        plan: w.plan.clone(),
                        growth: w.growth,
                    };
                    let slot = w.slot.clone();
                    self.drop_wave(n, client).await;
                    self.refused_at = Some(self.open_count());
                    self.last_sent.insert(slot.clone(), Instant::now());
                    self.queue(slot, again);
                    return;
                }
                w.open.remove(subscription_id.as_ref());
                w.told = true;
                let (slot, generations) = (w.slot.clone(), w.generations.clone());
                let finished = w.open.is_empty();
                self.fail(&slot, &generations, &format!("closed: {message}"));
                if finished {
                    self.close(n, client).await;
                }
            }
            _ => {}
        }
    }

    fn expire(&mut self) {
        let now = Instant::now();
        let late: Vec<u64> = self
            .waves
            .iter()
            .filter(|(_, w)| !w.told && !w.over && w.started + self.wait <= now)
            .map(|(n, _)| *n)
            .collect();
        for n in late {
            let Some(w) = self.waves.get_mut(&n) else {
                continue;
            };
            w.told = true;
            let cause = self.down.clone().unwrap_or_else(|| {
                format!(
                    "no end of stored events within {} s, {} read",
                    self.wait.as_secs(),
                    w.events
                )
            });
            let (slot, generations) = (w.slot.clone(), w.generations.clone());
            self.fail(&slot, &generations, &cause);
        }
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d.into()).await,
        None => std::future::pending().await,
    }
}

const READ: &str = "read";

#[derive(Debug, Default)]
pub struct Answer {
    pub events: Vec<Event>,
    pub answered: bool,
    pub failed: BTreeMap<String, String>,
}

pub struct Reading {
    feed: Feed,
    filters: Vec<Filter>,
    rx: UnboundedReceiver<News>,
    waiting: BTreeSet<String>,
    seen: BTreeSet<EventId>,
    newest: BTreeMap<String, Timestamp>,
    answered: bool,
    failed: BTreeMap<String, String>,
}

pub fn read(
    relays: &[String],
    filters: Vec<Filter>,
    wait: Duration,
    cache: &EventCache,
) -> Reading {
    let (tx, rx) = unbounded_channel();
    let mut feed = Feed::new(wait, cache.clone(), move |news| {
        let _ = tx.send(news);
    });
    feed.ask(relays, Reading::ask(&filters));
    let mut waiting: BTreeSet<String> = relays.iter().cloned().collect();
    waiting.insert(FROM_CACHE.to_string());
    Reading {
        feed,
        filters,
        rx,
        waiting,
        seen: BTreeSet::new(),
        newest: BTreeMap::new(),
        answered: false,
        failed: BTreeMap::new(),
    }
}

impl Reading {
    fn ask(filters: &[Filter]) -> Ask {
        Ask {
            slot: READ.to_string(),
            generation: 0,
            items: Vec::new(),
            plan: fixed(filters.to_vec()),
            growth: Growth::Replaces,
        }
    }

    pub fn also(&mut self, relay: &str) {
        if !self.feed.links.contains_key(relay) {
            self.waiting.insert(relay.to_string());
            let ask = Reading::ask(&self.filters);
            self.feed.send(relay, ask);
        }
    }

    pub async fn next(&mut self) -> Option<Event> {
        while !self.waiting.is_empty() {
            let news = self.rx.recv().await?;
            match news.word {
                Word::Event(e) => {
                    self.answered |= news.relay != FROM_CACHE;
                    if self.seen.insert(e.id) {
                        return Some(*e);
                    }
                }
                Word::Lull => {}
                Word::Stored => {
                    self.answered |= news.relay != FROM_CACHE;
                    self.waiting.remove(&news.relay);
                }
                Word::Failed(cause) => {
                    self.waiting.remove(&news.relay);
                    self.failed.insert(news.relay, cause);
                }
            }
        }
        None
    }

    pub async fn newer(&mut self) -> Option<Event> {
        loop {
            let e = self.next().await?;
            let key = crate::browse::event_key(&crate::fetch::raw(&e));
            if self.newest.get(&key).is_none_or(|at| *at < e.created_at) {
                self.newest.insert(key, e.created_at);
                return Some(e);
            }
        }
    }

    pub fn answered(&self) -> bool {
        self.answered
    }

    pub fn failure(&self, relay: &str) -> Option<String> {
        self.failed.get(relay).cloned()
    }

    pub async fn until_every_relay_ends(mut self) -> Answer {
        let mut events = Vec::new();
        while let Some(e) = self.next().await {
            events.push(e);
        }
        Answer {
            events,
            answered: self.answered,
            failed: self.failed,
        }
    }
}
