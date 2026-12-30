use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use nostr_sdk::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::browse::{
    CLIP_KIND, FOLLOW_LIST_KIND, PROFILE_CLIPS, SHORT_KINDS, Social, TOP_STREAMERS, VIDEO_KINDS,
    WEB_APP_VIDEO_LIMIT, ZAP_WINDOW_SECS, event_key,
};
use crate::chat_net::{profile_filter, received_zaps_filter, talk_filter, zap_receipt_filter};
use crate::feed::{Ask, FROM_CACHE, Feed, Growth, News, Plan, Word, capped, chunked, fixed};
use crate::fetch::{live_filter, raw, search_filter};
use crate::loader::{Family, Need, Progress, Setup, Snapshot, unix_now};
use crate::model::{
    FEED_WINDOW_SECS, LIVE_EVENT_KIND, PROVIDER_API_TAG, PROVIDER_KIND, RECOMMENDATION_KIND,
    RawEvent, Stream, coordinate as stream_coordinate, streams_from,
};

pub(crate) enum Input {
    Need(Need),
    Viewer(Option<String>),
    Hold(RawEvent),
    News(News),
}

pub(crate) struct Hub {
    setup: Setup,
    feed: Feed,
    out: crate::wake::Outbox<Snapshot>,
    events: BTreeMap<String, RawEvent>,
    families: BTreeMap<Family, Progress>,
    asks: BTreeMap<u64, Family>,
    waiting: BTreeMap<(Family, String), BTreeSet<u64>>,
    viewer: Option<String>,
    people: BTreeSet<String>,
    zapped: BTreeSet<String>,
    tallied: BTreeSet<String>,
    ranked: Option<(Vec<String>, BTreeSet<String>)>,
    recommended: BTreeSet<String>,
    profile: Option<String>,
    watched: Option<String>,
    talked: BTreeSet<String>,
    related: Option<String>,
    generation: u64,
}

impl Hub {
    pub(crate) fn new(
        setup: Setup,
        back: UnboundedSender<Input>,
        out: crate::wake::Outbox<Snapshot>,
    ) -> Hub {
        let feed = Feed::new(setup.wait, setup.cache.clone(), move |news| {
            let _ = back.send(Input::News(news));
        });
        Hub {
            setup,
            feed,
            out,
            events: BTreeMap::new(),
            families: BTreeMap::new(),
            asks: BTreeMap::new(),
            waiting: BTreeMap::new(),
            viewer: None,
            people: BTreeSet::new(),
            zapped: BTreeSet::new(),
            tallied: BTreeSet::new(),
            ranked: None,
            recommended: BTreeSet::new(),
            profile: None,
            watched: None,
            talked: BTreeSet::new(),
            related: None,
            generation: 0,
        }
    }

