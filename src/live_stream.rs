use crate::live_screen::SummaryView;
use crate::model::{LIVE_EVENT_KIND, RawEvent, Status, Stream};

pub use crate::chat::{ZAP_RECEIPT_KIND, zap_total_sats};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamState {
    pub status: Status,
    pub summary: Option<SummaryView>,
    pub current: Option<RawEvent>,
    pub manual: bool,
}

fn is_hosted_by(e: &RawEvent, who: &str) -> bool {
    e.tags.iter().any(|t| {
        t.len() > 1
            && t[0] == "p"
            && t[1] == who
            && t.get(3).is_none_or(|r| r.eq_ignore_ascii_case("host"))
    }) || e.pubkey == who
}

pub fn coordinate(e: &RawEvent) -> String {
    let d = e
        .tags
        .iter()
        .find(|t| t.len() > 1 && t[0] == "d")
        .map(|t| t[1].as_str())
        .unwrap_or_default();
    format!("{LIVE_EVENT_KIND}:{}:{d}", e.pubkey)
}

pub fn stream_state(events: &[RawEvent], who: &str) -> StreamState {
    let mut mine: Vec<&RawEvent> = events
        .iter()
        .filter(|e| e.kind == LIVE_EVENT_KIND && is_hosted_by(e, who))
        .collect();
    mine.sort_by_key(|e| std::cmp::Reverse(e.created_at));
    let status = mine
        .first()
        .and_then(|e| Stream::from_event(e))
        .map(|s| s.status)
        .unwrap_or(Status::Unknown);
    let summary = mine.iter().find_map(|e| {
        let s = Stream::from_event(e)?;
        (s.status == Status::Ended && s.starts > 0 && s.ends >= s.starts).then(|| SummaryView {
            title: s.title.clone(),
            duration_secs: s.ends - s.starts,
            viewers: s.watching,
            zaps_sats: None,
            coordinate: coordinate(e),
        })
    });
    let current = mine.first().map(|e| (*e).clone());
    let manual = current.as_ref().is_some_and(|e| e.pubkey == who);
    StreamState {
        status,
        summary,
        current,
        manual,
    }
}
