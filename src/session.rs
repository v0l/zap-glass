use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::Result;
use nostr::key::PublicKey;
use nostr::nips::nip01::Metadata;
use tokio::task::JoinHandle;

use crate::account::{self, Profile, Relays};
use crate::account_screen::{AccountScreen, Intent, SessionView};
use crate::auth::{Auth, npub, parse_secret_key};
use crate::signer::Signer;

pub enum Outcome {
    SignedIn,
    SignedOut,
    Notice(String),
    Profile(Profile, Vec<String>),
    QrEnded(String),
}

pub struct Controller {
    pub(crate) auth: Arc<Auth>,
    pub(crate) rt: tokio::runtime::Runtime,
    pub(crate) timeout: Duration,
    pub(crate) relay_wait: Duration,
    pub(crate) relays: Vec<String>,
    pub(crate) live: Mutex<Option<crate::live_session::LiveLink>>,
    qr: Mutex<Option<JoinHandle<()>>>,
    tx: Sender<Outcome>,
    rx: Receiver<Outcome>,
}

impl Controller {
    pub fn new(
        auth: Auth,
        timeout: Duration,
        relay_wait: Duration,
        relays: Vec<String>,
    ) -> Result<Controller> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (tx, rx) = channel();
        Ok(Controller {
            auth: Arc::new(auth),
            rt,
            timeout,
            relay_wait,
            relays,
            live: Mutex::new(None),
            qr: Mutex::new(None),
            tx,
            rx,
        })
    }

    pub fn auth(&self) -> &Auth {
        &self.auth
    }

    pub fn start_qr(&self) -> Option<String> {
        self.cancel_qr();
        let (uri, keys) = Auth::client_flow(&self.relays).ok()?;
        let text = uri.to_string();
        let auth = self.auth.clone();
        let tx = self.tx.clone();
        let timeout = self.timeout;
        let handle = self.rt.spawn(async move {
            let out = match auth.finish_client_flow(uri, keys, timeout).await {
                Ok(_) => Outcome::SignedIn,
                Err(e) => {
                    tracing::warn!("qr login ended: {e:#}");
                    Outcome::QrEnded(format!("{e:#}"))
                }
            };
            let _ = tx.send(out);
        });
        if let Ok(mut slot) = self.qr.lock() {
            *slot = Some(handle);
        }
        Some(text)
    }

    pub fn cancel_qr(&self) -> bool {
        let Ok(mut slot) = self.qr.lock() else {
            return false;
        };
        match slot.take() {
            Some(h) => {
                let live = !h.is_finished();
                h.abort();
                live
            }
            None => false,
        }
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

    pub(crate) fn signer(&self) -> Result<Box<dyn Signer>> {
        self.auth.signer(self.timeout)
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
                self.rt.spawn(async move {
                    let out = auth.login_nip55("", timeout).await;
                    let _ = tx.send(notice_or(out.map(|_| Outcome::SignedIn)));
                });
            }
            Intent::SignOut => {
                let _ = tx.send(notice_or(auth.logout().map(|_| Outcome::SignedOut)));
            }
            Intent::Reload => {
                let signer = self.signer();
                let relays = self.relays.clone();
                let wait = self.relay_wait;
                self.rt.spawn(async move {
                    let out = match signer {
                        Ok(s) => load(&*s, &relays, wait).await,
                        Err(e) => Err(e),
                    };
                    let _ = tx.send(notice_or(out));
                });
            }
            Intent::SaveProfile(profile) => {
                let signer = self.signer();
                let relays = self.relays.clone();
                let wait = self.relay_wait;
                self.rt.spawn(async move {
                    let out = match signer {
                        Ok(s) => save(&*s, &relays, &profile, wait).await,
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
                    self.cancel_qr();
                    screen.qr = None;
                    screen.session = self.session_view();
                    screen.notice.clear();
                    self.handle(Intent::Reload);
                }
                Outcome::SignedOut => {
                    screen.session = None;
                    screen.notice.clear();
                }
                Outcome::Notice(n) => screen.notice = n,
                Outcome::QrEnded(n) => {
                    screen.qr = None;
                    screen.qr_dismissed = true;
                    screen.notice = n;
                }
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
