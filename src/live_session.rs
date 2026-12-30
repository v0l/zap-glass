use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::event::{EventBuilder, Kind, Tag};
use nostr::filter::{Filter, SingleLetterTag};
use nostr::key::PublicKey;
use zap_stream_api_common::{ForwardRequest, PatchAccount};

use crate::account::Profile;
use crate::chat_screen::ZapState;
use crate::dashboard_editor::{self as editor, EditorIntent, EditorNews, Mode};
use crate::dashboard_settings::{SettingsOutcome, run_settings};
use crate::dashboard_wallet::{HistoryRow, PANEL_ROWS, RowWhat};
use crate::event_cache::EventCache;
use crate::feed;
use crate::live_api::LiveApi;
use crate::live_dashboard::Modal;
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::live_stream::{Current, RAID_KIND, StreamState, ended_tags, raid_tags, stream_state};
use crate::model::Provider;
use crate::model::{LIVE_EVENT_KIND, RawEvent};
use crate::providers_page::{Info, ProvidersScreen, api_base};
use crate::session::Controller;
use crate::signer::Signer;

pub const COPIED: &str = "Copied";

pub enum LiveOutcome {
    Account(AccountView),
    Notice(String),
    Invoice(String),
    TopupPaid,
    TopupFailed(String),
    History(u32, Vec<HistoryRow>),
    Names(HashMap<String, String>),
    CanWithdraw(bool),
    Withdrawn,
    WithdrawFailed(String),
    Goal(String),
    Stream(std::time::Instant, Box<StreamState>),
    Settings(SettingsOutcome),
    Editor(EditorNews),
}

pub struct LiveLink {
    api: Arc<LiveApi>,
    timeout: Duration,
    pub clipboard: Arc<dyn crate::clipboard::ClipboardSink>,
    tx: crate::wake::Outbox<LiveOutcome>,
    rx: Mutex<Receiver<LiveOutcome>>,
}

impl Controller {
    pub fn configure_live(&self, api_url: &str, timeout: Duration) {
        self.configure_live_with(api_url, timeout, crate::clipboard::platform_sink());
    }

    pub fn configure_live_with(
        &self,
        api_url: &str,
        timeout: Duration,
        clipboard: Arc<dyn crate::clipboard::ClipboardSink>,
    ) {
        let (tx, rx) = channel();
        if let Ok(mut slot) = self.live.lock() {
            *slot = Some(LiveLink {
                api: Arc::new(LiveApi::new(api_url, timeout)),
                timeout,
                clipboard,
                tx: crate::wake::Outbox::new(tx, self.wake.clone()),
                rx: Mutex::new(rx),
            });
        }
    }

    pub fn use_live_api(&self, api_url: &str) {
        if let Ok(mut slot) = self.live.lock()
            && let Some(l) = slot.as_mut()
        {
            l.api = Arc::new(LiveApi::new(api_url, l.timeout));
        }
    }

    pub(crate) fn live_parts(&self) -> Option<(Arc<LiveApi>, crate::wake::Outbox<LiveOutcome>)> {
        let slot = self.live.lock().ok()?;
        let l = slot.as_ref()?;
        Some((l.api.clone(), l.tx.clone()))
    }

    pub fn pump_providers(&self, screen: &mut ProvidersScreen, providers: &[Provider]) {
        let Some((base, timeout)) = self
            .live
            .lock()
            .ok()
            .and_then(|slot| slot.as_ref().map(|l| (l.api.base().to_string(), l.timeout)))
        else {
            return;
        };
        screen.current = base;
        if self.session_view().is_none() {
            return;
        }
        for p in providers {
            if p.trusted() && !screen.info.contains_key(&p.coordinate) {
                screen.intents.push(p.coordinate.clone());
            }
        }
        for coordinate in std::mem::take(&mut screen.intents) {
            let Some(p) = providers.iter().find(|p| p.coordinate == coordinate) else {
                continue;
            };
            screen.info.insert(coordinate.clone(), Info::Loading);
            let api = LiveApi::new(api_base(&p.url), timeout);
            let signer = self.signer();
            let tx = screen.outbox(self.wake.clone());
            self.rt.spawn(async move {
                let started = std::time::Instant::now();
                let result = async {
                    let info = api.account(&*signer?).await?;
                    anyhow::Ok(Box::new(AccountView::from(&info)))
                }
                .await;
                let ms = started.elapsed().as_millis() as u64;
                match &result {
                    Ok(_) => tracing::info!(api = api.base(), ms, "provider info loaded"),
                    Err(e) => tracing::warn!(api = api.base(), ms, "provider info: {e:#}"),
                }
                let _ = tx.send((coordinate, result.map_err(|e| format!("{e:#}"))));
            });
        }
    }

