use std::fmt;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use nostr::key::AsyncGetPublicKey;
use nostr::key::{Keys, PublicKey, SecretKey};
use nostr::nips::nip19::ToBech32;
use nostr::nips::nip46::NostrConnectUri;
use nostr_connect::client::NostrConnect;
use serde::{Deserialize, Serialize};

use crate::signer::{LocalSigner, Method, RemoteSigner, Signer};
use crate::vault::{ACCOUNT, NWC_ACCOUNT, SecretStore};

#[derive(Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "lowercase")]
enum Blob {
    Local { nsec: String },
    Nip46 { uri: String, app_key: String },
    Nip55 { pubkey: String, package: String },
}

impl fmt::Debug for Blob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Blob::Local { .. } => f.write_str("Local(redacted)"),
            Blob::Nip46 { .. } => f.write_str("Nip46(redacted)"),
            Blob::Nip55 { pubkey, package } => f
                .debug_struct("Nip55")
                .field("pubkey", pubkey)
                .field("package", package)
                .finish(),
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Status {
    pub signed_in: bool,
    pub method: Option<String>,
    pub npub: Option<String>,
    pub store: String,
}

pub struct Auth {
    vault: Box<dyn SecretStore>,
}

pub fn parse_secret_key(text: &str) -> Result<Keys> {
    let text = text.trim();
    let key = SecretKey::parse(text).map_err(|_| anyhow!("that is not a valid nsec or hex key"))?;
    Ok(Keys::new(key))
}

pub fn npub(key: &PublicKey) -> String {
    key.to_bech32().unwrap_or_else(|_| key.to_hex())
}

impl Auth {
    pub fn new(vault: Box<dyn SecretStore>) -> Auth {
        Auth { vault }
    }

