use std::collections::BTreeSet;
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::event::{Event, EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::Filter;
use nostr::key::PublicKey;
use nostr::types::{RelayUrl, Timestamp};

use crate::account::Relays;
use crate::media;
use crate::signer::Signer;

pub const FOLLOWS: u16 = crate::browse::FOLLOW_LIST_KIND;
pub const MUTES: u16 = crate::chat::MUTE_KIND;
const RELAY_LIST: u16 = 10002;
pub const MEDIA_SERVERS: u16 = 10063;

type Tags = Vec<Vec<String>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListChange {
    pub kind: u16,
    pub target: String,
    pub present: bool,
    pub create_if_missing: bool,
    pub fallback: Vec<String>,
}

#[derive(Debug)]
pub enum ListResult {
    Published {
        event: Box<Event>,
        entries: BTreeSet<String>,
    },
    NoList,
    Unreadable,
}

fn people(tags: &Tags) -> BTreeSet<String> {
    tags.iter()
        .filter(|t| t.len() > 1 && t[0] == "p")
        .map(|t| t[1].clone())
        .collect()
}

fn tags_of(event: &Event) -> Tags {
    event.tags.iter().map(|t| t.as_slice().to_vec()).collect()
}

fn set_tag(tags: &mut Tags, target: &str, present: bool) {
    let same = |t: &Vec<String>| t.len() > 1 && t[0] == "p" && t[1] == target;
    if !present {
        tags.retain(|t| !same(t));
    } else if !tags.iter().any(same) {
        tags.push(vec!["p".to_string(), target.to_string()]);
    }
}

fn set_server(tags: &mut Tags, server: &str, present: bool) -> Result<()> {
    let url = media::server_url(server)?;
    let same = |t: &Vec<String>| {
        t.len() > 1 && t[0] == "server" && media::server_url(&t[1]).is_ok_and(|u| u == url)
    };
    if !present {
        tags.retain(|t| !same(t));
    } else if !tags.iter().any(same) {
        tags.push(vec!["server".to_string(), url.to_string()]);
    }
    Ok(())
}

fn parse(tags: &Tags) -> Result<Vec<Tag>> {
    tags.iter()
        .map(|t| Tag::parse(t.clone()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("list tag: {e}"))
}

async fn private_tags(signer: &dyn Signer, me: &PublicKey, content: &str) -> Option<Tags> {
    if content.is_empty() {
        return Some(Vec::new());
    }
    match signer.nip44_decrypt(me, content).await {
        Ok(plain) => serde_json::from_str(&plain).ok(),
        Err(e) => {
            tracing::warn!("private list entries unreadable: {e:#}");
            None
        }
    }
}

pub async fn entries(
    signer: &dyn Signer,
    me: &PublicKey,
    latest: &Event,
) -> Option<BTreeSet<String>> {
    let mut out = people(&tags_of(latest));
    if latest.kind.as_u16() == MUTES {
        out.extend(people(&private_tags(signer, me, &latest.content).await?));
    }
    Some(out)
}

pub fn contact_builder(
    held: Option<&Event>,
    fallback: &[String],
    key: &str,
    present: bool,
) -> Result<EventBuilder> {
    let (mut tags, content) = match held {
        Some(e) => (tags_of(e), e.content.clone()),
        None => (
            fallback
                .iter()
                .map(|p| vec!["p".to_string(), p.clone()])
                .collect(),
            String::new(),
        ),
    };
    set_tag(&mut tags, key, present);
    Ok(EventBuilder::new(Kind::Custom(FOLLOWS), content).tags(parse(&tags)?))
}

pub async fn build(
    signer: &dyn Signer,
    latest: Option<&Event>,
    change: &ListChange,
    now: u64,
) -> Result<ListResult> {
    let me = signer.public_key().await?;
    let missing = latest.is_none() && change.fallback.is_empty() && !change.create_if_missing;
    if missing {
        return Ok(ListResult::NoList);
    }
    let mut tags = match latest {
        Some(e) => tags_of(e),
        None => change
            .fallback
            .iter()
            .map(|p| vec!["p".to_string(), p.clone()])
            .collect(),
    };
    let mut content = latest.map(|e| e.content.clone()).unwrap_or_default();
    let created = latest.map_or(now, |e| now.max(e.created_at.as_secs() + 1));
    let (builder, listed) = if change.kind == MEDIA_SERVERS {
        set_server(&mut tags, &change.target, change.present)?;
        let listed = tags
            .iter()
            .filter(|t| t.len() > 1 && t[0] == "server")
            .map(|t| t[1].clone())
            .collect();
        let builder = EventBuilder::new(Kind::BlossomServerList, content).tags(parse(&tags)?);
        (builder, listed)
    } else if change.kind == MUTES {
        let Some(mut secret) = private_tags(signer, &me, &content).await else {
            return Ok(ListResult::Unreadable);
        };
        set_tag(&mut secret, &change.target, change.present);
        content = if secret.is_empty() {
            String::new()
        } else {
            signer
                .nip44_encrypt(&me, &serde_json::to_string(&secret)?)
                .await?
        };
        if !change.present {
            set_tag(&mut tags, &change.target, false);
        }
        let listed = people(&tags)
            .union(&people(&secret))
            .cloned()
            .collect::<BTreeSet<String>>();
        let builder = EventBuilder::new(Kind::Custom(MUTES), content).tags(parse(&tags)?);
        (builder, listed)
    } else {
        set_tag(&mut tags, &change.target, change.present);
        let builder = contact_builder(latest, &change.fallback, &change.target, change.present)?;
        (builder, people(&tags))
    };
    let unsigned = builder
        .custom_created_at(Timestamp::from(created))
        .finalize_unsigned(me);
    Ok(ListResult::Published {
        event: Box::new(signer.sign_event(unsigned).await?),
        entries: listed,
    })
}

async fn latest(relays: &Relays, who: PublicKey, kind: u16) -> Result<Option<Event>> {
    let filter = Filter::new().author(who).kind(Kind::Custom(kind)).limit(1);
    let found = relays.events(filter).await?;
    Ok(found
        .into_iter()
        .filter(|e| e.pubkey == who && e.kind.as_u16() == kind)
        .max_by_key(|e| e.created_at))
}

async fn open(me: PublicKey, urls: &[String], wait: Duration) -> Result<Option<Relays>> {
    let first = Relays::connect(urls, wait).await?;
    if !first.any_connected().await {
        first.shutdown().await;
        return Ok(None);
    }
    let mut all = urls.to_vec();
    if let Some(list) = latest(&first, me, RELAY_LIST).await? {
        for t in tags_of(&list) {
            let writes = t.len() > 1 && t[0] == "r" && t.get(2).is_none_or(|m| m == "write");
            if writes && !all.contains(&t[1]) && RelayUrl::parse(&t[1]).is_ok() {
                all.push(t[1].clone());
            }
        }
    }
    if all.len() == urls.len() {
        return Ok(Some(first));
    }
    first.shutdown().await;
    Ok(Some(Relays::connect(&all, wait).await?))
}

pub async fn publish(
    signer: &dyn Signer,
    urls: &[String],
    wait: Duration,
    change: &ListChange,
) -> Result<ListResult> {
    let me = signer.public_key().await?;
    let Some(relays) = open(me, urls, wait).await? else {
        return Ok(ListResult::Unreadable);
    };
    let out = send(signer, &relays, me, change).await;
    relays.shutdown().await;
    out
}

async fn send(
    signer: &dyn Signer,
    relays: &Relays,
    me: PublicKey,
    change: &ListChange,
) -> Result<ListResult> {
    let found = latest(relays, me, change.kind).await?;
    let now = Timestamp::now().as_secs();
    let out: ListResult = build(signer, found.as_ref(), change, now).await?;
    if let ListResult::Published { event, entries } = &out {
        let accepted = relays.publish(event).await?;
        if accepted == 0 {
            return Err(anyhow!("no relay accepted the list"));
        }
        tracing::info!(
            kind = change.kind,
            present = change.present,
            entries = entries.len(),
            accepted,
            "list published"
        );
    }
    Ok(out)
}

#[derive(Debug, Default)]
pub struct Held {
    pub follows: Option<BTreeSet<String>>,
    pub mutes: Option<BTreeSet<String>>,
}

pub async fn read(signer: &dyn Signer, urls: &[String], wait: Duration) -> Result<Held> {
    let me = signer.public_key().await?;
    let mut held = Held::default();
    let Some(relays) = open(me, urls, wait).await? else {
        return Ok(held);
    };
    for (kind, slot) in [(FOLLOWS, &mut held.follows), (MUTES, &mut held.mutes)] {
        if let Some(e) = latest(&relays, me, kind).await? {
            *slot = entries(signer, &me, &e).await;
        }
    }
    relays.shutdown().await;
    Ok(held)
}