    pub fn live_handle(&self, intent: LiveIntent) {
        let Some((api, tx)) = self.live_parts() else {
            return;
        };
        let signer = self.signer();
        let relays = self.relays.clone();
        let wait = self.relay_wait;
        let cache = self.cache.clone();
        let timeout = self.timeout;
        let nwc = self.auth.nwc().ok().flatten();
        self.rt.spawn(async move {
            let signer = match signer {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(LiveOutcome::Notice(format!("{e:#}")));
                    return;
                }
            };
            let failed: fn(String) -> LiveOutcome = match &intent {
                LiveIntent::Topup(_) => LiveOutcome::TopupFailed,
                LiveIntent::Withdraw { .. } => LiveOutcome::WithdrawFailed,
                _ => LiveOutcome::Notice,
            };
            let out = match intent {
                LiveIntent::Topup(sats) => topup(&api, &*signer, sats, nwc, timeout, &tx).await,
                LiveIntent::Withdraw { destination, sats } => {
                    withdraw(&api, &*signer, destination, sats, timeout).await
                }
                other => run_intent(&api, &*signer, &relays, (wait, &cache), &tx, other).await,
            };
            for o in out.unwrap_or_else(|e| {
                tracing::error!("{e:#}");
                vec![failed(format!("{e:#}"))]
            }) {
                let _ = tx.send(o);
            }
        });
    }

    fn editor_handle(&self, intent: EditorIntent, searches: Arc<AtomicU64>) {
        let Some((api, tx)) = self.live_parts() else {
            return;
        };
        let signer = self.signer();
        let relays = self.relays.clone();
        let (wait, timeout) = (self.relay_wait, self.timeout);
        let cache = self.cache.clone();
        let picking = matches!(intent, EditorIntent::Upload).then(|| self.picker.clone().pick());
        let ticket = searches.load(Ordering::SeqCst);
        self.rt.spawn(async move {
            let news = |n: EditorNews| {
                let _ = tx.send(LiveOutcome::Editor(n));
            };
            let signer: Arc<dyn Signer> = match signer {
                Ok(s) => Arc::from(s),
                Err(e) => {
                    tracing::error!("stream editor: {e:#}");
                    news(EditorNews::Failed(format!("{e:#}")));
                    return;
                }
            };
            match intent {
                EditorIntent::Goals => {
                    let shown = |goals| news(EditorNews::Goals(goals));
                    if let Err(e) = editor::goals(&*signer, &relays, wait, &cache, shown).await {
                        tracing::warn!("goals: {e:#}");
                    }
                }
                EditorIntent::Game(id) => match editor::game(&api, &*signer, &id).await {
                    Ok(game) => news(EditorNews::Game(game)),
                    Err(e) => tracing::warn!("category: {e:#}"),
                },
                EditorIntent::Search(query) => {
                    tokio::time::sleep(editor::SEARCH_PAUSE).await;
                    if searches.load(Ordering::SeqCst) != ticket {
                        return;
                    }
                    let mut games = editor::internal_games(&query);
                    match editor::search_games(&api, &*signer, &query).await {
                        Ok(found) => games.extend(found),
                        Err(e) => tracing::warn!("category search: {e:#}"),
                    }
                    news(EditorNews::Games(query, games));
                }
                EditorIntent::Upload => {
                    let sent = async {
                        let picked = match picking {
                            Some(p) => p.await?,
                            None => None,
                        };
                        let Some(data) = picked else {
                            return Ok(String::new());
                        };
                        editor::upload_cover(
                            signer.clone(),
                            &relays,
                            (wait, &cache),
                            None,
                            data,
                            timeout,
                        )
                        .await
                    };
                    let out: Result<String> = sent.await;
                    match out {
                        Ok(url) if url.is_empty() => news(EditorNews::UploadFailed(String::new())),
                        Ok(url) => news(EditorNews::Image(url)),
                        Err(e) => {
                            tracing::error!("cover upload: {e:#}");
                            news(EditorNews::UploadFailed(format!("{e:#}")));
                        }
                    }
                }
                EditorIntent::Save {
                    mut draft,
                    mode,
                    provider_id,
                } => {
                    let out: Result<()> = async {
                        if let Some(id) = editor::make_goal(&*signer, &relays, wait, &draft).await?
                        {
                            news(EditorNews::GoalMade(id.clone()));
                            draft.goal = id;
                        }
                        let prior = match &mode {
                            Mode::Provider => {
                                let id = provider_id.as_deref();
                                editor::patch_stream(&api, &*signer, &draft, id).await?;
                                news(EditorNews::Saved);
                                for o in refreshed(
                                    &api,
                                    &*signer,
                                    &relays,
                                    (wait, &cache),
                                    &tx,
                                    Some("Saved"),
                                )
                                .await?
                                {
                                    let _ = tx.send(o);
                                }
                                return Ok(());
                            }
                            Mode::New => None,
                            Mode::Manual(e) => Some(&**e),
                        };
                        let event =
                            editor::publish_stream(&*signer, &relays, wait, &draft, prior).await?;
                        news(EditorNews::Published(crate::fetch::raw(&event)));
                        Ok(())
                    }
                    .await;
                    if let Err(e) = out {
                        tracing::error!("stream editor: {e:#}");
                        news(EditorNews::Failed(format!("{e:#}")));
                    }
                }
            }
        });
    }

    pub fn copy_text(&self, text: &str) -> String {
        let Ok(slot) = self.live.lock() else {
            return String::new();
        };
        let Some(link) = slot.as_ref() else {
            return String::new();
        };
        if !link.clipboard.available() {
            return "No clipboard on this device, select the value and copy it by hand".to_string();
        }
        match link.clipboard.set(text) {
            Ok(()) => COPIED.to_string(),
            Err(e) => {
                tracing::warn!(error = %e, "clipboard set failed");
                format!("{e:#}")
            }
        }
    }

    pub fn pump_live(&self, screen: &mut LiveScreen) {
        screen.signed_in = self.session_view().is_some();
        if screen.signed_in && !screen.requested {
            screen.requested = true;
            self.live_handle(LiveIntent::Refresh);
        }
        if !screen.signed_in {
            screen.requested = false;
            screen.account = None;
            screen.wallet = Default::default();
            screen.current = None;
            screen.live_streams.clear();
            screen.editor = Default::default();
        }
        for intent in std::mem::take(&mut screen.intents) {
            if let LiveIntent::Copy(text) = &intent {
                screen.notice = self.copy_text(text);
                continue;
            }
            if let LiveIntent::Editor(editor) = intent {
                self.editor_handle(editor, screen.editor.searches());
                continue;
            }
            self.live_handle(intent);
        }
        let outcomes: Vec<LiveOutcome> = {
            let Ok(slot) = self.live.lock() else { return };
            let Some(link) = slot.as_ref() else { return };
            let Ok(rx) = link.rx.lock() else { return };
            std::iter::from_fn(|| rx.try_recv().ok()).collect()
        };
        for o in outcomes {
            match o {
                LiveOutcome::Account(a) => {
                    screen.notice.clear();
                    screen.set_account(a);
                }
                LiveOutcome::Notice(n) => screen.notice = n,
                LiveOutcome::Invoice(pr) => {
                    if matches!(screen.wallet.topup.state, ZapState::Working(_)) {
                        let sats = screen.wallet.topup.sats;
                        screen.wallet.topup.state = ZapState::Invoice { bolt11: pr, sats };
                    }
                    screen.notice.clear();
                }
                LiveOutcome::TopupPaid => {
                    screen.wallet.topup.state = ZapState::Choose;
                    self.live_handle(LiveIntent::Refresh);
                }
                LiveOutcome::TopupFailed(e) => screen.wallet.topup.state = ZapState::Failed(e),
                LiveOutcome::History(limit, rows) => {
                    if limit == PANEL_ROWS {
                        screen.wallet.history = Some(rows);
                    } else {
                        screen.wallet.all = Some(rows);
                    }
                }
                LiveOutcome::Names(names) => screen.wallet.names.extend(names),
                LiveOutcome::CanWithdraw(yes) => screen.wallet.can_withdraw = yes,
                LiveOutcome::Withdrawn => {
                    screen.wallet.withdrawing = false;
                    if screen.modal == Some(Modal::Withdraw) {
                        screen.modal = None;
                    }
                    self.live_handle(LiveIntent::Refresh);
                }
                LiveOutcome::WithdrawFailed(e) => {
                    screen.wallet.withdrawing = false;
                    screen.wallet.error = e;
                }
                LiveOutcome::Goal(id) => {
                    screen.form.goal = id;
                    screen.queue_fill();
                    self.live_handle(LiveIntent::Save(screen.form.clone()));
                }
                LiveOutcome::Stream(asked, state) => {
                    if screen.state_asked.is_none_or(|at| at <= asked) {
                        screen.state_asked = Some(asked);
                        screen.show_state(*state);
                    }
                }
                LiveOutcome::Settings(o) => screen.settings_outcome(o),
                LiveOutcome::Editor(news) => screen.editor_news(news),
            }
        }
    }
}

