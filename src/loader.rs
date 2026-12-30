use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use anyhow::Result;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::browse::Social;
use crate::event_cache::EventCache;
pub use crate::hub::watch_filters;
use crate::hub::{Hub, Input};
use crate::model::{RawEvent, Stream, category};
use crate::screen::Page;

#[derive(Clone, Debug)]
pub struct Setup {
    pub relays: Vec<String>,
    pub search_relays: Vec<String>,
    pub provider_relays: Vec<String>,
    pub wait: Duration,
    pub cache: EventCache,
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
    Related,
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
            Family::Related => "related",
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
    pub quiet: BTreeSet<String>,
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
                .any(|p| !p.pending.is_empty() && p.done.is_empty() && p.quiet.is_empty())
    }

    pub fn settled(&self, need: &Need) -> bool {
        self.progress(need).is_some() && self.families.values().all(|p| p.pending.is_empty())
    }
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
        let hub = Hub::new(setup, tx.clone(), crate::wake::Outbox::new(out, hook));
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
        let _ = self.tx.send(Input::Hold(event));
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
        self.watch_until_settled(need, |_| {})
    }

    pub fn watch_until_settled(
        &mut self,
        need: &Need,
        mut each: impl FnMut(&Snapshot),
    ) -> &Snapshot {
        each(&self.latest);
        while !self.latest.settled(need) {
            match self.rx.recv() {
                Ok(s) => self.latest = s,
                Err(_) => break,
            }
            each(&self.latest);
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
