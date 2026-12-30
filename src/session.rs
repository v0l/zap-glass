use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use anyhow::{Context, Result};
use nostr::event::{FinalizeUnsignedEvent, Kind};
use nostr::key::PublicKey;
use nostr::nips::nip01::Metadata;
use tokio::task::JoinHandle;

use crate::account::{self, Profile};
use crate::account_screen::{AccountScreen, Field, Intent, SessionView, copy_secret};
use crate::auth::{Auth, parse_secret_key};
use crate::chat::Delivery;
use crate::event_cache::EventCache;
use crate::picker::{PicturePicker, PlatformPicker};
use crate::profile_check::{self, FieldError};
use glasswork::widgets::Id;

const CHECK_DEBOUNCE: Duration = Duration::from_millis(500);
use crate::signer::Signer;

pub enum Outcome {
    SignedIn,
    SignedOut,
    Notice(String),
    Published(String),
    Chat(String),
    Echo(crate::model::RawEvent),
    Resigned(String, crate::model::RawEvent),
    Delivered(String, Delivery),
    Followed(crate::model::RawEvent),
    Zap(ZapUpdate),
    Profile(Profile),
    Picture(Result<String, String>),
    Checked(Field, String, Option<FieldError>),
    Wallet,
    Copied(Id),
    Balance(u64),
    SignupBalance(u64),
    QrEnded(String),
}

#[derive(Clone, Debug)]
pub enum ZapUpdate {
    Working(String),
    Invoice { bolt11: String, sats: u64 },
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct ChatContext {
    pub scope: crate::chat::Scope,
    pub relays: Vec<String>,
    pub lud16: Option<String>,
    pub emoji: Vec<(String, String)>,
    pub about: Option<crate::talk::Subject>,
}

pub struct Controller {
    pub(crate) auth: Arc<Auth>,
    pub(crate) rt: tokio::runtime::Runtime,
    pub(crate) timeout: Duration,
    pub(crate) relay_wait: Duration,
    pub(crate) relays: Vec<String>,
    pub(crate) cache: EventCache,
    pub(crate) live: Mutex<Option<crate::live_session::LiveLink>>,
    qr: Mutex<Option<JoinHandle<()>>>,
    checks: [Mutex<Option<JoinHandle<()>>>; 2],
    pub(crate) picker: Arc<dyn PicturePicker>,
    pub(crate) upload_tx: crate::wake::Outbox<crate::upload_session::Tagged>,
    pub(crate) upload_rx: Receiver<crate::upload_session::Tagged>,
    pub(crate) wake: crate::wake::WakeSlot,
    tx: crate::wake::Outbox<Outcome>,
    rx: Receiver<Outcome>,
    chat_tx: crate::wake::Outbox<Outcome>,
    chat_rx: Receiver<Outcome>,
    list_tx: crate::wake::Outbox<crate::relations::Reply>,
    list_rx: Receiver<crate::relations::Reply>,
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
        let (chat_tx, chat_rx) = channel();
        let (upload_tx, upload_rx) = channel();
        let (list_tx, list_rx) = channel();
        let wake = crate::wake::WakeSlot::new();
        Ok(Controller {
            auth: Arc::new(auth),
            rt,
            timeout,
            relay_wait,
            relays,
            cache: EventCache::none(),
            live: Mutex::new(None),
            qr: Mutex::new(None),
            checks: [Mutex::new(None), Mutex::new(None)],
            picker: Arc::new(PlatformPicker),
            upload_tx: crate::wake::Outbox::new(upload_tx, wake.clone()),
            upload_rx,
            wake: wake.clone(),
            tx: crate::wake::Outbox::new(tx, wake.clone()),
            rx,
            chat_tx: crate::wake::Outbox::new(chat_tx, wake.clone()),
            chat_rx,
            list_tx: crate::wake::Outbox::new(list_tx, wake),
            list_rx,
        })
    }

    pub fn use_cache(&mut self, cache: EventCache) {
        self.cache = cache;
    }

    pub fn set_wake(&self, wake: crate::wake::Wake) {
        self.wake.set(wake);
    }

    pub fn auth(&self) -> &Auth {
        &self.auth
    }

