use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::Result;
use futures::StreamExt;
use nostr_sdk::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::browse::{
    CLIP_KIND, FOLLOW_LIST_KIND, PROFILE_CLIPS, SHORT_KINDS, Social, TOP_STREAMERS, VIDEO_KINDS,
    WEB_APP_VIDEO_LIMIT, ZAP_WINDOW_SECS, event_key,
};
use crate::chat_net::{profile_filter, received_zaps_filter, talk_filter, zap_receipt_filter};
use crate::fetch::{Nip11Limits, fetch_limits, live_filter, raw, search_filter};
use crate::model::{
    FEED_WINDOW_SECS, LIVE_EVENT_KIND, PROVIDER_API_TAG, PROVIDER_KIND, RECOMMENDATION_KIND,
    RawEvent, Stream, category, coordinate as stream_coordinate, streams_from,
};
use crate::screen::Page;

#[derive(Clone, Debug)]
pub struct Setup {
    pub relays: Vec<String>,
    pub search_relays: Vec<String>,
    pub provider_relays: Vec<String>,
    pub wait: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Live,
    Videos,
    Shorts,
    Topic,
    Search,
    Follows,
    People,
    Zaps,
    Ranking,
    Providers,
    Recommendations,
    Profile,
    Watch,
    Talk,
    Tallies,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Family::Live => "live",
            Family::Videos => "videos",
            Family::Shorts => "shorts",
            Family::Topic => "topic",
            Family::Search => "search",
            Family::Follows => "follows",
            Family::People => "people",
            Family::Zaps => "zaps",
            Family::Ranking => "ranking",
            Family::Providers => "providers",
            Family::Recommendations => "recommendations",
            Family::Profile => "profile",
            Family::Watch => "watch",
            Family::Talk => "talk",
            Family::Tallies => "tallies",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    Live,
    Videos,
    Shorts,
    Topic(Vec<String>),
    Category(Vec<String>),
    Search(String),
    Providers,
    Profile(String),
    Video(String),
    Short(String),
}

impl Need {
    pub fn of(page: &Page) -> Need {
        match page {
            Page::Home
            | Page::Streams
            | Page::CategoryIndex
            | Page::Account
            | Page::AccountProfile
            | Page::Live
            | Page::LiveIntro(_)
            | Page::Download
            | Page::Stream(_)
            | Page::Summary(_)
            | Page::Popout(_)
            | Page::Doc(_)
            | Page::Widgets
            | Page::Upload => Need::Live,
            Page::Providers => Need::Providers,
            Page::Profile(id) => Need::Profile(id.clone()),
            Page::Video(key) => Need::Video(key.clone()),
            Page::Short(key) => Need::Short(key.clone()),
            Page::Category(id) => match category(id) {
                Some(c) => Need::Category(c.query_tags()),
                None => Need::Live,
            },
            Page::Tag(t) => Need::Topic(vec![t.clone()]),
            Page::Search(t) => Need::Search(t.clone()),
            Page::Videos => Need::Videos,
            Page::Shorts => Need::Shorts,
            Page::NotFound => Need::Live,
        }
    }

    pub fn family(&self) -> Family {
        match self {
            Need::Live => Family::Live,
            Need::Videos => Family::Videos,
            Need::Shorts => Family::Shorts,
            Need::Topic(_) | Need::Category(_) => Family::Topic,
            Need::Search(_) => Family::Search,
            Need::Providers => Family::Providers,
            Need::Profile(_) => Family::Profile,
            Need::Video(_) | Need::Short(_) => Family::Watch,
        }
    }