async fn refreshed(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    (wait, cache): (Duration, &EventCache),
    tx: &crate::wake::Outbox<LiveOutcome>,
    notice: Option<&str>,
) -> Result<Vec<LiveOutcome>> {
    let started = std::time::Instant::now();
    let info = api.account(signer).await?;
    let view = AccountView::from(&info);
    let _ = tx.send(LiveOutcome::Account(view));
    if let Some(n) = notice {
        let _ = tx.send(LiveOutcome::Notice(n.to_string()));
    }
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(ms, "live account delivered");
    let _ = tx.send(LiveOutcome::CanWithdraw(api.supports_withdraw().await));
    let shown = |state| {
        let _ = tx.send(LiveOutcome::Stream(started, Box::new(state)));
    };
    let (rows, state) = tokio::join!(
        history(api, signer, relays, (wait, cache), tx, PANEL_ROWS),
        follow_own_stream(signer, relays, (wait, cache), shown),
    );
    if let Err(e) = rows {
        tracing::warn!("history: {e:#}");
    }
    if let Err(e) = state {
        tracing::warn!("own stream: {e:#}");
    }
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(ms, "live stream state loaded");
    Ok(Vec::new())
}

async fn history(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    (wait, cache): (Duration, &EventCache),
    tx: &crate::wake::Outbox<LiveOutcome>,
    limit: u32,
) -> Result<()> {
    let reply = api.history(signer, 0, limit).await?;
    let rows: Vec<HistoryRow> = reply.items.iter().map(HistoryRow::of).collect();
    let senders: Vec<PublicKey> = rows
        .iter()
        .filter_map(|r| match &r.what {
            RowWhat::Zap { from, .. } => PublicKey::parse(from).ok(),
            _ => None,
        })
        .collect();
    let _ = tx.send(LiveOutcome::History(limit, rows));
    if senders.is_empty() {
        return Ok(());
    }
    let filter = Filter::new().kind(Kind::Metadata).authors(senders);
    let mut reading = feed::read(relays, vec![filter], wait, cache);
    while let Some(e) = reading.newer().await {
        if let Ok(profile) = Profile::from_event(&e)
            && !profile.name.is_empty()
        {
            let named = [(e.pubkey.to_hex(), profile.name)].into();
            let _ = tx.send(LiveOutcome::Names(named));
        }
    }
    Ok(())
}

