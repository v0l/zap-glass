use nostr::key::PublicKey;
use nostr::nips::nip19::ToBech32;
use serde::Serialize;

use crate::chat::ChatLog;

pub const WEB_APP_SUGGESTION_ROWS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub label: String,
    pub insert: String,
    pub image: Option<String>,
    pub person: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Completion {
    pub start: usize,
    pub end: usize,
    pub items: Vec<Suggestion>,
}

impl Completion {
    pub fn apply(&self, text: &str, index: usize) -> Option<(String, usize)> {
        let item = self.items.get(index)?;
        let head = text.get(..self.start)?;
        let tail = text.get(self.end..)?;
        let gap = if tail.starts_with(' ') { "" } else { " " };
        let out = format!("{head}{}{gap}{tail}", item.insert);
        Some((out, head.len() + item.insert.len() + 1))
    }
}

pub fn complete(log: &ChatLog, text: &str, caret: usize) -> Completion {
    let Some(before) = text.get(..caret) else {
        return Completion::default();
    };
    let Some((start, trigger)) = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| !c.is_whitespace())
        .find(|(_, c)| matches!(c, '@' | ':'))
    else {
        return Completion::default();
    };
    let query = before[start + 1..].to_lowercase();
    let mention = trigger == '@';
    let glued = before[..start]
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace());
    if query.is_empty() || (mention && glued) {
        return Completion::default();
    }
    let has = |s: &str| s.to_lowercase().contains(&query);
    let mut items: Vec<Suggestion> = if mention {
        let mut found: Vec<_> = log
            .people()
            .filter(|(_, p)| {
                [Some(&p.name), p.username.as_ref(), p.nip05.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|s| has(s))
            })
            .collect();
        found.sort_by_key(|(k, p)| (p.name.to_lowercase(), k.to_string()));
        found
            .into_iter()
            .filter_map(|(k, p)| {
                let npub = PublicKey::parse(k).ok()?.to_bech32().ok()?;
                Some(Suggestion {
                    label: Some(p.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| log.display_name(k)),
                    insert: format!("@{npub}"),
                    image: Some(crate::chat::picture_of(Some(p), k)),
                    person: true,
                })
            })
            .collect()
    } else {
        log.emoji_pool()
            .into_iter()
            .filter(|(name, _)| has(name))
            .map(|(name, url)| Suggestion {
                label: format!(":{name}:"),
                insert: format!(":{name}:"),
                image: Some(url),
                person: false,
            })
            .collect()
    };
    items.truncate(WEB_APP_SUGGESTION_ROWS);
    Completion {
        start,
        end: caret,
        items,
    }
}
