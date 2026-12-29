use std::collections::BTreeMap;

use formatjs_intl::MessageDescriptor;
use serde::{Deserialize, Serialize};

use crate::i18n::msg;

pub const LIVE_EVENT_KIND: u16 = 30311;
pub const WEB_APP_STREAM_FEED_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
pub use WEB_APP_STREAM_FEED_WINDOW_SECS as FEED_WINDOW_SECS;

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub tags: &'static [&'static str],
    pub gradient: [u32; 3],
}

pub fn category_label(name: &str) -> Option<MessageDescriptor> {
    let named = CATEGORIES.iter().find(|c| c.name == name)?;
    Some(match named.id {
        "irl" => msg::IRL,
        "gaming" => msg::GAMING,
        "music" => msg::MUSIC,
        "talk" => msg::TALK,
        "art" => msg::ART,
        "gambling" => msg::GAMBLING,
        "science-and-technology" => msg::SCIENCE,
        _ => return None,
    })
}

pub const CATEGORIES: [Category; 7] = [
    Category {
        id: "irl",
        name: "IRL",
        tags: &["irl"],
        gradient: [0x5433ff, 0x20bdff, 0xa5fecb],
    },
    Category {
        id: "gaming",
        name: "Gaming",
        tags: &["gaming"],
        gradient: [0x9796f0, 0xc6ade3, 0xfbc7d4],
    },
    Category {
        id: "music",
        name: "Music",
        tags: &["music", "radio"],
        gradient: [0xffe259, 0xffc555, 0xffa751],
    },
    Category {
        id: "talk",
        name: "Talk",
        tags: &["talk"],
        gradient: [0x1488cc, 0x1f5ebf, 0x2b32b2],
    },
    Category {
        id: "art",
        name: "Art",
        tags: &["art"],
        gradient: [0xcc2b5e, 0xa33272, 0x753a88],
    },
    Category {
        id: "gambling",
        name: "Gambling",
        tags: &["gambling", "casino", "slots"],
        gradient: [0xed4264, 0xf5928d, 0xffedbc],
    },
    Category {
        id: "science-and-technology",
        name: "Science & Technology",
        tags: &["science", "technology"],
        gradient: [0xa8c0ff, 0x7375ca, 0x3f2b96],
    },
];

impl Category {
    pub fn query_tags(&self) -> Vec<String> {
        self.tags
            .iter()
            .map(|t| t.to_string())
            .chain([format!("internal:{}", self.id)])
            .collect()
    }

    pub fn holds(&self, s: &Stream) -> bool {
        let tags = self.query_tags();
        s.tags.iter().any(|t| tags.contains(t))
    }
}

pub fn category(id: &str) -> Option<&'static Category> {
    let id = id.strip_prefix("internal:").unwrap_or(id);
    CATEGORIES.iter().find(|c| c.id == id)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawEvent {
    pub id: String,
    pub pubkey: String,
    pub created_at: u64,
    pub kind: u16,
    pub tags: Vec<Vec<String>>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub sig: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Live,
    Planned,
    Ended,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stream {
    pub id: String,
    pub d: String,
    pub host: String,
    pub author: String,
    pub goal: Option<String>,
    pub relays: Vec<String>,
    pub title: String,
    pub summary: String,
    pub image: Option<String>,
    pub status: Status,
    pub watching: Option<u64>,
    pub starts: u64,
    pub ends: u64,
    pub created_at: u64,
    pub tags: Vec<String>,
    pub playable: bool,
    pub content_warning: bool,
    pub streaming: Option<String>,
    pub recording: Option<String>,
}

pub const PROVIDER_KIND: u16 = 31990;
pub const RECOMMENDATION_KIND: u16 = 31989;
pub const PROVIDER_API_TAG: &str = "api:zap-stream";
const UNRANKED_PROVIDER: f32 = 1000.0;
const STRANGER_DISTANCE: f32 = 5.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recommendation {
    pub pubkey: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub coordinate: String,
    pub pubkey: String,
    pub name: String,
    pub url: String,
    pub description: String,
    pub recommendations: Vec<Recommendation>,
    pub score: f32,
}

impl Eq for Provider {}

impl Provider {
    pub fn host(&self) -> String {
        url::Url::parse(&self.url)
            .ok()
            .and_then(|u| {
                let host = u.host_str()?.to_string();
                Some(match u.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host,
                })
            })
            .unwrap_or_else(|| self.url.clone())
    }

    pub fn trusted(&self) -> bool {
        HOST_TAG_AUTHORS.contains(&self.pubkey.as_str())
    }
}

