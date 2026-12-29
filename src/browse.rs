use std::collections::{BTreeMap, BTreeSet};

use crate::chat::{Person, is_receipt, parse_person, parse_zap};
use crate::model::RawEvent;
use crate::sources::Source;
use crate::talk::Talk;

pub const ZAP_WINDOW_SECS: u64 = 24 * 60 * 60;
pub const VIDEO_KINDS: [u16; 2] = [21, 34235];
pub const SHORT_KINDS: [u16; 2] = [22, 34236];
pub const WEB_APP_VIDEO_LIMIT: usize = 100;
pub const TOP_STREAMERS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZapRow {
    pub sender: Option<String>,
    pub msat: u64,
    pub message: String,
    pub created_at: u64,
}

impl ZapRow {
    pub fn sats(&self) -> u64 {
        self.msat / 1000
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zaps {
    totals: BTreeMap<String, u64>,
    rows: BTreeMap<String, Vec<ZapRow>>,
    received: BTreeMap<String, BTreeMap<String, u64>>,
    recipients: BTreeMap<String, Vec<ZapRow>>,
}

fn tagged<'a>(e: &'a RawEvent, name: &str) -> Option<&'a str> {
    e.tags
        .iter()
        .find(|t| t.len() > 1 && t[0] == name)
        .map(|t| t[1].as_str())
}

impl Zaps {
    pub fn from_receipts(receipts: &[RawEvent], now: u64) -> Zaps {
        let since = now.saturating_sub(ZAP_WINDOW_SECS);
        let mut seen = BTreeSet::new();
        let mut zaps = Zaps::default();
        for e in receipts {
            if !seen.insert(e.id.as_str()) {
                continue;
            }
            let Some(zap) = parse_zap(e) else {
                continue;
            };
            zaps.recipients
                .entry(zap.recipient.clone())
                .or_default()
                .push(ZapRow {
                    sender: zap.sender.clone(),
                    msat: zap.amount_msat,
                    message: zap.message.clone(),
                    created_at: zap.created_at,
                });
            let Some(coordinate) = tagged(e, "a") else {
                continue;
            };
            let coordinate = coordinate.to_string();
            if let Some(receiver) = tagged(e, "p") {
                *zaps
                    .received
                    .entry(coordinate.clone())
                    .or_default()
                    .entry(receiver.to_string())
                    .or_default() += zap.amount_msat;
            }
            if e.created_at < since {
                continue;
            }
            *zaps.totals.entry(coordinate.clone()).or_default() += zap.amount_msat;
            zaps.rows.entry(coordinate).or_default().push(ZapRow {
                sender: zap.sender,
                msat: zap.amount_msat,
                message: zap.message,
                created_at: zap.created_at,
            });
        }
        for rows in zaps.rows.values_mut().chain(zaps.recipients.values_mut()) {
            rows.sort_by_key(|r| std::cmp::Reverse(r.created_at));
        }
        zaps
    }

    pub fn sats(&self, coordinate: &str) -> u64 {
        self.totals.get(coordinate).copied().unwrap_or(0) / 1000
    }

