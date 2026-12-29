use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::browse::{Social, Video};
use crate::model::{CATEGORIES, category};

const CATEGORY: &str = "category:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Newest,
    Zapped,
    Liked,
    Commented,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Newest, Sort::Zapped, Sort::Liked, Sort::Commented];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Newest => "Newest",
            Sort::Zapped => "Most zapped",
            Sort::Liked => "Most liked",
            Sort::Commented => "Most commented",
        }
    }

    pub fn score(self, social: &Social, v: &Video) -> u64 {
        match self {
            Sort::Newest => 0,
            Sort::Zapped => social.talk.echo(&v.names()).msat,
            Sort::Liked => social.talk.echo(&v.names()).likes.len() as u64,
            Sort::Commented => social.talk.comments(&v.names()).len() as u64,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListFilter {
    pub all: bool,
    pub sort: Sort,
    pub topic: String,
    pub author: String,
    pub search: String,
}

fn has_tag(v: &Video, wanted: &str) -> bool {
    v.tags.iter().any(|t| t.eq_ignore_ascii_case(wanted))
}

fn on_topic(v: &Video, topic: &str) -> bool {
    match topic.strip_prefix(CATEGORY) {
        _ if topic.is_empty() => true,
        Some(id) => category(id).is_some_and(|c| c.query_tags().iter().any(|t| has_tag(v, t))),
        None => has_tag(v, topic),
    }
}

impl ListFilter {
    pub fn parse(text: &str) -> serde_json::Result<ListFilter> {
        if text.is_empty() {
            return Ok(ListFilter::default());
        }
        serde_json::from_str(text)
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn keeps(&self, social: &Social, v: &Video) -> bool {
        let term = self.search.trim().to_lowercase();
        (self.all || social.follows.contains(&v.host))
            && (self.author.is_empty() || v.host == self.author)
            && on_topic(v, &self.topic)
            && (term.is_empty()
                || [&v.title, &v.summary, &social.name(&v.host)]
                    .into_iter()
                    .chain(&v.tags)
                    .any(|text| text.to_lowercase().contains(&term)))
    }

    pub fn apply<'a>(&self, social: &'a Social, shorts: bool) -> Vec<&'a Video> {
        let mut videos: Vec<&Video> = social
            .videos
            .iter()
            .filter(|v| v.short == shorts && self.keeps(social, v))
            .collect();
        if self.sort != Sort::Newest {
            videos.sort_by_cached_key(|v| Reverse(self.sort.score(social, v)));
        }
        videos
    }

    pub fn topic_label(&self) -> String {
        topic_label(&self.topic)
    }
}

fn topic_label(topic: &str) -> String {
    match topic.strip_prefix(CATEGORY) {
        _ if topic.is_empty() => "Any topic".to_string(),
        Some(id) => category(id).map_or(id, |c| c.name).to_string(),
        None => format!("#{topic}"),
    }
}

pub fn topics(social: &Social, shorts: bool) -> Vec<(String, String)> {
    let videos: Vec<&Video> = social.videos.iter().filter(|v| v.short == shorts).collect();
    let mut tags: BTreeMap<String, usize> = BTreeMap::new();
    for v in &videos {
        for tag in &v.tags {
            *tags.entry(tag.to_lowercase()).or_default() += 1;
        }
    }
    tags.retain(|tag, _| !tag.is_empty() && category(tag).is_none());
    let mut tags: Vec<(String, usize)> = tags.into_iter().collect();
    tags.sort_by_key(|(_, count)| Reverse(*count));
    let categories = CATEGORIES
        .iter()
        .map(|c| format!("{CATEGORY}{}", c.id))
        .filter(|topic| videos.iter().any(|v| on_topic(v, topic)));
    std::iter::once(String::new())
        .chain(categories)
        .chain(tags.into_iter().map(|(tag, _)| tag))
        .map(|topic| {
            let label = topic_label(&topic);
            (topic, label)
        })
        .collect()
}

pub fn authors(social: &Social, shorts: bool) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = social
        .videos
        .iter()
        .filter(|v| v.short == shorts)
        .map(|v| (v.host.clone(), social.name(&v.host)))
        .collect();
    found.sort_by_cached_key(|(key, name)| (name.to_lowercase(), key.clone()));
    found.dedup();
    found.insert(0, (String::new(), "Any author".to_string()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RawEvent;

    fn ev(id: &str, by: &str, kind: u16, at: u64, content: &str, tags: &[[&str; 2]]) -> RawEvent {
        RawEvent {
            id: id.into(),
            pubkey: by.into(),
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

    fn social() -> Social {
        let events = [
            ev(
                "old",
                "alice",
                21,
                1,
                "",
                &[["title", "Old radio"], ["t", "Radio"]],
            ),
            ev(
                "mid",
                "bob",
                21,
                2,
                "",
                &[["title", "Middle"], ["t", "cats"]],
            ),
            ev("new", "alice", 21, 3, "", &[["title", "New"]]),
            ev("short", "alice", 22, 4, "", &[]),
            ev("l1", "x", 7, 5, "+", &[["e", "mid"]]),
            ev("l2", "y", 7, 5, "+", &[["e", "mid"]]),
            ev("c1", "x", 1, 5, "hi", &[["e", "old"]]),
        ];
        Social::from_events(&events, 10, None)
    }

    fn ids(filter: ListFilter) -> Vec<String> {
        let social = social();
        filter
            .apply(&social, false)
            .iter()
            .map(|v| v.id.clone())
            .collect()
    }

    fn all() -> ListFilter {
        ListFilter {
            all: true,
            ..ListFilter::default()
        }
    }

    #[test]
    fn every_sort_orders_by_what_the_events_give() {
        for sort in Sort::ALL {
            let want = match sort {
                Sort::Newest | Sort::Zapped => ["new", "mid", "old"],
                Sort::Liked => ["mid", "new", "old"],
                Sort::Commented => ["old", "new", "mid"],
            };
            assert_eq!(ids(ListFilter { sort, ..all() }), want, "{sort:?}");
        }
    }

    #[test]
    fn filters_narrow_by_scope_topic_author_and_search() {
        assert!(ids(ListFilter::default()).is_empty());
        let topic = |t: &str| ListFilter {
            topic: t.into(),
            ..all()
        };
        assert_eq!(ids(topic("cats")), ["mid"]);
        assert_eq!(ids(topic("category:music")), ["old"]);
        let author = ListFilter {
            author: "alice".into(),
            ..all()
        };
        assert_eq!(ids(author), ["new", "old"]);
        let search = ListFilter {
            search: " RADIO ".into(),
            ..all()
        };
        assert_eq!(ids(search), ["old"]);
    }

    #[test]
    fn topics_and_authors_come_from_the_listed_videos() {
        let social = social();
        let values: Vec<String> = topics(&social, false).into_iter().map(|t| t.0).collect();
        assert_eq!(values, ["", "category:music", "cats", "radio"]);
        assert_eq!(authors(&social, false).len(), 3);
        assert_eq!(topics(&social, true).len(), 1);
    }

    #[test]
    fn a_filter_survives_text_and_old_text_still_reads() {
        let filter = ListFilter {
            sort: Sort::Liked,
            topic: "cats".into(),
            ..all()
        };
        assert_eq!(ListFilter::parse(&filter.to_text()).unwrap(), filter);
        assert_eq!(ListFilter::parse("{}").unwrap(), ListFilter::default());
        assert_eq!(ListFilter::parse("").unwrap(), ListFilter::default());
    }
}