fn latest_by_address(events: &[RawEvent], kind: u16) -> Vec<&RawEvent> {
    let mut latest: std::collections::BTreeMap<(&str, &str), &RawEvent> = Default::default();
    for e in events.iter().filter(|e| e.kind == kind) {
        let key = (e.pubkey.as_str(), first(e, "d").unwrap_or_default());
        if latest
            .get(&key)
            .is_none_or(|old| old.created_at < e.created_at)
        {
            latest.insert(key, e);
        }
    }
    latest.into_values().collect()
}

pub fn providers_from(
    events: &[RawEvent],
    follows: &std::collections::BTreeSet<String>,
    viewer: Option<&str>,
) -> Vec<Provider> {
    let tagged = |e: &RawEvent, name: &str, value: &str| {
        e.tags
            .iter()
            .any(|t| t.len() > 1 && t[0] == name && t[1] == value)
    };
    let live = LIVE_EVENT_KIND.to_string();
    let recommendations = latest_by_address(events, RECOMMENDATION_KIND);
    let distance = |pubkey: &str| match viewer {
        Some(v) if v == pubkey => 0.0,
        _ if follows.contains(pubkey) => 1.0,
        _ => STRANGER_DISTANCE,
    };
    let mut out: Vec<Provider> = latest_by_address(events, PROVIDER_KIND)
        .into_iter()
        .filter(|e| tagged(e, "k", &live) && tagged(e, "i", PROVIDER_API_TAG))
        .filter_map(|e| {
            let meta: serde_json::Value = serde_json::from_str(&e.content).ok()?;
            let text = |key: &str| meta[key].as_str().unwrap_or_default().to_string();
            let url = safe_https(&text("website"))?;
            let coordinate = format!(
                "{PROVIDER_KIND}:{}:{}",
                e.pubkey,
                first(e, "d").unwrap_or_default()
            );
            let recommendations: Vec<Recommendation> = recommendations
                .iter()
                .filter(|r| tagged(r, "a", &coordinate) || tagged(r, "e", &e.id))
                .map(|r| Recommendation {
                    pubkey: r.pubkey.clone(),
                    content: r.content.clone(),
                })
                .collect();
            let score = if recommendations.is_empty() {
                HOST_TAG_AUTHORS
                    .iter()
                    .position(|a| *a == e.pubkey)
                    .map_or(UNRANKED_PROVIDER, |i| i as f32)
            } else {
                recommendations
                    .iter()
                    .map(|r| distance(&r.pubkey))
                    .sum::<f32>()
                    / recommendations.len() as f32
            };
            let name = Some(text("name"))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Unknown Provider".to_string());
            Some(Provider {
                coordinate,
                pubkey: e.pubkey.clone(),
                name,
                url,
                description: text("about"),
                recommendations,
                score,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.score
            .total_cmp(&b.score)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

const HOST_TAG_AUTHORS: [&str; 5] = [
    "cf45a6ba1363ad7ed213a078e710d24115ae721c9b47bd1ebf4458eaefb4c2a5",
    "81ee947168db2f909895dbd4f71534f4040035575f58156e9a3802d1dd467e1d",
    "f6a25b87f7e7bec9a691e37851b1b57a7b49fa00bb431280303002a3ebca4891",
    "85df822a86599ffbe8143db1e1e1bf2d162fa60fc685c65515963e67cfd7499f",
    "d3495bbc01ac822936ee78943d0db59768278cf834f63d6a356f85823f7121ff",
];

fn web_playable(url: &str) -> bool {
    let Ok(u) = nostr::types::url::Url::parse(url) else {
        return false;
    };
    let host = u.host_str().unwrap_or_default();
    if matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        return false;
    }
    u.path().contains(".m3u8")
        || u.scheme() == "moq"
        || host.ends_with("youtube.com")
        || host == "youtu.be"
}

fn first<'a>(e: &'a RawEvent, name: &str) -> Option<&'a str> {
    e.tags
        .iter()
        .find(|t| t.len() > 1 && t[0] == name)
        .map(|t| t[1].as_str())
}

fn media_url(e: &RawEvent, name: &str) -> Option<String> {
    e.tags
        .iter()
        .filter(|t| t.len() > 1 && t[0] == name)
        .map(|t| t[1].as_str())
        .find(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map(str::to_string)
}

fn safe_https(url: &str) -> Option<String> {
    url.starts_with("https://").then(|| url.to_string())
}

impl Stream {
    pub fn from_event(e: &RawEvent) -> Option<Stream> {
        if e.kind != LIVE_EVENT_KIND {
            return None;
        }
        let host = e
            .tags
            .iter()
            .find(|t| {
                t.len() > 3
                    && t[0] == "p"
                    && t[3].eq_ignore_ascii_case("host")
                    && HOST_TAG_AUTHORS.contains(&e.pubkey.as_str())
            })
            .map(|t| t[1].clone())
            .unwrap_or_else(|| e.pubkey.clone());
        let status = match first(e, "status") {
            Some("live") => Status::Live,
            Some("planned") => Status::Planned,
            Some("ended") => Status::Ended,
            _ => Status::Unknown,
        };
        let playable = e.tags.iter().any(|t| {
            t.len() > 1 && (t[0] == "streaming" || t[0] == "recording") && web_playable(&t[1])
        });
        let tags = e
            .tags
            .iter()
            .filter(|t| t.len() > 1 && t[0] == "t")
            .map(|t| t[1].clone())
            .collect();
        Some(Stream {
            id: e.id.clone(),
            d: first(e, "d").unwrap_or_default().to_string(),
            host,
            author: e.pubkey.clone(),
            goal: first(e, "goal").map(str::to_string),
            relays: e
                .tags
                .iter()
                .find(|t| t.len() > 1 && t[0] == "relays")
                .map(|t| t[1..].to_vec())
                .unwrap_or_default(),
            title: first(e, "title").unwrap_or_default().to_string(),
            summary: first(e, "summary").unwrap_or_default().to_string(),
            image: first(e, "image")
                .and_then(safe_https)
                .or_else(|| first(e, "thumb").and_then(safe_https)),
            status,
            watching: first(e, "current_participants").and_then(|v| v.parse().ok()),
            starts: first(e, "starts").and_then(|v| v.parse().ok()).unwrap_or(0),
            ends: first(e, "ends").and_then(|v| v.parse().ok()).unwrap_or(0),
            created_at: e.created_at,
            tags,
            playable,
            content_warning: first(e, "content-warning").is_some(),
            streaming: media_url(e, "streaming"),
            recording: media_url(e, "recording"),
        })
    }

    pub fn source(&self) -> Option<&str> {
        match self.status {
            Status::Ended => self.recording.as_deref(),
            _ => self.streaming.as_deref(),
        }
    }

    pub fn has_any_tag(&self, tags: &[&str]) -> bool {
        self.tags.iter().any(|t| tags.contains(&t.as_str()))
    }

    pub fn game(&self) -> Option<&'static str> {
        CATEGORIES
            .iter()
            .find(|c| self.has_any_tag(c.tags))
            .map(|c| c.name)
    }

    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            "Untitled stream"
        } else {
            &self.title
        }
    }
}