    pub fn rows(&self, coordinate: &str) -> &[ZapRow] {
        self.rows.get(coordinate).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn received_by(&self, pubkey: &str) -> &[ZapRow] {
        self.recipients
            .get(pubkey)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn is_empty(&self) -> bool {
        self.totals.is_empty()
    }

    pub fn top_recipients<'a>(
        &self,
        coordinates: impl IntoIterator<Item = &'a str>,
        count: usize,
    ) -> Vec<(String, u64)> {
        let mut totals: BTreeMap<&str, u64> = BTreeMap::new();
        let coordinates: BTreeSet<&str> = coordinates.into_iter().collect();
        for received in coordinates.iter().filter_map(|c| self.received.get(*c)) {
            for (receiver, msat) in received {
                *totals.entry(receiver).or_default() += msat;
            }
        }
        let mut top: Vec<(String, u64)> = totals
            .into_iter()
            .map(|(k, msat)| (k.to_string(), msat / 1000))
            .filter(|(_, sats)| *sats > 0)
            .collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        top.truncate(count);
        top
    }
}

pub fn people_from(events: &[RawEvent]) -> BTreeMap<String, Person> {
    let mut latest: BTreeMap<&str, &RawEvent> = BTreeMap::new();
    for e in events.iter().filter(|e| e.kind == 0) {
        match latest.get(e.pubkey.as_str()) {
            Some(old) if old.created_at >= e.created_at => {}
            _ => {
                latest.insert(e.pubkey.as_str(), e);
            }
        }
    }
    latest
        .into_iter()
        .filter_map(|(k, e)| {
            let mut person = parse_person(e)?;
            let handle = nostr::nips::nip01::Metadata::from_json(&e.content)
                .ok()
                .and_then(|m| m.name)
                .filter(|n| !n.trim().is_empty());
            if let Some(handle) = handle {
                person.name = handle;
            }
            Some((k.to_string(), person))
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Video {
    pub id: String,
    pub key: String,
    pub kind: u16,
    pub summary: String,
    pub published_at: u64,
    pub sources: Vec<Source>,
    pub host: String,
    pub title: String,
    pub image: Option<String>,
    pub short: bool,
    pub duration: Option<u64>,
    pub created_at: u64,
    pub tags: Vec<String>,
    pub content_warning: bool,
}

impl Video {
    pub fn names(&self) -> [&str; 2] {
        [&self.id, &self.key]
    }

    pub fn aspect(&self) -> Option<f32> {
        let (w, h) = self.sources.first()?.size?;
        Some(w as f32 / h as f32)
    }
}

pub fn event_key(e: &RawEvent) -> String {
    let kind = nostr::event::Kind::from(e.kind);
    if !kind.is_addressable() && !kind.is_replaceable() {
        return e.id.clone();
    }
    format!("{}:{}:{}", e.kind, e.pubkey, tagged(e, "d").unwrap_or(""))
}

pub fn video_titled(events: &[RawEvent], wanted: &str) -> Option<String> {
    let videos = videos_from(events);
    videos
        .iter()
        .find(|v| v.key == wanted)
        .or_else(|| videos.iter().find(|v| v.title == wanted))
        .map(|v| v.key.clone())
}

fn https(url: &str) -> Option<String> {
    url.starts_with("https://").then(|| url.to_string())
}

fn imeta_fields(e: &RawEvent) -> impl Iterator<Item = &String> {
    e.tags
        .iter()
        .filter(|t| t.first().map(String::as_str) == Some("imeta"))
        .flat_map(|t| t.iter().skip(1))
}

fn imeta_image(e: &RawEvent) -> Option<String> {
    imeta_fields(e).find_map(|f| f.strip_prefix("image ").and_then(https))
}

fn seconds(text: &str) -> Option<u64> {
    let secs: f64 = text.parse().ok()?;
    (secs.is_finite() && secs >= 1.0).then_some(secs as u64)
}

pub fn video_from(e: &RawEvent) -> Option<Video> {
    let short = SHORT_KINDS.contains(&e.kind);
    if !short && !VIDEO_KINDS.contains(&e.kind) {
        return None;
    }
    let tag = |name: &str| {
        e.tags
            .iter()
            .find(|t| t.len() > 1 && t[0] == name)
            .map(|t| t[1].as_str())
    };
    Some(Video {
        id: e.id.clone(),
        key: event_key(e),
        kind: e.kind,
        summary: tag("summary").unwrap_or(&e.content).to_string(),
        content_warning: tag("content-warning").is_some(),
        published_at: tag("published_at")
            .and_then(|t| t.parse().ok())
            .unwrap_or(e.created_at),
        sources: Source::all(e),
        host: e.pubkey.clone(),
        title: tag("title").unwrap_or_default().to_string(),
        image: tag("image")
            .and_then(https)
            .or_else(|| tag("thumb").and_then(https))
            .or_else(|| imeta_image(e)),
        short,
        duration: imeta_fields(e)
            .find_map(|f| f.strip_prefix("duration ").and_then(seconds))
            .or_else(|| tag("duration").and_then(seconds)),
        created_at: e.created_at,
        tags: e
            .tags
            .iter()
            .filter(|t| t.len() > 1 && t[0] == "t")
            .map(|t| t[1].clone())
            .collect(),
    })
}

pub const FOLLOW_LIST_KIND: u16 = 3;

pub const CLIP_KIND: u16 = 1313;
pub const PROFILE_CLIPS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub id: String,
    pub host: String,
    pub by: String,
    pub url: String,
    pub title: String,
    pub created_at: u64,
}

fn clips_from(events: &[RawEvent]) -> Vec<Clip> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<Clip> = events
        .iter()
        .filter(|e| e.kind == CLIP_KIND && seen.insert(e.id.as_str()))
        .filter_map(|e| {
            Some(Clip {
                id: e.id.clone(),
                host: tagged(e, "p")?.to_string(),
                by: e.pubkey.clone(),
                url: https(tagged(e, "r")?)?,
                title: tagged(e, "title").unwrap_or_default().to_string(),
                created_at: e.created_at,
            })
        })
        .collect();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Social {
    pub zaps: Zaps,
    pub people: BTreeMap<String, Person>,
    pub follows: BTreeSet<String>,
    pub signed_in: bool,
    pub viewer: Option<String>,
    pub videos: Vec<Video>,
    pub clips: Vec<Clip>,
    pub talk: Talk,
    pub providers: Vec<crate::model::Provider>,
}

impl Social {
    pub fn from_events(events: &[RawEvent], now: u64, viewer: Option<&str>) -> Social {
        let receipts: Vec<RawEvent> = events.iter().filter(|e| is_receipt(e)).cloned().collect();
        let follows = viewer.map(|v| follows_of(events, v)).unwrap_or_default();
        Social {
            zaps: Zaps::from_receipts(&receipts, now),
            people: people_from(events),
            providers: crate::model::providers_from(events, &follows, viewer),
            follows,
            signed_in: viewer.is_some(),
            viewer: viewer.map(str::to_string),
            talk: Talk::from_events(events),
            videos: videos_from(events),
            clips: clips_from(events),
        }
    }

    pub fn name(&self, pubkey: &str) -> String {
        match self.people.get(pubkey) {
            Some(p) if !p.name.is_empty() => p.name.clone(),
            _ => short_npub(pubkey),
        }
    }

    pub fn picture(&self, pubkey: &str) -> Option<&str> {
        self.people.get(pubkey)?.picture.as_deref()
    }

    pub fn face(&self, pubkey: &str) -> String {
        crate::chat::picture_of(self.people.get(pubkey), pubkey)
    }

    pub fn clips_of<'a>(&'a self, host: &'a str) -> impl Iterator<Item = &'a Clip> {
        self.clips
            .iter()
            .filter(move |c| c.host == host)
            .take(PROFILE_CLIPS)
    }
}

pub const NPUB_SHORT_CHARS: usize = 12;

pub fn short_npub(pubkey: &str) -> String {
    use nostr::nips::nip19::ToBech32;
    nostr::key::PublicKey::parse(pubkey)
        .ok()
        .and_then(|k| k.to_bech32().ok())
        .map(|n| n.chars().take(NPUB_SHORT_CHARS).collect())
        .unwrap_or_else(|| pubkey.chars().take(NPUB_SHORT_CHARS).collect())
}

pub fn follows_of(events: &[RawEvent], viewer: &str) -> BTreeSet<String> {
    events
        .iter()
        .filter(|e| e.kind == FOLLOW_LIST_KIND && e.pubkey == viewer)
        .max_by_key(|e| e.created_at)
        .map(|e| {
            e.tags
                .iter()
                .filter(|t| t.len() > 1 && t[0] == "p")
                .map(|t| t[1].clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn compact_sats(n: u64) -> String {
    short_sats(n, 0)
}

pub fn short_sats(n: u64, decimals: usize) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000, "K"), (1_000_000, "M"), (1_000_000_000, "G")];
    if n < 2_000 {
        return crate::screen::grouped(n);
    }
    let mut index = if n < 1_000_000 {
        0
    } else if n < 1_000_000_000 {
        1
    } else {
        2
    };
    let scale = 10f64.powi(decimals as i32);
    let in_unit = |index: usize| (n as f64 / UNITS[index].0 as f64 * scale).round() / scale;
    let mut scaled = in_unit(index);
    while index < UNITS.len() - 1 && scaled >= 1000.0 {
        index += 1;
        scaled = in_unit(index);
    }
    format!("{scaled}{}", UNITS[index].1)
}

pub fn time_ago(then: u64, now: u64) -> String {
    format!("{} ago", age(then, now))
}

pub fn age(then: u64, now: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    const UNITS: [(u64, &str); 5] = [
        (30 * DAY, "mo"),
        (7 * DAY, "w"),
        (DAY, "d"),
        (HOUR, "h"),
        (MINUTE, "m"),
    ];
    let age = now.saturating_sub(then);
    UNITS.iter().find(|(size, _)| age > *size).map_or_else(
        || format!("{age}s"),
        |(size, unit)| format!("{}{unit}", age / size),
    )
}

pub fn videos_from(events: &[RawEvent]) -> Vec<Video> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<Video> = events
        .iter()
        .filter(|e| seen.insert(e.id.as_str()))
        .filter_map(video_from)
        .collect();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: u16, tags: &[&[&str]]) -> RawEvent {
        RawEvent {
            id: format!("id{kind}"),
            pubkey: "pk".into(),
            created_at: 5,
            kind,
            tags: tags
                .iter()
                .map(|t| t.iter().map(|s| s.to_string()).collect())
                .collect(),
            content: String::new(),
            sig: String::new(),
        }
    }

    #[test]
    fn the_latest_follow_list_of_the_viewer_is_the_one_used() {
        let mut old = ev(3, &[&["p", "a"]]);
        old.pubkey = "me".into();
        old.created_at = 1;
        let mut new = ev(3, &[&["p", "b"], &["p", "c"]]);
        new.id = "new".into();
        new.pubkey = "me".into();
        let mut other = ev(3, &[&["p", "z"]]);
        other.id = "other".into();
        let got = follows_of(&[old, new, other], "me");
        assert_eq!(got.into_iter().collect::<Vec<_>>(), vec!["b", "c"]);
    }

    #[test]
    fn a_name_falls_back_to_twelve_characters_of_the_npub() {
        let social = Social::default();
        let key = "0".repeat(63) + "1";
        let name = social.name(&key);
        assert_eq!(name.len(), NPUB_SHORT_CHARS);
        assert!(name.starts_with("npub1"));
    }

    #[test]
    fn compact_sats_follows_the_web_app_short_format() {
        assert_eq!(compact_sats(1999), "1,999");
        assert_eq!(compact_sats(2000), "2K");
        assert_eq!(compact_sats(12_400), "12K");
        assert_eq!(compact_sats(999_600), "1M");
        assert_eq!(compact_sats(3_400_000), "3M");
    }

    #[test]
    fn shorts_and_videos_are_told_apart_by_kind() {
        assert!(!video_from(&ev(21, &[])).unwrap().short);
        assert!(!video_from(&ev(34235, &[])).unwrap().short);
        assert!(video_from(&ev(22, &[])).unwrap().short);
        assert!(video_from(&ev(34236, &[])).unwrap().short);
        assert!(video_from(&ev(1, &[])).is_none());
    }

    #[test]
    fn the_image_comes_from_the_tag_or_the_imeta_and_must_be_https() {
        let imeta = ev(
            21,
            &[&["imeta", "url https://a/v.mp4", "image https://a/i.jpg"]],
        );
        assert_eq!(
            video_from(&imeta).unwrap().image.as_deref(),
            Some("https://a/i.jpg")
        );
        let plain = ev(21, &[&["image", "http://a/i.jpg"]]);
        assert_eq!(video_from(&plain).unwrap().image, None);
    }
}
