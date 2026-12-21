use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::key::PublicKey;
use nostr::nips::nip01::Metadata;
use nostr::nips::nip46::NostrConnectUri;

use crate::account::{self, Profile, Relays};
use crate::account_screen::{AccountScreen, Intent, SessionView};
use crate::auth::{Auth, npub, parse_secret_key};
use crate::signer::Signer;

pub const DEFAULT_RELAYS: [&str; 3] = [
    "wss://relay.damus.io",
    "wss://nos.lol",
    "wss://relay.primal.net",
];

pub enum Outcome {
    SignedIn,
    SignedOut,
    Notice(String),
    Profile(Profile, Vec<String>),
}

pub struct Controller {
    auth: Arc<Auth>,
    rt: tokio::runtime::Runtime,
    timeout: Duration,
    relays: Vec<String>,
    tx: Sender<Outcome>,
    rx: Receiver<Outcome>,
}

impl Controller {
    pub fn new(auth: Auth, timeout: Duration, relays: Vec<String>) -> Result<Controller> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = channel();
        Ok(Controller {
            auth: Arc::new(auth),
            rt,
            timeout,
            relays,
            tx,
            rx,
        })
    }

    pub fn auth(&self) -> &Auth {
        &self.auth
    }

    pub fn qr_text(&self) -> Option<(String, NostrConnectUri, nostr::key::Keys)> {
        let (uri, keys) = Auth::client_flow(&self.relays).ok()?;
        Some((uri.to_string(), uri, keys))
    }

    pub fn session_view(&self) -> Option<SessionView> {
        let s = self.auth.status().ok()?;
        if !s.signed_in {
            return None;
        }
        Some(SessionView {
            method: s.method.unwrap_or_default(),
            npub: s
                .npub
                .unwrap_or_else(|| "key held by the remote signer".to_string()),
        })
    }

    fn signer(&self) -> Result<Box<dyn Signer>> {
        if let Some(s) = self.auth.local_signer()? {
            return Ok(Box::new(s));
        }
        if let Some(s) = self.auth.remote_signer(self.timeout)? {
            return Ok(Box::new(s));
        }
        Err(anyhow!("no signer for this session"))
    }

    pub fn handle(&self, intent: Intent) {
        let auth = self.auth.clone();
        let tx = self.tx.clone();
        let timeout = self.timeout;
        match intent {
            Intent::Nsec(text) => {
                let out = parse_secret_key(&text).and_then(|k| auth.login_local(&k));
                let _ = tx.send(notice_or(out.map(|_| Outcome::SignedIn)));
            }
            Intent::Generate => {
                let _ = tx.send(notice_or(auth.generate().map(|_| Outcome::SignedIn)));
            }
            Intent::Bunker(uri) => {
                self.rt.spawn(async move {
                    let out = auth.login_bunker(&uri, timeout).await;
                    let _ = tx.send(notice_or(out.map(|_| Outcome::SignedIn)));
                });
            }
            Intent::Android => {
                let _ = tx.send(Outcome::Notice(
                    "No Android signer bridge in this build".to_string(),
                ));
            }
            Intent::SignOut => {
                let _ = tx.send(notice_or(auth.logout().map(|_| Outcome::SignedOut)));
            }
            Intent::Reload => {
                let signer = self.signer();
                let relays = self.relays.clone();
                self.rt.spawn(async move {
                    let out = match signer {
                        Ok(s) => load(&*s, &relays, timeout).await,
                        Err(e) => Err(e),
                    };
                    let _ = tx.send(notice_or(out));
                });
            }
            Intent::SaveProfile(profile) => {
                let signer = self.signer();
                let relays = self.relays.clone();
                self.rt.spawn(async move {
                    let out = match signer {
                        Ok(s) => save(&*s, &relays, &profile, timeout).await,
                        Err(e) => Err(e),
                    };
                    let _ = tx.send(notice_or(out));
                });
            }
        }
    }

    pub fn pump(&self, screen: &mut AccountScreen) {
        for intent in std::mem::take(&mut screen.intents) {
            self.handle(intent);
        }
        while let Ok(o) = self.rx.try_recv() {
            match o {
                Outcome::SignedIn => {
                    screen.session = self.session_view();
                    screen.notice.clear();
                    self.handle(Intent::Reload);
                }
                Outcome::SignedOut => {
                    screen.session = None;
                    screen.notice.clear();
                }
                Outcome::Notice(n) => screen.notice = n,
                Outcome::Profile(p, f) => {
                    screen.follows = f;
                    screen.set_profile(p);
                    screen.notice = "Loaded".to_string();
                }
            }
        }
    }
}

fn notice_or(r: Result<Outcome>) -> Outcome {
    match r {
        Ok(o) => o,
        Err(e) => {
            tracing::error!("{e:#}");
            Outcome::Notice(format!("{e:#}"))
        }
    }
}

async fn load(signer: &dyn Signer, relays: &[String], wait: Duration) -> Result<Outcome> {
    let who = signer.public_key().await?;
    let pool = Relays::connect(relays, wait).await?;
    let profile = match pool.profile_event(&who).await? {
        Some(e) => Profile::from_event(&e)?,
        None => Profile::default(),
    };
    let follows = match pool.follows_event(&who).await? {
        Some(e) => account::follows_of(&e).iter().map(npub).collect(),
        None => Vec::new(),
    };
    pool.shutdown().await;
    Ok(Outcome::Profile(profile, follows))
}

async fn save(
    signer: &dyn Signer,
    relays: &[String],
    profile: &Profile,
    wait: Duration,
) -> Result<Outcome> {
    let who: PublicKey = signer.public_key().await?;
    let pool = Relays::connect(relays, wait).await?;
    let base = match pool.profile_event(&who).await? {
        Some(e) => Metadata::from_json(&e.content).unwrap_or_default(),
        None => Metadata::default(),
    };
    let event = account::sign_profile(signer, &base, profile).await?;
    let accepted = pool.publish(&event).await?;
    pool.shutdown().await;
    tracing::info!(event = %event.id, relays = accepted, "profile published");
    Ok(Outcome::Notice(format!(
        "Published {} to {accepted} relays",
        event.id.to_hex()
    )))
}
