use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use nostr::event::{Event, EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::Filter;
use nostr::key::PublicKey;
use nostr::nips::nip01::Metadata;
use nostr_sdk::client::Client;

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

pub struct Relays {
    client: Client,
    wait: Duration,
}

impl Relays {
    pub async fn connect(urls: &[String], wait: Duration) -> Result<Relays> {
        let client = Client::default();
        for u in urls {
            client
                .add_relay(u.as_str())
                .await
                .map_err(|e| anyhow!("relay {u}: {e}"))?;
        }
        client.connect().and_wait(wait).await;
        for (url, relay) in client.relays().await {
            let status = relay.status();
            if status.is_connected() {
                tracing::info!(host = %url.host().map(|h| h.to_string()).unwrap_or_default(), "relay connected");
            } else {
                tracing::warn!(
                    host = %url.host().map(|h| h.to_string()).unwrap_or_default(),
                    status = ?status,
                    provider = crate::tls::provider_name(),
                    tls_provider_installed = crate::tls::installed(),
                    "relay not connected"
                );
            }
        }
        Ok(Relays { client, wait })
    }

    pub async fn any_connected(&self) -> bool {
        let relays = self.client.relays().await;
        relays.values().any(|r| r.status().is_connected())
    }

    pub async fn all_connected(&self) -> bool {
        let relays = self.client.relays().await;
        !relays.is_empty() && relays.values().all(|r| r.status().is_connected())
    }

    async fn latest(&self, who: &PublicKey, kind: Kind) -> Result<Option<Event>> {
        let filter = Filter::new().author(*who).kind(kind).limit(1);
        let events = self
            .client
            .fetch_events(filter)
            .timeout(self.wait)
            .await
            .map_err(|e| anyhow!("fetch: {e}"))?;
        Ok(events.into_iter().max_by_key(|e| e.created_at))
    }

    pub async fn events(&self, filter: Filter) -> Result<Vec<Event>> {
        let events = self
            .client
            .fetch_events(filter)
            .timeout(self.wait)
            .await
            .map_err(|e| anyhow!("fetch: {e}"))?;
        Ok(events.into_iter().collect())
    }

    pub async fn profile_event(&self, who: &PublicKey) -> Result<Option<Event>> {
        self.latest(who, Kind::Metadata).await
    }

    pub async fn follows_event(&self, who: &PublicKey) -> Result<Option<Event>> {
        self.latest(who, Kind::ContactList).await
    }

    pub async fn media_servers_event(&self, who: &PublicKey) -> Result<Option<Event>> {
        self.latest(who, Kind::BlossomServerList).await
    }

    pub async fn publish(&self, event: &Event) -> Result<usize> {
        let out = self
            .client
            .send_event(event)
            .await
            .map_err(|e| anyhow!("publish: {e}"))?;
        Ok(out.success.len())
    }

    pub async fn shutdown(&self) {
        self.client.shutdown().await;
    }
}