    pub fn start_qr(&self) -> Option<String> {
        self.cancel_qr();
        let (uri, keys) = Auth::client_flow(&self.relays).ok()?;
        let text = Auth::client_link(&uri);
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

    pub fn relays(&self) -> &[String] {
        &self.relays
    }

    pub fn relay_wait(&self) -> Duration {
        self.relay_wait
    }

    pub fn viewer_hex(&self) -> Option<String> {
        self.auth
            .status()
            .ok()?
            .npub
            .and_then(|n| nostr::key::PublicKey::parse(&n).ok().map(|k| k.to_hex()))
    }

    pub fn signed_in(&self) -> bool {
        self.auth.status().map(|s| s.signed_in).unwrap_or(false)
    }

    pub fn has_wallet(&self) -> bool {
        self.auth.nwc().ok().flatten().is_some()
    }

    pub fn open_link(&self, url: &str) -> String {
        match webbrowser::open(url) {
            Ok(()) => String::new(),
            Err(e) => {
                tracing::error!("open a link: {e:#}");
                format!("Could not open the browser: {e}")
            }
        }
    }

    pub fn broadcast(&self, text: String, coordinate: String, mut relays: Vec<String>) {
        let tx = self.chat_tx.clone();
        let wait = self.relay_wait;
        let signer = self.signer();
        for relay in &self.relays {
            if !relays.contains(relay) {
                relays.push(relay.clone());
            }
        }
        self.rt.spawn(async move {
            let out = async {
                let s = signer?;
                let b = crate::chat::note_builder(&text, &coordinate)?;
                let ev = crate::chat::sign_builder(&*s, b).await?;
                tracing::info!(event = %ev.id, "stream shared");
                crate::chat_net::publish(&relays, &ev, wait).await
            }
            .await;
            let _ = tx.send(Outcome::Chat(publish_notice(out)));
        });
    }

    pub fn chat_action(&self, intent: crate::chat_screen::ChatIntent, ctx: ChatContext) {
        use crate::chat_screen::ChatIntent;
        let tx = self.chat_tx.clone();
        let wait = self.relay_wait;
        let timeout = self.timeout;
        let signer = self.signer();
        let nwc = self.auth.nwc().ok().flatten();
        match intent {
            ChatIntent::SetWallet(text) => {
                if let Err(e) = crate::zap::parse_nwc(&text) {
                    let _ = tx.send(Outcome::Chat(format!("{e:#}")));
                    return;
                }
                let auth = self.auth.clone();
                self.rt.spawn(async move {
                    let r = auth.connect_wallet(&text, timeout).await;
                    let _ = tx.send(Outcome::Chat(match r {
                        Ok(()) => "Wallet connected".to_string(),
                        Err(e) => format!("{e:#}"),
                    }));
                });
            }
            ChatIntent::Copy(_) => {}
            ChatIntent::Repost { id, author } => {
                self.rt.spawn(async move {
                    let out = async {
                        let b = crate::chat::repost_builder(&id, &author)?;
                        let ev = crate::chat::sign_builder(&*signer?, b).await?;
                        crate::chat_net::publish(&ctx.relays, &ev, wait).await
                    }
                    .await;
                    let _ = tx.send(Outcome::Chat(publish_notice(out)));
                });
            }
            ChatIntent::Follow { key, on, known } => {
                let own = self.relays.clone();
                self.rt.spawn(async move {
                    let change = crate::lists::ListChange {
                        kind: crate::lists::FOLLOWS,
                        target: key,
                        present: on,
                        create_if_missing: known == 0,
                        fallback: Vec::new(),
                    };
                    let out = async {
                        let s = signer?;
                        match crate::lists::publish(&*s, &own, wait, &change).await? {
                            crate::lists::ListResult::Published { event, .. } => {
                                tracing::info!(on, event = %event.id, "follow list published");
                                let _ = tx.send(Outcome::Followed(crate::fetch::raw(&event)));
                                Ok(Vec::new())
                            }
                            crate::lists::ListResult::NoList => {
                                anyhow::bail!(
                                    "your follow list could not be read, nothing was changed"
                                )
                            }
                            crate::lists::ListResult::Unreadable => {
                                anyhow::bail!("no relay answered, nothing was changed")
                            }
                        }
                    }
                    .await;
                    let _ = tx.send(Outcome::Chat(publish_notice(out)));
                });
            }
            ChatIntent::Send(text) => self.send_message(text, ctx, signer),
            ChatIntent::React {
                id,
                author,
                content,
            } => {
                self.rt.spawn(async move {
                    let out = async {
                        let s = signer?;
                        let b = crate::chat::reaction_builder(&id, &author, &content, &ctx.emoji)?;
                        let ev = crate::chat::sign_builder(&*s, b).await?;
                        crate::chat_net::publish(&ctx.relays, &ev, wait).await
                    }
                    .await;
                    let _ = tx.send(Outcome::Chat(publish_notice(out)));
                });
            }
            ChatIntent::Zap { sats, comment } => {
                let handle = self.rt.handle().clone();
                self.rt.spawn(async move {
                    let update =
                        match run_zap(signer, nwc, ctx, sats, comment, wait, timeout, &tx, handle)
                            .await
                        {
                            Ok(u) => u,
                            Err(e) => {
                                tracing::error!("zap: {e:#}");
                                ZapUpdate::Failed(format!("{e:#}"))
                            }
                        };
                    let _ = tx.send(Outcome::Zap(update));
                });
            }
        }
    }

    fn send_message(&self, text: String, ctx: ChatContext, signer: Result<Box<dyn Signer>>) {
        let tx = self.chat_tx.clone();
        let wait = self.relay_wait;
        let built = (|| {
            let public = self.viewer_hex().context("sign in to chat")?;
            let builder = match &ctx.about {
                Some(about) => crate::chat::comment_builder(about, &text, &ctx.emoji),
                None => crate::chat::message_builder(&ctx.scope, &text, &ctx.emoji),
            }?;
            let mut unsigned = builder.finalize_unsigned(PublicKey::parse(&public)?);
            unsigned.ensure_id();
            anyhow::Ok(unsigned)
        })();
        let unsigned = match built {
            Ok(u) => u,
            Err(e) => {
                let _ = tx.send(Outcome::Chat(publish_notice(Err(e))));
                return;
            }
        };
        let echo = crate::fetch::raw_unsigned(&unsigned);
        let mut id = echo.id.clone();
        let _ = tx.send(Outcome::Echo(echo));
        self.rt.spawn(async move {
            let started = std::time::Instant::now();
            let out = async {
                let ev = signer?.sign_event(unsigned).await?;
                let millis = started.elapsed().as_millis() as u64;
                tracing::info!(event = %ev.id, millis, "chat message signed");
                if ev.id.to_hex() != id {
                    let raw = crate::fetch::raw(&ev);
                    let was = std::mem::replace(&mut id, raw.id.clone());
                    let _ = tx.send(Outcome::Resigned(was, raw));
                }
                let mut accepted = false;
                crate::chat_net::publish_each(&ctx.relays, &ev, wait, |p| {
                    if p.ok && !accepted {
                        accepted = true;
                        let _ = tx.send(Outcome::Delivered(p.event.clone(), Delivery::Sent));
                    }
                })
                .await
            }
            .await;
            if !out.as_ref().is_ok_and(|v| v.iter().any(|p| p.ok)) {
                let _ = tx.send(Outcome::Delivered(id, Delivery::Failed));
            }
            let _ = tx.send(Outcome::Chat(publish_notice(out)));
        });
    }

    pub fn read_lists(&self, viewer: String) {
        let signer = self.signer();
        let cache = self.cache.clone();
        let (relays, wait, tx) = (self.relays.clone(), self.relay_wait, self.list_tx.clone());
        self.rt.spawn(async move {
            let shown = |held| {
                let viewer = viewer.clone();
                let _ = tx.send(crate::relations::Reply::Read { viewer, held });
            };
            let read =
                async { crate::lists::read(signer?.as_ref(), &relays, wait, &cache, shown).await };
            match read.await {
                Ok(()) => {}
                Err(e) => tracing::warn!("own lists not read: {e:#}"),
            }
        });
    }

    pub fn change_list(&self, viewer: String, change: crate::lists::ListChange) {
        let signer = self.signer();
        let (relays, wait, tx) = (self.relays.clone(), self.relay_wait, self.list_tx.clone());
        self.rt.spawn(async move {
            let publish =
                async { crate::lists::publish(signer?.as_ref(), &relays, wait, &change).await };
            let result = publish.await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(crate::relations::Reply::Changed {
                viewer,
                change,
                result,
            });
        });
    }

    pub fn list_replies(&self) -> impl Iterator<Item = crate::relations::Reply> {
        self.list_rx.try_iter()
    }

    pub fn pump_chat(&self, screen: &mut crate::chat_screen::ChatScreen) {
        use crate::chat_screen::ZapState;
        screen.signed_in = self.signed_in();
        screen.wallet = self.has_wallet();
        while let Ok(o) = self.chat_rx.try_recv() {
            match o {
                Outcome::Chat(n) => screen.notice = n,
                Outcome::Echo(e) => screen.log.echo(&e),
                Outcome::Resigned(was, e) => screen.log.resign(&was, &e),
                Outcome::Delivered(id, state) => screen.log.delivered(&id, state),
                Outcome::Followed(list) => screen.followed = Some(list),
                Outcome::Zap(u) => {
                    screen.zap.state = match u {
                        ZapUpdate::Working(s) => ZapState::Working(s),
                        ZapUpdate::Invoice { bolt11, sats } => ZapState::Invoice { bolt11, sats },
                        ZapUpdate::Done(s) => ZapState::Done(s),
                        ZapUpdate::Failed(s) => ZapState::Failed(s),
                    }
                }
                _ => {}
            }
        }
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
            Intent::Copy(id, text) => {
                let _ = tx.send(self.copied(id, &text));
            }
            Intent::CopySecret => {
                let out = auth.local_nsec().and_then(|n| {
                    n.ok_or_else(|| anyhow::anyhow!("this login has no private key here"))
                });
                let outcome = match out {
                    Ok(nsec) => self.copied(copy_secret(), &nsec),
                    Err(e) => Outcome::Notice(format!("{e:#}")),
                };
                let _ = tx.send(outcome);
            }
            Intent::Wallet(text) => {
                self.rt.spawn(async move {
                    let out = auth.connect_wallet(&text, timeout).await;
                    let _ = tx.send(notice_or(out.map(|_| Outcome::Wallet)));
                });
            }
            Intent::Check(field, value) => self.check(field, value),
            Intent::PickPicture => {
                let signer = self.signer();
                let relays = self.relays.clone();
                let wait = self.relay_wait;
                let cache = self.cache.clone();
                let picking = self.picker.pick();
                self.rt.spawn(async move {
                    let out: Result<Option<String>> = async {
                        let Some(data) = picking.await? else {
                            return Ok(None);
                        };
                        let signer = Arc::from(signer?);
                        crate::media::upload_picture(
                            signer, &relays, &cache, None, data, wait, timeout,
                        )
                        .await
                        .map(Some)
                    }
                    .await;
                    match out {
                        Ok(Some(url)) => {
                            let _ = tx.send(Outcome::Picture(Ok(url)));
                        }
                        Ok(None) => {}
                        Err(e) => {
                            tracing::error!("picture upload: {e:#}");
                            let _ = tx.send(Outcome::Picture(Err(format!("{e:#}"))));
                        }
                    }
                });
            }
            Intent::RemoveWallet => {
                let out = auth.clear_nwc();
                let _ = tx.send(notice_or(out.map(|_| Outcome::Wallet)));
            }
            Intent::SignOut => {
                let _ = tx.send(notice_or(auth.logout().map(|_| Outcome::SignedOut)));
            }
            Intent::Reload => {
                self.load_balance();
                let signer = self.signer();
                let relays = self.relays.clone();
                let wait = self.relay_wait;
                let cache = self.cache.clone();
                self.rt.spawn(async move {
                    let asked = async { load(&*signer?, &relays, wait, &cache, &tx).await };
                    if let Err(e) = asked.await {
                        let _ = tx.send(notice_or(Err(e)));
                    }
                });
            }
            Intent::SignupProfile(profile) => {
                let signer = self.signer();
                let relays = self.relays.clone();
                let wait = self.relay_wait;
                self.rt.spawn(async move {
                    let address = profile.lud16.clone();
                    let checked = tokio::task::spawn_blocking(move || {
                        crate::profile_check::check_lud16(&address, wait)
                    })
                    .await;
                    let out = match (checked, signer) {
                        (Ok(Some(_)), _) => Ok(Outcome::Notice(
                            "Hmm, your lightning address looks wrong".to_string(),
                        )),
                        (Err(e), _) => Err(e.into()),
                        (Ok(None), Ok(s)) => save(&*s, &relays, &profile, wait).await,
                        (Ok(None), Err(e)) => Err(e),
                    };
                    let _ = tx.send(notice_or(out));
                });
            }
            Intent::SignupBalance => {
                let Some((api, _)) = self.live_parts() else {
                    return;
                };
                let signer = self.signer();
                self.rt.spawn(async move {
                    let info = async { api.account(&*signer?).await }.await;
                    match info {
                        Ok(a) => {
                            let sats = u64::try_from(a.balance).unwrap_or(0);
                            let _ = tx.send(Outcome::SignupBalance(sats));
                        }
                        Err(e) => tracing::warn!("free streaming balance: {e:#}"),
                    }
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

    pub fn set_picker(&mut self, picker: Arc<dyn PicturePicker>) {
        self.picker = picker;
    }

    fn check(&self, field: Field, value: String) {
        let Ok(mut slot) = self.checks[field as usize].lock() else {
            return;
        };
        if let Some(old) = slot.take() {
            old.abort();
        }
        let tx = self.tx.clone();
        let wait = self.relay_wait;
        let signer = self.signer();
        *slot = Some(self.rt.spawn(async move {
            tokio::time::sleep(CHECK_DEBOUNCE).await;
            let who = match (field, signer) {
                (Field::Nip05, Ok(s)) => s.public_key().await.ok(),
                _ => None,
            };
            let text = value.clone();
            let verdict = tokio::task::spawn_blocking(move || match field {
                Field::Nip05 => who.and_then(|w| profile_check::check_nip05(&text, &w, wait)),
                Field::Lud16 => profile_check::check_lud16(&text, wait),
            })
            .await;
            match verdict {
                Ok(error) => {
                    let _ = tx.send(Outcome::Checked(field, value, error));
                }
                Err(e) => tracing::error!("profile check: {e}"),
            }
        }));
    }

    fn copied(&self, id: Id, text: &str) -> Outcome {
        match self.copy_text(text) {
            done if done == crate::live_session::COPIED => Outcome::Copied(id),
            problem => Outcome::Notice(problem),
        }
    }

    fn load_balance(&self) {
        let Some(text) = self.auth.nwc().ok().flatten() else {
            return;
        };
        let tx = self.tx.clone();
        let timeout = self.timeout;
        self.rt.spawn(async move {
            let out =
                async { crate::zap::balance_sats(crate::zap::parse_nwc(&text)?, timeout).await };
            let _ = tx.send(notice_or(out.await.map(Outcome::Balance)));
        });
    }

    pub fn pump(&self, screen: &mut AccountScreen) {
        for intent in std::mem::take(&mut screen.intents) {
            self.handle(intent);
        }
        while let Ok(o) = self.rx.try_recv() {
            match o {
                Outcome::SignedIn => {
                    self.cancel_qr();
                    screen.login.qr = None;
                    screen.session = self.session_view();
                    screen.notice.clear();
                    self.handle(Intent::Reload);
                }
                Outcome::SignedOut => {
                    screen.session = None;
                    screen.upload_error = None;
                    screen.field_errors = [None; 2];
                    screen.notice.clear();
                }
                Outcome::Notice(n) => screen.notice = n,
                Outcome::Copied(id) => {
                    screen.notice.clear();
                    screen.copied = Some(id);
                }
                Outcome::Wallet => {
                    screen.notice.clear();
                    screen.wallet = self.has_wallet();
                    screen.balance_sats = None;
                    self.load_balance();
                }
                Outcome::Balance(sats) => screen.balance_sats = Some(sats),
                Outcome::SignupBalance(sats) => screen.login.free_sats = sats,
                Outcome::Picture(Ok(url)) => {
                    screen.upload_error = None;
                    screen.profile.picture = url;
                }
                Outcome::Picture(Err(e)) => screen.upload_error = Some(e),
                Outcome::Checked(field, value, error) => screen.checked(field, &value, error),
                Outcome::Chat(_)
                | Outcome::Echo(_)
                | Outcome::Resigned(..)
                | Outcome::Delivered(..)
                | Outcome::Followed(_)
                | Outcome::Zap(_) => {}
                Outcome::QrEnded(n) => {
                    screen.login.qr = None;
                    screen.login.qr_dismissed = true;
                    screen.notice = n;
                }
                Outcome::Published(n) => {
                    screen.notice = n;
                    if screen.login.published() {
                        screen.notice.clear();
                        match self.auth.local_nsec() {
                            Ok(Some(nsec)) => {
                                screen.login.key_hint = Some(crate::login_screen::key_hint(&nsec));
                            }
                            Ok(None) => tracing::warn!("sign up finished with no local key"),
                            Err(e) => {
                                tracing::error!("reading the new key: {e:#}");
                                screen.notice = format!("{e:#}");
                            }
                        }
                    }
                }
                Outcome::Profile(p) => {
                    if !screen.login.signing_up() {
                        screen.set_profile(p);
                    }
                }
            }
        }
    }
}

fn publish_notice(r: Result<Vec<crate::chat_net::PublishResult>>) -> String {
    match r {
        Ok(v) if v.iter().any(|p| p.ok) => String::new(),
        Ok(v) => format!(
            "No relay accepted it: {}",
            v.first().map(|p| p.detail.clone()).unwrap_or_default()
        ),
        Err(e) => {
            tracing::error!("{e:#}");
            format!("{e:#}")
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_zap(
    signer: Result<Box<dyn Signer>>,
    nwc: Option<String>,
    ctx: ChatContext,
    sats: u64,
    comment: String,
    wait: Duration,
    timeout: Duration,
    tx: &crate::wake::Outbox<Outcome>,
    handle: tokio::runtime::Handle,
) -> Result<ZapUpdate> {
    let signer = signer?;
    let lud16 = ctx
        .lud16
        .clone()
        .ok_or_else(|| anyhow::anyhow!("the streamer has no lightning address on their profile"))?;
    let msat = crate::zap::sats_to_msat(sats)?;
    let _ = tx.send(Outcome::Zap(ZapUpdate::Working(
        "Asking the wallet for an invoice".to_string(),
    )));
    let host = PublicKey::parse(&ctx.scope.host)?;
    let target = crate::zap::ZapTarget {
        recipient: host,
        coordinate: match &ctx.about {
            Some(about) => about
                .address()
                .and_then(|a| nostr::nips::nip01::Coordinate::parse(a).ok()),
            None => nostr::nips::nip01::Coordinate::parse(&ctx.scope.coordinate).ok(),
        },
        event: ctx
            .about
            .as_ref()
            .filter(|about| about.address().is_none())
            .and_then(|about| nostr::event::EventId::parse(&about.id).ok()),
        pay: lud16.clone(),
        relays: ctx.relays.clone(),
    };
    let (url, pay) = {
        let l = lud16.clone();
        handle
            .spawn_blocking(move || crate::zap::resolve(&l, timeout))
            .await??
    };
    let plan = crate::zap::plan(&target, msat, &comment, Some(&url));
    let request = crate::zap::sign_request(&*signer, &plan, &target).await?;
    let results = crate::chat_net::publish(&ctx.relays, &request, wait)
        .await
        .unwrap_or_default();
    tracing::info!(kind = 9734, event = %request.id.to_hex(), relays = results.len(), "zap request signed");
    let info = handle
        .spawn_blocking(move || crate::zap::request_invoice(&pay, msat, &request, timeout))
        .await??;
    match nwc {
        Some(text) => {
            let _ = tx.send(Outcome::Zap(ZapUpdate::Working(
                "Paying with your wallet".to_string(),
            )));
            let uri = crate::zap::parse_nwc(&text)?;
            crate::zap::pay_with_nwc(uri, &info.bolt11, timeout).await?;
            Ok(ZapUpdate::Done(format!("Sent {sats} sats")))
        }
        None => Ok(ZapUpdate::Invoice {
            bolt11: info.bolt11,
            sats,
        }),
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

async fn load(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    cache: &EventCache,
    tx: &crate::wake::Outbox<Outcome>,
) -> Result<()> {
    let who = signer.public_key().await?;
    let filters = account::newest_of(&who, Kind::Metadata);
    let mut reading = crate::feed::read(relays, filters, wait, cache);
    let mut found = false;
    while let Some(e) = reading.newer().await {
        found = true;
        let _ = tx.send(notice_or(Profile::from_event(&e).map(Outcome::Profile)));
    }
    if !found {
        let _ = tx.send(Outcome::Profile(Profile::default()));
    }
    Ok(())
}

async fn save(
    signer: &dyn Signer,
    relays: &[String],
    profile: &Profile,
    wait: Duration,
) -> Result<Outcome> {
    let who: PublicKey = signer.public_key().await?;
    let held = account::newest_everywhere(&who, Kind::Metadata, relays, wait).await?;
    let base = match held {
        Some(e) => Metadata::from_json(&e.content).unwrap_or_default(),
        None => Metadata::default(),
    };
    let event = account::sign_profile(signer, &base, profile).await?;
    let sent = crate::chat_net::publish(relays, &event, wait).await?;
    let accepted = sent.iter().filter(|p| p.ok).count();
    if accepted == 0 {
        anyhow::bail!("no relay accepted the profile");
    }
    tracing::info!(event = %event.id, relays = accepted, "profile published");
    Ok(Outcome::Published(format!(
        "Published {} to {accepted} relays",
        event.id.to_hex()
    )))
}
