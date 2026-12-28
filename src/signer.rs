use std::fmt;
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use nostr::event::{AsyncSignEvent, Event, UnsignedEvent};
use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::key::AsyncGetPublicKey;
use nostr::key::{Keys, PublicKey};
use nostr::nips::nip44::AsyncNip44;
use nostr_connect::client::NostrConnect;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Local,
    Bunker,
    Android,
    Fake,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Local => "local",
            Method::Bunker => "nip46",
            Method::Android => "nip55",
            Method::Fake => "fake",
        }
    }
}

#[async_trait]
pub trait Signer: Send + Sync {
    fn method(&self) -> Method;
    async fn public_key(&self) -> Result<PublicKey>;
    async fn sign_event(&self, unsigned: UnsignedEvent) -> Result<Event>;
    async fn nip44_encrypt(&self, peer: &PublicKey, plaintext: &str) -> Result<String>;
    async fn nip44_decrypt(&self, peer: &PublicKey, payload: &str) -> Result<String>;

    async fn nip98_header(&self, url: &str, method: &str) -> Result<String> {
        let url = Url::parse(url).context("not a url")?;
        let public_key = self.public_key().await?;
        let tags = [
            Tag::parse(["u", url.as_str()])?,
            Tag::parse(["method", method])?,
        ];
        let unsigned = EventBuilder::new(Kind::HttpAuth, "")
            .tags(tags)
            .finalize_unsigned(public_key);
        let event = self.sign_event(unsigned).await?;
        Ok(format!("Nostr {}", STANDARD.encode(event.as_json())))
    }
}

pub struct LocalSigner {
    keys: Keys,
}

impl LocalSigner {
    pub fn new(keys: Keys) -> Self {
        Self { keys }
    }
}

impl fmt::Debug for LocalSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalSigner")
            .field("public_key", &self.keys.public_key())
            .finish()
    }
}

#[async_trait]
impl Signer for LocalSigner {
    fn method(&self) -> Method {
        Method::Local
    }
    async fn public_key(&self) -> Result<PublicKey> {
        Ok(self.keys.public_key())
    }
    async fn sign_event(&self, unsigned: UnsignedEvent) -> Result<Event> {
        self.keys
            .sign_event_async(unsigned)
            .await
            .map_err(|e| anyhow!("sign: {e}"))
    }
    async fn nip44_encrypt(&self, peer: &PublicKey, plaintext: &str) -> Result<String> {
        self.keys
            .nip44_encrypt_async(peer, plaintext)
            .await
            .map_err(|e| anyhow!("nip44 encrypt: {e}"))
    }
    async fn nip44_decrypt(&self, peer: &PublicKey, payload: &str) -> Result<String> {
        self.keys
            .nip44_decrypt_async(peer, payload)
            .await
            .map_err(|e| anyhow!("nip44 decrypt: {e}"))
    }
}

pub struct RemoteSigner {
    client: NostrConnect,
}

impl RemoteSigner {
    pub fn new(client: NostrConnect) -> Self {
        Self { client }
    }
}