    pub fn key(&self) -> String {
        match self {
            Need::Live | Need::Videos | Need::Shorts | Need::Providers => String::new(),
            Need::Topic(tags) | Need::Category(tags) => tags.join(","),
            Need::Search(t) => t.clone(),
            Need::Profile(k) | Need::Video(k) | Need::Short(k) => k.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub key: String,
    pub generation: u64,
    pub pending: BTreeSet<String>,
    pub done: BTreeSet<String>,
    pub failed: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub streams: Vec<Stream>,
    pub social: Social,
    pub families: BTreeMap<Family, Progress>,
    pub now: u64,
}

impl Snapshot {
    pub fn progress(&self, need: &Need) -> Option<&Progress> {
        self.families
            .get(&need.family())
            .filter(|p| p.key == need.key())
    }

    pub fn loading(&self, need: &Need) -> bool {
        self.progress(need).is_none_or(|p| !p.pending.is_empty())
    }

    pub fn failures(&self, need: &Need) -> Vec<(String, String)> {
        self.progress(need)
            .map(|p| p.failed.clone().into_iter().collect())
            .unwrap_or_default()
    }

    pub fn all_failed(&self, need: &Need) -> bool {
        self.progress(need)
            .is_some_and(|p| p.pending.is_empty() && p.done.is_empty() && !p.failed.is_empty())
    }

    pub fn featured_settling(&self) -> bool {
        !self.families.contains_key(&Family::Live)
            || [Family::Live, Family::Zaps]
                .iter()
                .filter_map(|f| self.families.get(f))
                .any(|p| !p.pending.is_empty())
    }

    pub fn settled(&self, need: &Need) -> bool {
        self.progress(need).is_some() && self.families.values().all(|p| p.pending.is_empty())
    }
}

#[derive(Clone, Debug)]
enum Query {
    Filters(Vec<Filter>),
    Live(Vec<Option<String>>),
    Search(String),
    People(Vec<PublicKey>),
    Zaps(Vec<String>),
    About(Vec<String>),
    History(Vec<String>),
    Ranking(Vec<String>),
}

#[derive(Clone, Debug)]
struct Ask {
    family: Family,
    generation: u64,
    query: Query,
}

#[derive(Debug)]
enum Reply {
    Event(RawEvent),
    Done,
    Failed(String),
}

#[derive(Debug)]
enum Input {
    Need(Need),
    Viewer(Option<String>),
    Reply {
        relay: String,
        family: Family,
        generation: u64,
        reply: Reply,
    },
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct Loader {
    rt: Option<tokio::runtime::Runtime>,
    tx: UnboundedSender<Input>,
    rx: Receiver<Snapshot>,
    latest: Snapshot,
    need: Option<Need>,
    viewer: Option<String>,
    wake: crate::wake::WakeSlot,
}

impl Loader {
    pub fn start(setup: Setup) -> Result<Loader> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, inputs) = unbounded_channel();
        let (out, rx) = channel();
        tracing::info!(
            relays = setup.relays.len(),
            search_relays = setup.search_relays.len(),
            wait_secs = setup.wait.as_secs(),
            "loader start"
        );
        let wake = crate::wake::WakeSlot::new();
        let hook = wake.clone();
        let hub = Hub {
            setup,
            back: tx.clone(),
            out: crate::wake::Outbox::new(out, hook),
            tasks: BTreeMap::new(),
            events: BTreeMap::new(),
            families: BTreeMap::new(),
            viewer: None,
            people: BTreeSet::new(),
            zapped: BTreeSet::new(),
            tallied: BTreeSet::new(),
            ranked: None,
            recommended: BTreeSet::new(),
            profile: None,
            watched: None,
            talked: BTreeSet::new(),
            generation: 0,
        };
        rt.spawn(hub.run(inputs));
        Ok(Loader {
            rt: Some(rt),
            tx,
            rx,
            latest: Snapshot::default(),
            need: None,
            viewer: None,
            wake,
        })
    }

    pub fn set_wake(&self, wake: crate::wake::Wake) {
        self.wake.set(wake);
    }

    pub fn need(&mut self, need: Need) {
        if self.need.as_ref() != Some(&need) {
            self.need = Some(need.clone());
            let _ = self.tx.send(Input::Need(need));
        }
    }

    pub fn set_viewer(&mut self, viewer: Option<String>) {
        if self.viewer != viewer {
            self.viewer = viewer.clone();
            let _ = self.tx.send(Input::Viewer(viewer));
        }
    }

    pub fn hold(&self, event: RawEvent) {
        let _ = self.tx.send(Input::Reply {
            relay: String::new(),
            family: Family::Follows,
            generation: 0,
            reply: Reply::Event(event),
        });
    }

    pub fn latest(&self) -> &Snapshot {
        &self.latest
    }

    pub fn poll(&mut self) -> Option<&Snapshot> {
        let newest = self.rx.try_iter().last()?;
        self.latest = newest;
        Some(&self.latest)
    }

    pub fn wait_settled(&mut self, need: &Need) -> &Snapshot {
        while !self.latest.settled(need) {
            match self.rx.recv() {
                Ok(s) => self.latest = s,
                Err(_) => break,
            }
        }
        &self.latest
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}

struct Hub {
    setup: Setup,
    back: UnboundedSender<Input>,
    out: crate::wake::Outbox<Snapshot>,
    tasks: BTreeMap<String, UnboundedSender<Ask>>,
    events: BTreeMap<String, RawEvent>,
    families: BTreeMap<Family, Progress>,
    viewer: Option<String>,
    people: BTreeSet<String>,
    zapped: BTreeSet<String>,
    tallied: BTreeSet<String>,
    ranked: Option<(Vec<String>, BTreeSet<String>)>,
    recommended: BTreeSet<String>,
    profile: Option<String>,
    watched: Option<String>,
    talked: BTreeSet<String>,
    generation: u64,
}

impl Hub {
    async fn run(mut self, mut inputs: UnboundedReceiver<Input>) {
        self.ask(Family::Live, String::new(), Query::Live(vec![None]));
        while let Some(first) = inputs.recv().await {
            self.take(first);
            while let Ok(more) = inputs.try_recv() {
                self.take(more);
            }
            let now = unix_now();
            let events: Vec<RawEvent> = self.events.values().cloned().collect();
            let streams = streams_from(&events);
            let social = Social::from_events(&events, now, self.viewer.as_deref());
            self.ask_dependents(&streams, &social);
            let snapshot = Snapshot {
                streams,
                social,
                families: self.families.clone(),
                now,
            };
            if self.out.send(snapshot).is_err() {
                break;
            }
        }
    }

    fn take(&mut self, input: Input) {
        match input {
            Input::Need(need) => {
                let family = need.family();
                let key = need.key();
                if self.families.get(&family).is_some_and(|p| p.key == key) {
                    return;
                }
                let query = match &need {
                    Need::Live => return,
                    Need::Video(key) | Need::Short(key) => {
                        let Some(query) = watch_query(key) else {
                            return;
                        };
                        self.watched = Some(key.clone());
                        if matches!(need, Need::Short(_)) {
                            self.take(Input::Need(Need::Shorts));
                        }
                        query
                    }
                    Need::Videos => video_query(VIDEO_KINDS),
                    Need::Shorts => video_query(SHORT_KINDS),
                    Need::Topic(tags) => Query::Live(tags.iter().cloned().map(Some).collect()),
                    Need::Category(tags) => {
                        self.ranked = Some((tags.clone(), BTreeSet::new()));
                        Query::History(tags.clone())
                    }
                    Need::Search(term) => Query::Search(term.clone()),
                    Need::Providers => provider_query(),
                    Need::Profile(key) => {
                        let Ok(key) = PublicKey::parse(key) else {
                            return;
                        };
                        self.profile = Some(key.to_hex());
                        profile_query(key)
                    }
                };
                self.ask(family, key, query);
            }
            Input::Viewer(viewer) => {
                self.viewer = viewer.clone();
                if let Some(pk) = viewer.as_deref().and_then(|v| PublicKey::parse(v).ok()) {
                    let filter = Filter::new()
                        .author(pk)
                        .kind(Kind::Custom(FOLLOW_LIST_KIND));
                    self.ask(Family::Follows, pk.to_hex(), Query::Filters(vec![filter]));
                }
            }
            Input::Reply {
                relay,
                family,
                generation,
                reply,
            } => {
                if let Reply::Event(e) = reply {
                    let held = self
                        .events
                        .entry(event_key(&e))
                        .or_insert_with(|| e.clone());
                    if held.created_at < e.created_at {
                        *held = e;
                    }
                    return;
                }
                let Some(p) = self
                    .families
                    .get_mut(&family)
                    .filter(|p| p.generation == generation)
                else {
                    return;
                };
                p.pending.remove(&relay);
                match reply {
                    Reply::Failed(cause) => {
                        p.done.remove(&relay);
                        p.failed.insert(relay, cause);
                    }
                    _ => {
                        p.failed.remove(&relay);
                        p.done.insert(relay);
                    }
                }
            }
        }
    }

    fn ask(&mut self, family: Family, key: String, query: Query) {
        self.generation += 1;
        let generation = self.generation;
        let relays = match family {
            Family::Search => self.setup.search_relays.clone(),
            Family::Providers | Family::Recommendations => {
                let mut all = self.setup.relays.clone();
                for relay in &self.setup.provider_relays {
                    if !all.contains(relay) {
                        all.push(relay.clone());
                    }
                }
                all
            }
            _ => self.setup.relays.clone(),
        };
        self.families.insert(
            family,
            Progress {
                key,
                generation,
                pending: relays.iter().cloned().collect(),
                ..Progress::default()
            },
        );
        for relay in relays {
            let task = self.tasks.entry(relay.clone()).or_insert_with(|| {
                let (tx, rx) = unbounded_channel();
                let link = Link {
                    url: relay,
                    wait: self.setup.wait,
                    back: self.back.clone(),
                };
                tokio::spawn(link.run(rx));
                tx
            });
            let _ = task.send(Ask {
                family,
                generation,
                query: query.clone(),
            });
        }
    }

    fn answered(&self, family: Family) -> bool {
        self.families
            .get(&family)
            .is_some_and(|p| !p.done.is_empty() || p.pending.is_empty())
    }

    fn idle(&self, family: Family) -> bool {
        self.families
            .get(&family)
            .is_none_or(|p| p.pending.is_empty())
    }

    fn ask_dependents(&mut self, streams: &[Stream], social: &Social) {
        self.ask_talk(social);
        self.ask_tallies(social);
        self.ask_people(streams, social);
        if !self.answered(Family::Live) {
            return;
        }
        if self.idle(Family::Zaps) {
            let wanted: BTreeSet<String> = streams.iter().map(stream_coordinate).collect();
            if !wanted.is_subset(&self.zapped) {
                self.zapped.extend(wanted);
                let all: Vec<String> = self.zapped.iter().cloned().collect();
                self.ask(Family::Zaps, all.len().to_string(), Query::Zaps(all));
            }
        }
        if self.idle(Family::Ranking)
            && let Some((tags, asked)) = &mut self.ranked
        {
            let wanted: BTreeSet<String> = streams
                .iter()
                .filter(|s| s.tags.iter().any(|t| tags.contains(t)))
                .map(stream_coordinate)
                .collect();
            if !wanted.is_subset(asked) {
                asked.extend(wanted);
                let all: Vec<String> = asked.iter().cloned().collect();
                self.ask(Family::Ranking, all.len().to_string(), Query::Ranking(all));
            }
        }
        if self.idle(Family::Recommendations) {
            let wanted: BTreeSet<String> = social
                .providers
                .iter()
                .map(|p| p.coordinate.clone())
                .collect();
            if !wanted.is_subset(&self.recommended) {
                self.recommended.extend(wanted);
                let all: Vec<String> = self.recommended.iter().cloned().collect();
                let filter = Filter::new()
                    .kind(Kind::Custom(RECOMMENDATION_KIND))
                    .custom_tags(SingleLetterTag::from_char('a').unwrap(), all.clone());
                self.ask(
                    Family::Recommendations,
                    all.len().to_string(),
                    Query::Filters(vec![filter]),
                );
            }
        }
    }

    fn ask_talk(&mut self, social: &Social) {
        let Some(video) = self
            .watched
            .as_ref()
            .and_then(|key| social.videos.iter().find(|v| &v.key == key))
        else {
            return;
        };
        let names = video.names();
        let comments = social.talk.comments(&names);
        let wanted: BTreeSet<String> = names
            .into_iter()
            .chain(comments.iter().map(|c| c.id.as_str()))
            .map(str::to_string)
            .collect();
        if wanted == self.talked || !self.idle(Family::Talk) {
            return;
        }
        let (ids, addresses): (Vec<String>, Vec<String>) = wanted
            .iter()
            .cloned()
            .partition(|name| EventId::parse(name).is_ok());
        let mut filters = vec![talk_filter('e', ids)];
        if !addresses.is_empty() {
            filters.push(talk_filter('a', addresses));
        }
        if !video.short {
            filters.push(recent_videos(VIDEO_KINDS));
            if let Ok(author) = PublicKey::parse(&video.host) {
                filters.push(more_filter(author));
            }
        }
        let key = video.key.clone();
        self.talked = wanted;
        self.ask(Family::Talk, key, Query::Filters(filters));
    }

    fn ask_tallies(&mut self, social: &Social) {
        if !self.idle(Family::Tallies) {
            return;
        }
        let new: Vec<String> = social
            .videos
            .iter()
            .flat_map(|v| v.names())
            .filter(|name| !self.tallied.contains(*name))
            .map(str::to_string)
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect();
        if new.is_empty() {
            return;
        }
        self.tallied.extend(new.iter().cloned());
        self.ask(
            Family::Tallies,
            self.tallied.len().to_string(),
            Query::About(new),
        );
    }

    fn ask_people(&mut self, streams: &[Stream], social: &Social) {
        if !self.answered(Family::Live) && self.watched.is_none() {
            return;
        }
        if self.idle(Family::People) {
            let mut wanted: BTreeSet<String> = streams.iter().map(|s| s.host.clone()).collect();
            wanted.extend(social.videos.iter().map(|v| v.host.clone()));
            wanted.extend(social.clips.iter().map(|c| c.by.clone()));
            wanted.extend(social.talk.authors().map(str::to_string));
            for p in &social.providers {
                wanted.insert(p.pubkey.clone());
                wanted.extend(p.recommendations.iter().map(|r| r.pubkey.clone()));
            }
            if let Some((_, asked)) = &self.ranked {
                wanted.extend(
                    social
                        .zaps
                        .top_recipients(asked.iter().map(String::as_str), TOP_STREAMERS)
                        .into_iter()
                        .map(|(k, _)| k),
                );
            }
            for s in streams {
                wanted.extend(
                    social
                        .zaps
                        .rows(&stream_coordinate(s))
                        .iter()
                        .filter_map(|r| r.sender.clone()),
                );
            }
            if let Some(key) = &self.profile {
                wanted.insert(key.clone());
                wanted.extend(
                    social
                        .zaps
                        .received_by(key)
                        .iter()
                        .filter_map(|r| r.sender.clone()),
                );
            }
            wanted.retain(|k| PublicKey::parse(k).is_ok());
            if !wanted.is_subset(&self.people) {
                let new: Vec<PublicKey> = wanted
                    .difference(&self.people)
                    .filter_map(|k| PublicKey::parse(k).ok())
                    .collect();
                self.people.extend(wanted);
                self.ask(
                    Family::People,
                    self.people.len().to_string(),
                    Query::People(new),
                );
            }
        }
    }
}

fn watch_query(key: &str) -> Option<Query> {
    watch_filters(key).map(Query::Filters)
}

pub fn watch_filters(key: &str) -> Option<Vec<Filter>> {
    if let Ok(id) = EventId::parse(key) {
        return Some(vec![Filter::new().id(id)]);
    }
    let at = nostr::nips::nip01::Coordinate::parse(key).ok()?;
    Some(vec![
        Filter::new()
            .kind(at.kind)
            .author(at.public_key)
            .identifier(&at.identifier),
    ])
}

fn more_filter(author: PublicKey) -> Filter {
    Filter::new()
        .kinds(VIDEO_KINDS.map(Kind::Custom))
        .author(author)
        .limit(WEB_APP_VIDEO_LIMIT)
}

fn profile_query(key: PublicKey) -> Query {
    Query::Filters(vec![
        Filter::new()
            .kind(Kind::Custom(LIVE_EVENT_KIND))
            .author(key),
        Filter::new()
            .kind(Kind::Custom(LIVE_EVENT_KIND))
            .pubkey(key),
        received_zaps_filter(key),
        Filter::new()
            .kinds(VIDEO_KINDS.map(Kind::Custom))
            .author(key),
        profile_filter(vec![key]),
        Filter::new()
            .kind(Kind::Custom(CLIP_KIND))
            .pubkey(key)
            .limit(PROFILE_CLIPS),
    ])
}

fn provider_query() -> Query {
    Query::Filters(vec![
        Filter::new()
            .kind(Kind::Custom(PROVIDER_KIND))
            .custom_tag(
                SingleLetterTag::from_char('k').unwrap(),
                LIVE_EVENT_KIND.to_string(),
            )
            .custom_tag(SingleLetterTag::from_char('i').unwrap(), PROVIDER_API_TAG),
    ])
}

fn video_query(kinds: [u16; 2]) -> Query {
    Query::Filters(vec![recent_videos(kinds)])
}

fn recent_videos(kinds: [u16; 2]) -> Filter {
    Filter::new()
        .kinds(kinds.map(Kind::Custom))
        .limit(WEB_APP_VIDEO_LIMIT)
}

fn chunked<T: Clone>(
    items: &[T],
    limits: &Nip11Limits,
    base: &Filter,
    item_bytes: usize,
) -> Vec<Vec<T>> {
    let room = limits.max_message_length.map(|max| {
        let envelope = base.as_json().len() + r#"["REQ","",]"#.len() + u64::MAX.to_string().len();
        ((max as usize).saturating_sub(envelope) / item_bytes).max(1)
    });
    let count = limits.max_limit.map(|max| (max as usize).max(1));
    match room.into_iter().chain(count).min() {
        Some(n) => items.chunks(n).map(<[T]>::to_vec).collect(),
        None => vec![items.to_vec()],
    }
}

fn requests(query: &Query, limits: &Nip11Limits, now: u64) -> Vec<Vec<Filter>> {
    let capped = |f: Filter| match limits.max_limit {
        Some(max) => {
            let max = max as usize;
            let limit = f.limit.map_or(max, |l| l.min(max));
            f.limit(limit)
        }
        None => f,
    };
    match query {
        Query::Filters(f) => vec![f.iter().cloned().map(capped).collect()],
        Query::Live(tags) => vec![
            tags.iter()
                .map(|t| {
                    live_filter(
                        t.as_deref(),
                        None,
                        now.saturating_sub(FEED_WINDOW_SECS),
                        limits.max_limit,
                    )
                })
                .collect(),
        ],
        Query::History(tags) => vec![
            tags.iter()
                .map(|t| live_filter(Some(t), None, 0, limits.max_limit))
                .collect(),
        ],
        Query::Ranking(coordinates) => {
            let item = coordinates.iter().map(String::len).max().unwrap_or(1) + 3;
            chunked(coordinates, limits, &zap_receipt_filter([]), item)
                .into_iter()
                .map(|c| vec![capped(zap_receipt_filter(c))])
                .collect()
        }
        Query::Search(term) => vec![vec![search_filter(term)]],
        Query::People(keys) => {
            let item = keys.first().map_or(1, |k| k.to_hex().len() + 3);
            chunked(keys, limits, &profile_filter(Vec::new()), item)
                .into_iter()
                .map(|c| vec![profile_filter(c)])
                .collect()
        }
        Query::About(names) => {
            let (ids, addresses): (Vec<String>, Vec<String>) = names
                .iter()
                .cloned()
                .partition(|name| EventId::parse(name).is_ok());
            [('e', ids), ('a', addresses)]
                .into_iter()
                .filter(|(_, about)| !about.is_empty())
                .flat_map(|(letter, about)| {
                    let item = about.iter().map(String::len).max().unwrap_or(1) + 3;
                    chunked(&about, limits, &talk_filter(letter, Vec::new()), item)
                        .into_iter()
                        .map(move |c| vec![capped(talk_filter(letter, c))])
                })
                .collect()
        }
        Query::Zaps(coordinates) => {
            let item = coordinates.iter().map(String::len).max().unwrap_or(1) + 3;
            let since = Timestamp::from_secs(now.saturating_sub(ZAP_WINDOW_SECS));
            let base = zap_receipt_filter([]).since(since);
            chunked(coordinates, limits, &base, item)
                .into_iter()
                .map(|c| vec![capped(zap_receipt_filter(c).since(since))])
                .collect()
        }
    }
}

struct Sub {
    family: Family,
    generation: u64,
    started: Instant,
    first_ms: Option<u64>,
    events: usize,
    ended: bool,
    timed_out: bool,
}

struct Link {
    url: String,
    wait: Duration,
    back: UnboundedSender<Input>,
}

impl Link {
    fn reply(&self, family: Family, generation: u64, reply: Reply) {
        let _ = self.back.send(Input::Reply {
            relay: self.url.clone(),
            family,
            generation,
            reply,
        });
    }

    fn fail(&self, family: Family, generation: u64, cause: String) {
        tracing::warn!(
            relay = %self.url,
            subscription = family.name(),
            error = %cause,
            "subscription failed"
        );
        self.reply(family, generation, Reply::Failed(cause));
    }

    async fn refuse(&self, mut asks: UnboundedReceiver<Ask>, cause: String) {
        while let Some(a) = asks.recv().await {
            self.fail(a.family, a.generation, cause.clone());
        }
    }

    async fn run(self, mut asks: UnboundedReceiver<Ask>) {
        let (url, wait) = (self.url.clone(), self.wait);
        let limits = tokio::task::spawn_blocking(move || fetch_limits(&url, wait))
            .await
            .unwrap_or_default();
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
        let mut down = None;
        match relay.try_connect().timeout(self.wait).await {
            Ok(()) => tracing::info!(
                relay = %self.url,
                ms = started.elapsed().as_millis() as u64,
                "relay connected"
            ),
            Err(e) => {
                tracing::warn!(relay = %self.url, error = %e, "relay not connected");
                down = Some(format!("{e}"));
                relay.connect();
            }
        }
        let mut subs: BTreeMap<SubscriptionId, Sub> = BTreeMap::new();
        loop {
            let deadline = subs
                .values()
                .filter(|s| !s.ended && !s.timed_out)
                .map(|s| s.started + self.wait)
                .min();
            tokio::select! {
                ask = asks.recv() => {
                    let Some(a) = ask else { break };
                    let old: Vec<SubscriptionId> = subs
                        .iter()
                        .filter(|(_, s)| s.family == a.family && a.family != Family::People)
                        .map(|(id, _)| id.clone())
                        .collect();
                    for id in old {
                        client.unsubscribe(&id).await.ok();
                        subs.remove(&id);
                    }
                    for (i, filters) in requests(&a.query, &limits, unix_now()).into_iter().enumerate() {
                        let id = SubscriptionId::new(format!("{}-{}-{i}", a.family.name(), a.generation));
                        subs.insert(id.clone(), Sub {
                            family: a.family,
                            generation: a.generation,
                            started: Instant::now(),
                            first_ms: None,
                            events: 0,
                            ended: false,
                            timed_out: false,
                        });
                        let target = ReqTarget::single(self.url.as_str(), filters);
                        if let Err(e) = client.subscribe(target).with_id(id).await {
                            self.fail(a.family, a.generation, format!("{e}"));
                        }
                    }
                    if let Some(cause) = &down
                        && !relay.status().is_connected()
                    {
                        for s in subs.values_mut().filter(|s| s.generation == a.generation) {
                            s.timed_out = true;
                        }
                        self.fail(a.family, a.generation, cause.clone());
                    }
                }
                note = notes.next() => {
                    let Some(note) = note else { break };
                    let ClientNotification::Message { message, .. } = note else { continue };
                    if let Some(id) = self.message(*message, &mut subs) {
                        client.unsubscribe(&id).await.ok();
                    }
                }
                _ = sleep_until(deadline) => {
                    let now = Instant::now();
                    for s in subs.values_mut() {
                        if !s.ended && !s.timed_out && s.started + self.wait <= now {
                            s.timed_out = true;
                            let cause = down.clone().filter(|_| !relay.status().is_connected()).unwrap_or_else(|| {
                                format!(
                                    "no end of stored events within {} s, {} read",
                                    self.wait.as_secs(),
                                    s.events
                                )
                            });
                            self.fail(s.family, s.generation, cause);
                        }
                    }
                }
            }
        }
        client.shutdown().await;
    }

    fn message(
        &self,
        message: RelayMessage<'_>,
        subs: &mut BTreeMap<SubscriptionId, Sub>,
    ) -> Option<SubscriptionId> {
        match message {
            RelayMessage::Event {
                subscription_id,
                event,
            } => {
                let s = subs.get_mut(subscription_id.as_ref())?;
                s.events += 1;
                s.first_ms
                    .get_or_insert(s.started.elapsed().as_millis() as u64);
                self.reply(s.family, s.generation, Reply::Event(raw(&event)));
            }
            RelayMessage::EndOfStoredEvents(id) => {
                let s = subs.get_mut(id.as_ref())?;
                if s.ended {
                    return None;
                }
                s.ended = true;
                tracing::info!(
                    relay = %self.url,
                    subscription = s.family.name(),
                    events = s.events,
                    first_event_ms = s.first_ms,
                    stored_end_ms = s.started.elapsed().as_millis() as u64,
                    "subscription stored events read"
                );
                let (family, generation) = (s.family, s.generation);
                if subs.values().all(|o| o.generation != generation || o.ended) {
                    self.reply(family, generation, Reply::Done);
                }
                if family == Family::People {
                    return Some(id.into_owned());
                }
            }
            RelayMessage::Closed {
                subscription_id,
                message,
            } => {
                if let Some(s) = subs.get_mut(subscription_id.as_ref()) {
                    s.ended = true;
                    self.fail(s.family, s.generation, format!("closed: {message}"));
                }
            }
            _ => {}
        }
        None
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d.into()).await,
        None => std::future::pending().await,
    }
}