pub fn streams_from(events: &[RawEvent]) -> Vec<Stream> {
    let mut latest: BTreeMap<(String, String), &RawEvent> = BTreeMap::new();
    for e in events {
        if e.kind != LIVE_EVENT_KIND {
            continue;
        }
        let key = (
            e.pubkey.clone(),
            first(e, "d").unwrap_or_default().to_string(),
        );
        match latest.get(&key) {
            Some(old) if old.created_at >= e.created_at => {}
            _ => {
                latest.insert(key, e);
            }
        }
    }
    latest
        .values()
        .filter_map(|e| Stream::from_event(e))
        .collect()
}

pub fn show_titled(events: &mut Vec<RawEvent>, title: &str, now: u64) -> Option<String> {
    events.retain(|e| e.kind != LIVE_EVENT_KIND || e.created_at <= now);
    let chosen = events
        .iter()
        .filter(|e| e.kind == LIVE_EVENT_KIND && first(e, "title") == Some(title))
        .max_by_key(|e| e.created_at)?
        .clone();
    events.retain(|e| {
        e.kind != LIVE_EVENT_KIND
            || e.pubkey != chosen.pubkey
            || first(e, "d") != first(&chosen, "d")
            || e.created_at <= chosen.created_at
    });
    streams_from(events)
        .into_iter()
        .find(|s| s.title == title)
        .map(|s| s.id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    pub live: Vec<Stream>,
    pub planned: Vec<Stream>,
    pub ended: Vec<Stream>,
}

pub fn sort_streams(streams: &[Stream], now: u64, window: u64) -> Sorted {
    let oldest = now.saturating_sub(window);
    let mut keep: Vec<Stream> = streams
        .iter()
        .filter(|s| s.created_at > oldest && s.playable)
        .cloned()
        .collect();
    keep.sort_by(|a, b| {
        b.starts
            .cmp(&a.starts)
            .then(b.created_at.cmp(&a.created_at))
            .then(a.id.cmp(&b.id))
    });
    let pick = |status: Status| {
        keep.iter()
            .filter(|s| s.status == status)
            .cloned()
            .collect()
    };
    Sorted {
        live: pick(Status::Live),
        planned: pick(Status::Planned),
        ended: pick(Status::Ended),
    }
}

pub fn coordinate(s: &Stream) -> String {
    format!("{LIVE_EVENT_KIND}:{}:{}", s.author, s.d)
}

pub fn pick_featured<'a>(live: &'a [Stream], zaps: &crate::browse::Zaps) -> Option<&'a Stream> {
    live.iter()
        .rev()
        .filter(|s| s.status == Status::Live && !s.content_warning)
        .max_by_key(|s| (zaps.sats(&coordinate(s)), s.watching.unwrap_or(0)))
}

