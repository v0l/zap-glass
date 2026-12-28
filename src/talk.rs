use std::collections::{BTreeMap, BTreeSet};

use crate::chat::{REACTION_KIND, is_receipt, parse_zap};
use crate::model::RawEvent;

pub const NOTE_KIND: u16 = 1;
pub const REPOST_KIND: u16 = 6;
const DISLIKE: &str = "-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    pub id: String,
    pub key: String,
    pub author: String,
}

impl Subject {
    pub fn of(e: &RawEvent) -> Subject {
        Subject {
            id: e.id.clone(),
            key: crate::browse::event_key(e),
            author: e.pubkey.clone(),
        }
    }

    pub fn video(v: &crate::browse::Video) -> Subject {
        Subject {
            id: v.id.clone(),
            key: v.key.clone(),
            author: v.host.clone(),
        }
    }

    pub fn address(&self) -> Option<&str> {
        (self.key != self.id).then_some(self.key.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Echo {
    pub likes: BTreeSet<String>,
    pub reposts: BTreeSet<String>,
    pub zappers: BTreeSet<String>,
    pub msat: u64,
}

impl Echo {
    pub fn sats(&self) -> u64 {
        self.msat / 1000
    }

    fn join(&mut self, other: &Echo) {
        self.likes.extend(other.likes.iter().cloned());
        self.reposts.extend(other.reposts.iter().cloned());
        self.zappers.extend(other.zappers.iter().cloned());
        self.msat += other.msat;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    notes: BTreeMap<String, RawEvent>,
    comments: BTreeMap<String, BTreeSet<String>>,
    echoes: BTreeMap<String, Echo>,
}

fn targets(e: &RawEvent) -> impl DoubleEndedIterator<Item = &String> {
    e.tags
        .iter()
        .filter(|t| t.len() > 1 && matches!(t[0].as_str(), "e" | "a"))
        .map(|t| &t[1])
}

fn answered(e: &RawEvent) -> Option<&String> {
    let last = |name: &str| {
        e.tags
            .iter()
            .rev()
            .find(|t| t.len() > 1 && t[0] == name)
            .map(|t| &t[1])
    };
    last("e").or_else(|| last("a"))
}

impl Talk {
    pub fn from_events(events: &[RawEvent]) -> Talk {
        let mut talk = Talk::default();
        let mut seen = BTreeSet::new();
        for e in events.iter().filter(|e| seen.insert(e.id.as_str())) {
            match e.kind {
                NOTE_KIND => {
                    for target in targets(e) {
                        talk.comments
                            .entry(target.clone())
                            .or_default()
                            .insert(e.id.clone());
                    }
                    talk.notes.insert(e.id.clone(), e.clone());
                }
                REACTION_KIND if e.content != DISLIKE => {
                    if let Some(echo) = talk.echo_mut(e) {
                        echo.likes.insert(e.pubkey.clone());
                    }
                }
                REPOST_KIND => {
                    if let Some(echo) = talk.echo_mut(e) {
                        echo.reposts.insert(e.pubkey.clone());
                    }
                }
                _ if is_receipt(e) => {
                    if let Some(zap) = parse_zap(e)
                        && let Some(echo) = talk.echo_mut(e)
                    {
                        echo.msat += zap.amount_msat;
                        echo.zappers.extend(zap.sender);
                    }
                }
                _ => {}
            }
        }
        talk
    }

    fn echo_mut(&mut self, e: &RawEvent) -> Option<&mut Echo> {
        Some(self.echoes.entry(answered(e)?.clone()).or_default())
    }

    pub fn echo(&self, names: &[&str]) -> Echo {
        let mut all = Echo::default();
        let names: BTreeSet<&str> = names.iter().copied().collect();
        for echo in names.iter().filter_map(|n| self.echoes.get(*n)) {
            all.join(echo);
        }
        all
    }

    pub fn comments(&self, names: &[&str]) -> Vec<&RawEvent> {
        let ids: BTreeSet<&String> = names
            .iter()
            .filter_map(|n| self.comments.get(*n))
            .flatten()
            .collect();
        let mut found: Vec<&RawEvent> = ids
            .into_iter()
            .filter_map(|id| self.notes.get(id))
            .collect();
        found.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
        found
    }

    pub fn authors(&self) -> impl Iterator<Item = &str> {
        self.notes.values().map(|e| e.pubkey.as_str())
    }

    pub fn note_ids(&self) -> impl Iterator<Item = &str> {
        self.notes.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, kind: u16, at: u64, content: &str, tags: &[[&str; 2]]) -> RawEvent {
        RawEvent {
            id: id.into(),
            pubkey: format!("by-{id}"),
            created_at: at,
            kind,
            tags: tags
                .iter()
                .map(|t| t.iter().map(|s| s.to_string()).collect())
                .collect(),
            content: content.into(),
            sig: String::new(),
        }
    }

    #[test]
    fn comments_and_likes_are_found_by_event_id_or_address_once() {
        let events = [
            ev("c1", 1, 10, "first", &[["e", "v"], ["a", "34235:k:d"]]),
            ev("c2", 1, 20, "second", &[["a", "34235:k:d"]]),
            ev("l1", 7, 30, "+", &[["e", "v"]]),
            ev("l2", 7, 30, "-", &[["e", "v"]]),
            ev("l3", 7, 30, "\u{1f525}", &[["a", "34235:k:d"]]),
            ev("r1", 6, 30, "", &[["e", "c1"]]),
        ];
        let talk = Talk::from_events(&events);
        let names = ["v", "34235:k:d"];
        let ids: Vec<&str> = talk
            .comments(&names)
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(ids, ["c2", "c1"]);
        assert_eq!(talk.echo(&names).likes.len(), 2);
        assert_eq!(talk.echo(&["c1"]).reposts.len(), 1);
        assert_eq!(talk.echo(&["x"]), Echo::default());
    }
}