async fn topup(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    sats: u64,
    nwc: Option<String>,
    timeout: Duration,
    tx: &crate::wake::Outbox<LiveOutcome>,
) -> Result<Vec<LiveOutcome>> {
    let invoice = api.topup(signer, sats).await?.pr;
    if let Some(wallet) = nwc
        && crate::zap::invoice_matches(&invoice, sats) == Some(true)
    {
        let _ = tx.send(LiveOutcome::Notice("Paying with your wallet".to_string()));
        let paid = async {
            let uri = crate::zap::parse_nwc(&wallet)?;
            crate::zap::pay_with_nwc(uri, &invoice, timeout).await
        };
        match paid.await {
            Ok(()) => return Ok(vec![LiveOutcome::TopupPaid]),
            Err(e) => tracing::warn!("topup wallet payment: {e:#}"),
        }
    }
    Ok(vec![LiveOutcome::Invoice(invoice)])
}

async fn withdraw(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    destination: String,
    sats: u64,
    timeout: Duration,
) -> Result<Vec<LiveOutcome>> {
    let invoice = if !destination.starts_with("lnbc") && sats > 1 {
        tokio::task::spawn_blocking(move || {
            crate::zap::invoice_for(&destination, sats, "Withdrawal from zap.stream", timeout)
        })
        .await??
    } else {
        destination
    };
    let reply = api.withdraw(signer, &invoice).await?;
    if !reply.preimage.is_empty() {
        return Ok(vec![LiveOutcome::Withdrawn]);
    }
    Err(anyhow!(reply.error.unwrap_or_else(|| {
        "the server did not pay the invoice".to_string()
    })))
}

async fn follow_own_stream(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    (wait, cache): (Duration, &EventCache),
    mut each: impl FnMut(StreamState),
) -> Result<StreamState> {
    let who = signer.public_key().await?;
    let filter = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .custom_tag(SingleLetterTag::from_char('p').unwrap(), who.to_hex())
        .limit(20);
    let own = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .author(who)
        .limit(20);
    let who = who.to_hex();
    let mut reading = feed::read(relays, vec![filter, own], wait, cache);
    let mut events: Vec<RawEvent> = Vec::new();
    while let Some(e) = reading.newer().await {
        events.push(crate::fetch::raw(&e));
        each(stream_state(&events, &who));
    }
    if events.is_empty() {
        each(stream_state(&events, &who));
    }
    Ok(stream_state(&events, &who))
}