#[async_trait]
impl Signer for RemoteSigner {
    fn method(&self) -> Method {
        Method::Bunker
    }
    async fn public_key(&self) -> Result<PublicKey> {
        self.client
            .get_public_key_async()
            .await
            .map_err(|e| anyhow!("remote signer: {e}"))
    }
    async fn sign_event(&self, unsigned: UnsignedEvent) -> Result<Event> {
        self.client
            .sign_event_async(unsigned)
            .await
            .map_err(|e| anyhow!("remote signer: {e}"))
    }
    async fn nip44_encrypt(&self, peer: &PublicKey, plaintext: &str) -> Result<String> {
        self.client
            .nip44_encrypt_async(peer, plaintext)
            .await
            .map_err(|e| anyhow!("remote signer: {e}"))
    }
    async fn nip44_decrypt(&self, peer: &PublicKey, payload: &str) -> Result<String> {
        self.client
            .nip44_decrypt_async(peer, payload)
            .await
            .map_err(|e| anyhow!("remote signer: {e}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nip55Request {
    GetPublicKey,
    SignEvent,
    Nip44Encrypt,
    Nip44Decrypt,
}

impl Nip55Request {
    pub fn kind(self) -> &'static str {
        match self {
            Nip55Request::GetPublicKey => "get_public_key",
            Nip55Request::SignEvent => "sign_event",
            Nip55Request::Nip44Encrypt => "nip44_encrypt",
            Nip55Request::Nip44Decrypt => "nip44_decrypt",
        }
    }
}

#[async_trait]
pub trait IntentBridge: Send + Sync {
    async fn call(
        &self,
        request: Nip55Request,
        payload: &str,
        peer: Option<&PublicKey>,
        current_user: Option<&PublicKey>,
    ) -> Result<String>;
}

pub struct Nip55Signer<B: IntentBridge> {
    bridge: B,
    user: PublicKey,
}

impl<B: IntentBridge> Nip55Signer<B> {
    pub async fn connect(bridge: B) -> Result<Self> {
        let result = bridge
            .call(Nip55Request::GetPublicKey, "", None, None)
            .await?;
        let user = PublicKey::parse(&result).context("the signer returned no public key")?;
        Ok(Self { bridge, user })
    }

    pub fn resume(bridge: B, user: PublicKey) -> Self {
        Self { bridge, user }
    }
}

#[async_trait]
impl<B: IntentBridge> Signer for Nip55Signer<B> {
    fn method(&self) -> Method {
        Method::Android
    }
    async fn public_key(&self) -> Result<PublicKey> {
        Ok(self.user)
    }
    async fn sign_event(&self, unsigned: UnsignedEvent) -> Result<Event> {
        let mut unsigned = unsigned;
        unsigned.ensure_id();
        let json = unsigned.as_json();
        let result = self
            .bridge
            .call(Nip55Request::SignEvent, &json, None, Some(&self.user))
            .await?;
        let signed = if result.trim_start().starts_with('{') {
            Event::from_json(&result).context("the signer returned a bad event")?
        } else {
            let mut value: serde_json::Value = serde_json::from_str(&json)?;
            value["sig"] = serde_json::Value::String(result);
            if value.get("id").is_none() || value["id"].is_null() {
                value["id"] = serde_json::Value::String(unsigned_id(&unsigned));
            }
            Event::from_json(value.to_string()).context("the signer returned a bad signature")?
        };
        signed.verify().context("the signature does not verify")?;
        if signed.pubkey != self.user {
            return Err(anyhow!("the signer signed with another key"));
        }
        Ok(signed)
    }
    async fn nip44_encrypt(&self, peer: &PublicKey, plaintext: &str) -> Result<String> {
        self.bridge
            .call(
                Nip55Request::Nip44Encrypt,
                plaintext,
                Some(peer),
                Some(&self.user),
            )
            .await
    }
    async fn nip44_decrypt(&self, peer: &PublicKey, payload: &str) -> Result<String> {
        self.bridge
            .call(
                Nip55Request::Nip44Decrypt,
                payload,
                Some(peer),
                Some(&self.user),
            )
            .await
    }
}

fn unsigned_id(unsigned: &UnsignedEvent) -> String {
    let mut copy = unsigned.clone();
    copy.ensure_id();
    copy.id.map(|i| i.to_hex()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub op: &'static str,
    pub detail: String,
}

pub struct FakeSigner {
    inner: LocalSigner,
    calls: Mutex<Vec<Call>>,
}

impl FakeSigner {
    pub fn new() -> Self {
        Self::with_keys(Keys::generate())
    }

    pub fn with_keys(keys: Keys) -> Self {
        Self {
            inner: LocalSigner::new(keys),
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn record(&self, op: &'static str, detail: String) {
        if let Ok(mut c) = self.calls.lock() {
            c.push(Call { op, detail });
        }
    }
}

impl Default for FakeSigner {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Signer for FakeSigner {
    fn method(&self) -> Method {
        Method::Fake
    }
    async fn public_key(&self) -> Result<PublicKey> {
        self.record("public_key", String::new());
        self.inner.public_key().await
    }
    async fn sign_event(&self, unsigned: UnsignedEvent) -> Result<Event> {
        self.record("sign_event", format!("kind {}", unsigned.kind.as_u16()));
        self.inner.sign_event(unsigned).await
    }
    async fn nip44_encrypt(&self, peer: &PublicKey, plaintext: &str) -> Result<String> {
        self.record("nip44_encrypt", peer.to_hex());
        self.inner.nip44_encrypt(peer, plaintext).await
    }
    async fn nip44_decrypt(&self, peer: &PublicKey, payload: &str) -> Result<String> {
        self.record("nip44_decrypt", peer.to_hex());
        self.inner.nip44_decrypt(peer, payload).await
    }
}