    pub(crate) async fn run(mut self, mut inputs: UnboundedReceiver<Input>) {
        self.open(Family::Live, String::new(), live_plan(vec![None]));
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
            Input::Need(need) => self.need(need),
            Input::Viewer(viewer) => {
                self.viewer = viewer.clone();
                if let Some(pk) = viewer.as_deref().and_then(|v| PublicKey::parse(v).ok()) {
                    let filter = Filter::new()
                        .author(pk)
                        .kind(Kind::Custom(FOLLOW_LIST_KIND));
                    self.open(Family::Follows, pk.to_hex(), fixed(vec![filter]));
                }
            }
            Input::Hold(event) => self.keep(event),
            Input::News(news) => self.hear(news),
        }
    }

    fn need(&mut self, need: Need) {
        let family = need.family();
        let key = need.key();
        if self.families.get(&family).is_some_and(|p| p.key == key) {
            return;
        }
        let plan = match &need {
            Need::Live => return,
            Need::Video(key) | Need::Short(key) => {
                let Some(filters) = watch_filters(key) else {
                    return;
                };
                self.watched = Some(key.clone());
                self.talked = [key.clone()].into();
                self.ask(
                    Family::Talk,
                    key.clone(),
                    vec![key.clone()],
                    about_plan(),
                    Growth::Replaces,
                );
                if matches!(need, Need::Short(_)) {
                    self.need(Need::Shorts);
                } else {
                    let recent = fixed(vec![recent_videos(VIDEO_KINDS)]);
                    self.open(Family::Related, key.clone(), recent);
                }
                fixed(filters)
            }
            Need::Videos => fixed(vec![recent_videos(VIDEO_KINDS)]),
            Need::Shorts => fixed(vec![recent_videos(SHORT_KINDS)]),
            Need::Topic(tags) => live_plan(tags.iter().cloned().map(Some).collect()),
            Need::Category(tags) => {
                self.ranked = Some((tags.clone(), BTreeSet::new()));
                history_plan(tags.clone())
            }
            Need::Search(term) => fixed(vec![search_filter(term)]),
            Need::Providers => provider_plan(),
            Need::Profile(key) => {
                let Ok(key) = PublicKey::parse(key) else {
                    return;
                };
                self.profile = Some(key.to_hex());
                profile_plan(key)
            }
        };
        self.open(family, key, plan);
    }

    fn keep(&mut self, event: RawEvent) {
        let held = self
            .events
            .entry(event_key(&event))
            .or_insert_with(|| event.clone());
        if held.created_at < event.created_at {
            *held = event;
        }
    }

    fn hear(&mut self, news: News) {
        if let Word::Event(e) = &news.word {
            return self.keep(raw(e));
        }
        if news.relay == FROM_CACHE {
            return;
        }
        let Some(&family) = self.asks.get(&news.generation) else {
            return;
        };
        let Some(p) = self.families.get_mut(&family) else {
            return;
        };
        if matches!(news.word, Word::Lull) {
            p.quiet.insert(news.relay);
            return;
        }
        let waiting = self
            .waiting
            .entry((family, news.relay.clone()))
            .or_default();
        waiting.remove(&news.generation);
        if waiting.is_empty() {
            p.pending.remove(&news.relay);
        }
        match news.word {
            Word::Failed(cause) => {
                p.done.remove(&news.relay);
                p.failed.insert(news.relay, cause);
            }
            _ => {
                p.failed.remove(&news.relay);
                p.done.insert(news.relay);
            }
        }
    }

    fn open(&mut self, family: Family, key: String, plan: Plan) {
        self.ask(family, key, Vec::new(), plan, Growth::Replaces);
    }

    fn ask(&mut self, family: Family, key: String, items: Vec<String>, plan: Plan, growth: Growth) {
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
        if growth == Growth::Replaces {
            self.waiting.retain(|(f, _), _| *f != family);
            self.asks.retain(|_, f| *f != family);
        }
        self.asks.insert(generation, family);
        for relay in &relays {
            self.waiting
                .entry((family, relay.clone()))
                .or_default()
                .insert(generation);
        }
        let kept = match growth {
            Growth::Replaces => Progress::default(),
            _ => self.families.remove(&family).unwrap_or_default(),
        };
        self.families.insert(
            family,
            Progress {
                key,
                generation,
                pending: relays.iter().cloned().collect(),
                ..kept
            },
        );
        self.feed.ask(
            &relays,
            Ask {
                slot: family.name().to_string(),
                generation,
                items,
                plan,
                growth,
            },
        );
    }

    fn ask_dependents(&mut self, streams: &[Stream], social: &Social) {
        self.ask_talk(social);
        self.ask_tallies(social);
        self.ask_people(streams, social);
        self.ask_zaps(streams);
        self.ask_ranking(streams);
        self.ask_recommendations(social);
    }

    fn ask_zaps(&mut self, streams: &[Stream]) {
        let new = unasked(&mut self.zapped, streams.iter().map(stream_coordinate));
        if !new.is_empty() {
            let key = self.zapped.len().to_string();
            self.ask(
                Family::Zaps,
                key,
                new,
                zaps_plan(Some(ZAP_WINDOW_SECS)),
                Growth::AddsAndFollows,
            );
        }
    }

    fn ask_ranking(&mut self, streams: &[Stream]) {
        let Some((tags, asked)) = &mut self.ranked else {
            return;
        };
        let wanted = streams
            .iter()
            .filter(|s| s.tags.iter().any(|t| tags.contains(t)))
            .map(stream_coordinate);
        let new = unasked(asked, wanted);
        if !new.is_empty() {
            let key = asked.len().to_string();
            self.ask(Family::Ranking, key, new, zaps_plan(None), Growth::Adds);
        }
    }

    fn ask_recommendations(&mut self, social: &Social) {
        let wanted = social.providers.iter().map(|p| p.coordinate.clone());
        let new = unasked(&mut self.recommended, wanted);
        if !new.is_empty() {
            let key = self.recommended.len().to_string();
            let plan: Plan = Arc::new(|items, limits| {
                chunked(items, limits, |c| {
                    let filter = Filter::new()
                        .kind(Kind::Custom(RECOMMENDATION_KIND))
                        .custom_tags(letter('a'), c);
                    capped(filter, limits)
                })
            });
            self.ask(Family::Recommendations, key, new, plan, Growth::Adds);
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
        let wanted = names
            .into_iter()
            .chain(comments.iter().map(|c| c.id.as_str()))
            .map(str::to_string);
        let new = unasked(&mut self.talked, wanted);
        if !new.is_empty() {
            self.ask(
                Family::Talk,
                video.key.clone(),
                new,
                about_plan(),
                Growth::AddsAndFollows,
            );
        }
        if !video.short
            && self.related.as_ref() != Some(&video.key)
            && let Ok(author) = PublicKey::parse(&video.host)
        {
            self.related = Some(video.key.clone());
            let more = fixed(vec![more_filter(author)]);
            self.ask(
                Family::Related,
                video.key.clone(),
                Vec::new(),
                more,
                Growth::Adds,
            );
        }
    }

    fn ask_tallies(&mut self, social: &Social) {
        let names = social.videos.iter().flat_map(|v| v.names());
        let new = unasked(&mut self.tallied, names.map(str::to_string));
        if !new.is_empty() {
            let key = self.tallied.len().to_string();
            self.ask(Family::Tallies, key, new, about_plan(), Growth::Adds);
        }
    }

    fn ask_people(&mut self, streams: &[Stream], social: &Social) {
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
        let new = unasked(&mut self.people, wanted.into_iter());
        if !new.is_empty() {
            let key = self.people.len().to_string();
            self.ask(Family::People, key, new, people_plan(), Growth::Adds);
        }
    }
}

