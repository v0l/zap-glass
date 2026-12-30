use std::time::Duration;

use anyhow::{Context, Result, bail};
use nostr::event::{Event, EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::Filter;
use nostr::key::PublicKey;
use nostr::nips::nip01::Metadata;

use crate::event_cache::EventCache;
use crate::signer::Signer;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub display_name: String,
    pub about: String,
    pub website: String,
    pub picture: String,
    pub nip05: String,
    pub lud16: String,
}

impl Profile {
    pub fn from_metadata(m: &Metadata) -> Profile {
        Profile {
            name: m.name.clone().unwrap_or_default(),
            display_name: m.display_name.clone().unwrap_or_default(),
            about: m.about.clone().unwrap_or_default(),
            website: m.website.clone().unwrap_or_default(),
            picture: m.picture.clone().unwrap_or_default(),
            nip05: m.nip05.clone().unwrap_or_default(),
            lud16: m.lud16.clone().unwrap_or_default(),
        }
    }

    pub fn from_event(event: &Event) -> Result<Profile> {
        let m = Metadata::from_json(&event.content).context("kind 0 content is not JSON")?;
        Ok(Profile::from_metadata(&m))
    }

    pub fn apply_to(&self, base: &Metadata) -> Metadata {
        let mut m = base.clone();
        let set = |v: &str| (!v.is_empty()).then(|| v.to_string());
        m.name = set(&self.name);
        m.display_name = set(&self.display_name);
        m.about = set(&self.about);
        m.website = set(&self.website);
        m.picture = set(&self.picture);
        m.nip05 = set(&self.nip05);
        m.lud16 = set(&self.lud16);
        m
    }
}

pub fn follows_of(event: &Event) -> Vec<PublicKey> {
    event
        .tags
        .iter()
        .map(|t| t.as_slice())
        .filter(|t| t.first().map(String::as_str) == Some("p"))
        .filter_map(|t| t.get(1))
        .filter_map(|v| PublicKey::parse(v).ok())
        .collect()
}

pub async fn sign_profile(
    signer: &dyn Signer,
    base: &Metadata,
    profile: &Profile,
) -> Result<Event> {
    let metadata = profile.apply_to(base);
    let public = signer.public_key().await?;
    let unsigned = EventBuilder::new(Kind::Metadata, metadata.as_json()).finalize_unsigned(public);
    signer.sign_event(unsigned).await
}

pub async fn sign_follows(signer: &dyn Signer, follows: &[PublicKey]) -> Result<Event> {
    let public = signer.public_key().await?;
    let tags: Vec<Tag> = follows.iter().map(|k| Tag::public_key(*k)).collect();
    let unsigned = EventBuilder::new(Kind::ContactList, "")
        .tags(tags)
        .finalize_unsigned(public);
    signer.sign_event(unsigned).await
}

pub fn newest_of(who: &PublicKey, kind: Kind) -> Vec<Filter> {
    vec![Filter::new().author(*who).kind(kind).limit(1)]
}

pub async fn newest_everywhere(
    who: &PublicKey,
    kind: Kind,
    relays: &[String],
    wait: Duration,
) -> Result<Option<Event>> {
    let reading = crate::feed::read(relays, newest_of(who, kind), wait, &EventCache::none());
    let answer = reading.until_every_relay_ends().await;
    if !answer.answered {
        bail!("no relay answered: {:?}", answer.failed);
    }
    Ok(answer.events.into_iter().max_by_key(|e| e.created_at))
}
