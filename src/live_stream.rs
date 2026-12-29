use std::collections::HashSet;

use crate::chat::Scope;
use crate::model::{LIVE_EVENT_KIND, RawEvent, Status, Stream};

pub const RAID_KIND: u16 = 1312;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    pub stream: Stream,
    pub event: RawEvent,
    pub coordinate: String,
    pub manual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamState {
    pub status: Status,
    pub current: Option<Current>,
    pub live: Vec<Current>,
}

fn is_hosted_by(e: &RawEvent, who: &str) -> bool {
    e.tags.iter().any(|t| {
        t.len() > 1
            && t[0] == "p"
            && t[1] == who
            && t.get(3).is_none_or(|r| r.eq_ignore_ascii_case("host"))
    }) || e.pubkey == who
}

pub fn current_of(event: &RawEvent, who: &str) -> Option<Current> {
    let mut stream = Stream::from_event(event)?;
    let coordinate = Scope::of(&stream).coordinate;
    stream.id.clone_from(&coordinate);
    Some(Current {
        coordinate,
        manual: event.pubkey == who,
        event: event.clone(),
        stream,
    })
}

pub fn stream_state(events: &[RawEvent], who: &str) -> StreamState {
    let mut mine: Vec<Current> = events
        .iter()
        .filter(|e| e.kind == LIVE_EVENT_KIND && is_hosted_by(e, who))
        .filter_map(|e| current_of(e, who))
        .collect();
    mine.sort_by_key(|c| std::cmp::Reverse(c.stream.created_at));
    let mut seen = HashSet::new();
    mine.retain(|c| seen.insert(c.coordinate.clone()));
    let mut live: Vec<Current> = mine
        .iter()
        .filter(|c| c.stream.status == Status::Live)
        .cloned()
        .collect();
    live.sort_by(|a, b| (b.stream.starts, &a.coordinate).cmp(&(a.stream.starts, &b.coordinate)));
    let current = live.first().cloned().or_else(|| mine.into_iter().next());
    StreamState {
        status: current
            .as_ref()
            .map_or(Status::Unknown, |c| c.stream.status),
        current,
        live,
    }
}

pub fn ended_tags(tags: &[Vec<String>], now: u64) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = tags
        .iter()
        .filter(|t| t.first().is_none_or(|k| k != "status" && k != "ends"))
        .cloned()
        .collect();
    out.push(vec!["status".to_string(), "ended".to_string()]);
    out.push(vec!["ends".to_string(), now.to_string()]);
    out
}

pub fn raid_tags(from: &str, to: &str, from_relay: &str, to_relay: &str) -> Vec<Vec<String>> {
    [(from, from_relay, "root"), (to, to_relay, "mention")]
        .into_iter()
        .map(|(coordinate, relay, marker)| {
            ["a", coordinate, relay, marker]
                .map(str::to_string)
                .to_vec()
        })
        .collect()
}