fn unasked(asked: &mut BTreeSet<String>, wanted: impl Iterator<Item = String>) -> Vec<String> {
    wanted.filter(|w| asked.insert(w.clone())).collect()
}

fn letter(c: char) -> SingleLetterTag {
    SingleLetterTag::from_char(c).expect("a lowercase ascii letter")
}

pub(crate) fn people_plan() -> Plan {
    Arc::new(|items, limits| {
        chunked(items, limits, |c| {
            profile_filter(c.iter().filter_map(|k| PublicKey::parse(k).ok()).collect())
        })
    })
}

fn about_plan() -> Plan {
    Arc::new(|items, limits| {
        let (ids, addresses): (Vec<String>, Vec<String>) = items
            .iter()
            .cloned()
            .partition(|name| EventId::parse(name).is_ok());
        [('e', ids), ('a', addresses)]
            .into_iter()
            .flat_map(|(tag, about)| {
                chunked(&about, limits, |c| capped(talk_filter(tag, c), limits))
            })
            .collect()
    })
}

fn zaps_plan(window: Option<u64>) -> Plan {
    let since = window.map(|w| Timestamp::from_secs(unix_now().saturating_sub(w)));
    Arc::new(move |items, limits| {
        chunked(items, limits, |c| {
            let filter = capped(zap_receipt_filter(c), limits);
            match since {
                Some(at) => filter.since(at),
                None => filter,
            }
        })
    })
}

fn live_plan(tags: Vec<Option<String>>) -> Plan {
    let since = unix_now().saturating_sub(FEED_WINDOW_SECS);
    Arc::new(move |_, limits| {
        vec![
            tags.iter()
                .map(|t| live_filter(t.as_deref(), None, since, limits.max_limit))
                .collect(),
        ]
    })
}

fn history_plan(tags: Vec<String>) -> Plan {
    Arc::new(move |_, limits| {
        vec![
            tags.iter()
                .map(|t| live_filter(Some(t), None, 0, limits.max_limit))
                .collect(),
        ]
    })
}

fn profile_plan(key: PublicKey) -> Plan {
    fixed(vec![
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

fn provider_plan() -> Plan {
    fixed(vec![
        Filter::new()
            .kind(Kind::Custom(PROVIDER_KIND))
            .custom_tag(letter('k'), LIVE_EVENT_KIND.to_string())
            .custom_tag(letter('i'), PROVIDER_API_TAG),
    ])
}

fn recent_videos(kinds: [u16; 2]) -> Filter {
    Filter::new()
        .kinds(kinds.map(Kind::Custom))
        .limit(WEB_APP_VIDEO_LIMIT)
}

fn more_filter(author: PublicKey) -> Filter {
    recent_videos(VIDEO_KINDS).author(author)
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