    pub fn store_name(&self) -> &'static str {
        self.vault.name()
    }

    fn read(&self) -> Result<Option<Blob>> {
        match self.vault.get(ACCOUNT)? {
            Some(text) => Ok(Some(
                serde_json::from_str(&text).context("the stored session is unreadable")?,
            )),
            None => Ok(None),
        }
    }

    fn write(&self, blob: &Blob) -> Result<()> {
        self.vault.set(ACCOUNT, &serde_json::to_string(blob)?)
    }

    pub fn login_local(&self, keys: &Keys) -> Result<PublicKey> {
        let nsec = keys
            .secret_key()
            .to_bech32()
            .map_err(|_| anyhow!("could not encode the key"))?;
        self.write(&Blob::Local { nsec })?;
        let public = keys.public_key();
        tracing::info!(method = "local", npub = %npub(&public), store = self.store_name(), "signed in");
        Ok(public)
    }

    pub fn generate(&self) -> Result<PublicKey> {
        self.login_local(&Keys::generate())
    }

    pub async fn login_bunker(&self, uri: &str, timeout: Duration) -> Result<PublicKey> {
        let parsed = NostrConnectUri::parse(uri).map_err(|_| anyhow!("not a bunker URL"))?;
        if !matches!(parsed, NostrConnectUri::Bunker { .. }) {
            bail!("expected a bunker:// URL");
        }
        let app = Keys::generate();
        let client = NostrConnect::new(parsed, app.clone(), timeout, None)
            .map_err(|e| anyhow!("bunker: {e}"))?;
        let signer = RemoteSigner::new(client);
        let started = std::time::Instant::now();
        let public = signer.public_key().await?;
        tracing::info!(
            method = "nip46",
            npub = %npub(&public),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "bunker connected"
        );
        let app_key = app
            .secret_key()
            .to_bech32()
            .map_err(|_| anyhow!("could not encode the app key"))?;
        self.write(&Blob::Nip46 {
            uri: uri.to_string(),
            app_key,
        })?;
        Ok(public)
    }

    pub fn client_link(uri: &NostrConnectUri) -> String {
        format!("{uri}&name={}", crate::share::web_host())
    }

    pub fn client_flow(relays: &[String]) -> Result<(NostrConnectUri, Keys)> {
        let app = Keys::generate();
        let relays = relays
            .iter()
            .map(|r| nostr::types::url::RelayUrl::parse(r).map_err(|e| anyhow!("relay {r}: {e}")))
            .collect::<Result<Vec<_>>>()?;
        let uri = NostrConnectUri::Client {
            public_key: app.public_key(),
            relays,
            metadata: nostr::nips::nip46::NostrConnectMetadata::new(crate::share::web_host()),
            secret: Keys::generate().public_key().to_hex(),
        };
        Ok((uri, app))
    }

    pub async fn finish_client_flow(
        &self,
        uri: NostrConnectUri,
        app: Keys,
        timeout: Duration,
    ) -> Result<PublicKey> {
        let client = NostrConnect::new(uri, app.clone(), timeout, None)
            .map_err(|e| anyhow!("signer: {e}"))?;
        let public = client
            .get_public_key_async()
            .await
            .map_err(|e| anyhow!("signer: {e}"))?;
        let bunker = client
            .bunker_uri()
            .await
            .map_err(|e| anyhow!("signer: {e}"))?;
        self.store_bunker(&bunker.to_string(), &app)?;
        tracing::info!(method = "nip46", npub = %npub(&public), "signer connected by QR");
        Ok(public)
    }

    fn store_bunker(&self, uri: &str, app: &Keys) -> Result<()> {
        let app_key = app
            .secret_key()
            .to_bech32()
            .map_err(|_| anyhow!("could not encode the app key"))?;
        self.write(&Blob::Nip46 {
            uri: uri.to_string(),
            app_key,
        })
    }

    #[cfg(target_os = "android")]
    pub async fn login_nip55(&self, package: &str, timeout: Duration) -> Result<PublicKey> {
        let bridge = std::sync::Arc::new(crate::android::AndroidBridge::new(package, timeout));
        let signer = crate::signer::Nip55Signer::connect(bridge.clone()).await?;
        let public = signer.public_key().await?;
        self.login_android(&public, &bridge.package())?;
        Ok(public)
    }

    #[cfg(not(target_os = "android"))]
    pub async fn login_nip55(&self, _package: &str, _timeout: Duration) -> Result<PublicKey> {
        bail!("NIP-55 signer apps exist only on Android")
    }

    pub fn signer(&self, timeout: Duration) -> Result<Box<dyn Signer>> {
        if let Some(s) = self.local_signer()? {
            return Ok(Box::new(s));
        }
        if let Some(s) = self.remote_signer(timeout)? {
            return Ok(Box::new(s));
        }
        #[cfg(target_os = "android")]
        if let Some(Blob::Nip55 { pubkey, package }) = self.read()? {
            let user = PublicKey::parse(&pubkey).map_err(|_| anyhow!("bad stored key"))?;
            let bridge = std::sync::Arc::new(crate::android::AndroidBridge::new(&package, timeout));
            return Ok(Box::new(crate::signer::Nip55Signer::resume(bridge, user)));
        }
        Err(anyhow!("no signer for this session"))
    }

    pub fn login_android(&self, pubkey: &PublicKey, package: &str) -> Result<()> {
        self.write(&Blob::Nip55 {
            pubkey: pubkey.to_hex(),
            package: package.to_string(),
        })?;
        tracing::info!(method = "nip55", npub = %npub(pubkey), "signed in");
        Ok(())
    }

    pub fn nwc(&self) -> Result<Option<String>> {
        self.vault.get(NWC_ACCOUNT)
    }

    pub async fn connect_wallet(&self, text: &str, timeout: Duration) -> Result<()> {
        crate::zap::check_wallet(crate::zap::parse_nwc(text)?, timeout).await?;
        self.set_nwc(text)
    }

    pub fn set_nwc(&self, text: &str) -> Result<()> {
        let uri = crate::zap::parse_nwc(text)?;
        self.vault.set(NWC_ACCOUNT, text.trim())?;
        tracing::info!(wallet = %crate::zap::nwc_summary(&uri), "wallet connection stored");
        Ok(())
    }

    pub fn clear_nwc(&self) -> Result<()> {
        self.vault.delete(NWC_ACCOUNT)?;
        tracing::info!("wallet connection removed");
        Ok(())
    }

    pub fn logout(&self) -> Result<bool> {
        let had = self.vault.get(ACCOUNT)?.is_some();
        self.vault.delete(ACCOUNT)?;
        tracing::info!(had_session = had, "signed out");
        Ok(had)
    }

    pub fn status(&self) -> Result<Status> {
        let store = self.store_name().to_string();
        let Some(blob) = self.read()? else {
            return Ok(Status {
                signed_in: false,
                method: None,
                npub: None,
                store,
            });
        };
        let (method, public) = match &blob {
            Blob::Local { nsec } => (Method::Local, parse_secret_key(nsec)?.public_key()),
            Blob::Nip46 { uri, .. } => {
                let parsed =
                    NostrConnectUri::parse(uri).map_err(|_| anyhow!("bad stored bunker"))?;
                let NostrConnectUri::Bunker {
                    remote_signer_public_key,
                    ..
                } = parsed
                else {
                    bail!("bad stored bunker");
                };
                (Method::Bunker, remote_signer_public_key)
            }
            Blob::Nip55 { pubkey, .. } => (
                Method::Android,
                PublicKey::parse(pubkey).map_err(|_| anyhow!("bad stored key"))?,
            ),
        };
        Ok(Status {
            signed_in: true,
            method: Some(method.name().to_string()),
            npub: match method {
                Method::Bunker => None,
                _ => Some(npub(&public)),
            },
            store,
        })
    }

    pub fn local_nsec(&self) -> Result<Option<String>> {
        match self.read()? {
            Some(Blob::Local { nsec }) => Ok(Some(nsec)),
            _ => Ok(None),
        }
    }

    pub fn local_signer(&self) -> Result<Option<LocalSigner>> {
        match self.read()? {
            Some(Blob::Local { nsec }) => Ok(Some(LocalSigner::new(parse_secret_key(&nsec)?))),
            _ => Ok(None),
        }
    }

    pub fn remote_signer(&self, timeout: Duration) -> Result<Option<RemoteSigner>> {
        match self.read()? {
            Some(Blob::Nip46 { uri, app_key }) => {
                let parsed =
                    NostrConnectUri::parse(&uri).map_err(|_| anyhow!("bad stored bunker"))?;
                let client = NostrConnect::new(parsed, parse_secret_key(&app_key)?, timeout, None)
                    .map_err(|e| anyhow!("bunker: {e}"))?;
                Ok(Some(RemoteSigner::new(client)))
            }
            _ => Ok(None),
        }
    }
}

pub fn render_status(s: &Status) -> String {
    match (&s.method, &s.npub) {
        (Some(m), Some(n)) => format!("signed in with {m}\nnpub: {n}\nstore: {}\n", s.store),
        (Some(m), None) => format!("signed in with {m}\nstore: {}\n", s.store),
        _ => format!("signed out\nstore: {}\n", s.store),
    }
}