pub fn category_live_count(live: &[Stream], c: &Category) -> (usize, u64) {
    let in_cat: Vec<&Stream> = live.iter().filter(|s| c.holds(s)).collect();
    (
        in_cat.len(),
        in_cat.iter().map(|s| s.watching.unwrap_or(0)).sum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, created: u64, tags: &[&[&str]]) -> RawEvent {
        RawEvent {
            id: id.into(),
            pubkey: "pk".into(),
            created_at: created,
            kind: LIVE_EVENT_KIND,
            tags: tags
                .iter()
                .map(|t| t.iter().map(|s| s.to_string()).collect())
                .collect(),
            content: String::new(),
            sig: String::new(),
        }
    }

    #[test]
    fn newest_event_per_address_wins() {
        let a = ev("a", 10, &[&["d", "x"], &["status", "live"]]);
        let b = ev("b", 20, &[&["d", "x"], &["status", "ended"]]);
        let out = streams_from(&[a, b]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "b");
    }

    #[test]
    fn web_filters_apply_to_live_list() {
        let play: &[&str] = &["streaming", "https://h/x.m3u8"];
        let ok = ev("ok", 1000, &[&["d", "1"], &["status", "live"], play]);
        let old = ev("old", 1, &[&["d", "2"], &["status", "live"], play]);
        let noplay = ev("np", 1000, &[&["d", "3"], &["status", "live"]]);
        let s = streams_from(&[ok, old, noplay]);
        let sorted = sort_streams(&s, 1000, 500);
        assert_eq!(sorted.live.len(), 1);
        assert_eq!(sorted.live[0].id, "ok");
    }

    #[test]
    fn host_comes_from_the_host_p_tag_of_a_known_service_only() {
        let mut e = ev("a", 1, &[&["d", "1"], &["p", "someone", "", "Host"]]);
        assert_eq!(Stream::from_event(&e).unwrap().host, "pk");
        e.pubkey = HOST_TAG_AUTHORS[0].to_string();
        assert_eq!(Stream::from_event(&e).unwrap().host, "someone");
    }

    #[test]
    fn only_https_images_are_kept() {
        let e = ev(
            "a",
            1,
            &[
                &["d", "1"],
                &["image", "http://x/y.png"],
                &["thumb", "https://x/t.png"],
            ],
        );
        assert_eq!(
            Stream::from_event(&e).unwrap().image.as_deref(),
            Some("https://x/t.png")
        );
    }

    #[test]
    fn category_lookup_accepts_the_internal_prefix() {
        assert_eq!(category("internal:music").unwrap().id, "music");
        assert!(category("nope").is_none());
    }
}