pub async fn own_stream(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
) -> Result<StreamState> {
    follow_own_stream(signer, relays, (wait, &EventCache::none()), |_| {}).await
}

async fn publish(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    kind: u16,
    content: &str,
    tags: &[Vec<String>],
) -> Result<String> {
    let tags = tags
        .iter()
        .map(|t| Tag::parse(t.iter().map(String::as_str)))
        .collect::<Result<Vec<_>, _>>()?;
    let builder = EventBuilder::new(Kind::Custom(kind), content).tags(tags);
    let event = editor::send(signer, relays, wait, builder).await?;
    Ok(event.id.to_hex())
}

fn with_relays(relays: &[String], more: &[String]) -> Vec<String> {
    let mut all = relays.to_vec();
    all.extend(more.iter().filter(|r| !relays.contains(r)).cloned());
    all
}

pub async fn end_stream(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    event: &RawEvent,
) -> Result<String> {
    let own = crate::model::Stream::from_event(event)
        .map(|s| s.relays)
        .unwrap_or_default();
    let tags = ended_tags(&event.tags, crate::loader::unix_now());
    let to = with_relays(relays, &own);
    publish(signer, &to, wait, event.kind, &event.content, &tags).await
}

pub async fn raid(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    from: &Current,
    (to, to_relays): (&str, &[String]),
    message: &str,
) -> Result<String> {
    let first = |r: &[String]| r.first().cloned().unwrap_or_default();
    let tags = raid_tags(
        &from.coordinate,
        to,
        &first(&from.stream.relays),
        &first(to_relays),
    );
    let all = with_relays(&with_relays(relays, &from.stream.relays), to_relays);
    publish(signer, &all, wait, RAID_KIND, message, &tags).await
}

async fn run_intent(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    (wait, cache): (Duration, &EventCache),
    tx: &crate::wake::Outbox<LiveOutcome>,
    intent: LiveIntent,
) -> Result<Vec<LiveOutcome>> {
    match intent {
        LiveIntent::Refresh => refreshed(api, signer, relays, (wait, cache), tx, None).await,
        LiveIntent::Save(form) => {
            api.set_event(signer, &form.to_patch()).await?;
            refreshed(api, signer, relays, (wait, cache), tx, Some("Saved")).await
        }
        LiveIntent::AcceptTos => {
            api.patch_account(
                signer,
                &PatchAccount {
                    accept_tos: Some(true),
                    nwc: None,
                    remove_nwc: None,
                },
            )
            .await?;
            refreshed(api, signer, relays, (wait, cache), tx, None).await
        }
        LiveIntent::History(limit) => {
            history(api, signer, relays, (wait, cache), tx, limit).await?;
            Ok(Vec::new())
        }
        LiveIntent::Topup(_) | LiveIntent::Withdraw { .. } => Ok(Vec::new()),
        LiveIntent::AddForward { name, target } => {
            api.create_forward(signer, &ForwardRequest { name, target })
                .await?;
            let _ = tx.send(LiveOutcome::Settings(SettingsOutcome::ForwardAdded));
            refreshed(api, signer, relays, (wait, cache), tx, None).await
        }
        LiveIntent::RemoveForward(id) => {
            api.delete_forward(signer, id).await?;
            refreshed(api, signer, relays, (wait, cache), tx, None).await
        }
        LiveIntent::Settings(intent) => {
            let send = |o| {
                let _ = tx.send(LiveOutcome::Settings(o));
            };
            if run_settings(api, signer, intent, send).await? {
                refreshed(api, signer, relays, (wait, cache), tx, None).await
            } else {
                Ok(Vec::new())
            }
        }
        LiveIntent::CreateGoal { name, sats } => {
            let id = editor::publish_goal(signer, relays, wait, &name, sats).await?;
            Ok(vec![LiveOutcome::Goal(id)])
        }
        LiveIntent::Raid {
            from,
            to,
            to_relays,
            message,
        } => {
            raid(signer, relays, wait, &from, (&to, &to_relays), &message).await?;
            Ok(vec![LiveOutcome::Notice("Raid sent".to_string())])
        }
        LiveIntent::End(event) => {
            end_stream(signer, relays, wait, &event).await?;
            refreshed(api, signer, relays, (wait, cache), tx, None).await
        }
        LiveIntent::Copy(_) | LiveIntent::Editor(_) => Ok(Vec::new()),
    }
}
