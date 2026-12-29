use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::{Filter, SingleLetterTag};
use nostr::key::PublicKey;
use zap_stream_api_common::{ForwardRequest, PatchAccount};

use crate::account::{Profile, Relays};
use crate::chat_screen::ZapState;
use crate::dashboard_wallet::{HistoryRow, PANEL_ROWS, RowWhat};
use crate::live_api::LiveApi;
use crate::live_dashboard::Modal;
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::live_stream::{StreamState, ZAP_RECEIPT_KIND, stream_state, zap_total_sats};
use crate::model::Provider;
use crate::model::{LIVE_EVENT_KIND, RawEvent};
use crate::providers_page::{Info, ProvidersScreen, api_base};
use crate::session::Controller;

pub const GOAL_KIND: u16 = 9041;
pub const MSATS_PER_SAT: u64 = 1000;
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
    Stream(StreamState),
    Zaps(u64),
    NewKey(String),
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
                other => run_intent(&api, &*signer, &relays, wait, &tx, other).await,
            };
            for o in out.unwrap_or_else(|e| {
                tracing::error!("{e:#}");
                vec![failed(format!("{e:#}"))]
            }) {
                let _ = tx.send(o);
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
        }
        for intent in std::mem::take(&mut screen.intents) {
            if let LiveIntent::Copy(text) = &intent {
                screen.notice = self.copy_text(text);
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
                LiveOutcome::Stream(state) => {
                    screen.status = state.status;
                    screen.summary = match (state.summary, screen.summary.take()) {
                        (Some(mut fresh), Some(old)) if old.coordinate == fresh.coordinate => {
                            fresh.zaps_sats = old.zaps_sats;
                            Some(fresh)
                        }
                        (fresh, _) => fresh,
                    };
                }
                LiveOutcome::Zaps(sats) => {
                    if let Some(s) = screen.summary.as_mut() {
                        s.zaps_sats = Some(sats);
                    }
                }
                LiveOutcome::NewKey(_) => {
                    screen.notice = "Created a new stream key".to_string();
                    self.live_handle(LiveIntent::Refresh);
                }
            }
        }
    }
}

async fn refreshed(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    tx: &crate::wake::Outbox<LiveOutcome>,
    notice: Option<&str>,
) -> Result<Vec<LiveOutcome>> {
    let started = std::time::Instant::now();
    let info = api.account(signer).await?;
    let mut view = AccountView::from(&info);
    view.extra_keys = api.keys(signer).await.map(|k| k.len()).unwrap_or(0);
    let _ = tx.send(LiveOutcome::Account(view));
    if let Some(n) = notice {
        let _ = tx.send(LiveOutcome::Notice(n.to_string()));
    }
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(ms, "live account delivered");
    let _ = tx.send(LiveOutcome::CanWithdraw(api.supports_withdraw().await));
    if let Err(e) = history(api, signer, relays, wait, tx, PANEL_ROWS).await {
        tracing::warn!("history: {e:#}");
    }
    let mut out = Vec::new();
    match stream_events(signer, relays, wait).await {
        Ok(events) => {
            let who = signer.public_key().await?.to_hex();
            out.push(LiveOutcome::Stream(stream_state(&events, &who)));
        }
        Err(e) => tracing::warn!("{e:#}"),
    }
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(ms, "live stream state loaded");
    Ok(out)
}

async fn history(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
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
    if !senders.is_empty() {
        let _ = tx.send(LiveOutcome::Names(names(senders, relays, wait).await?));
    }
    Ok(())
}

async fn names(
    who: Vec<PublicKey>,
    relays: &[String],
    wait: Duration,
) -> Result<HashMap<String, String>> {
    let pool = Relays::connect(relays, wait).await?;
    let mut events = pool
        .events(Filter::new().kind(Kind::Metadata).authors(who))
        .await?;
    pool.shutdown().await;
    events.sort_by_key(|e| e.created_at);
    Ok(events
        .iter()
        .filter_map(|e| {
            let name = Profile::from_event(e).ok()?.name;
            (!name.is_empty()).then(|| (e.pubkey.to_hex(), name))
        })
        .collect())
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

async fn stream_events(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
) -> Result<Vec<RawEvent>> {
    let who = signer.public_key().await?;
    let pool = Relays::connect(relays, wait).await?;
    let filter = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .custom_tag(SingleLetterTag::from_char('p').unwrap(), who.to_hex())
        .limit(20);
    let own = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .author(who)
        .limit(20);
    let mut events = pool.events(filter).await?;
    events.extend(pool.events(own).await?);
    pool.shutdown().await;
    Ok(events.iter().map(crate::fetch::raw).collect())
}

async fn zap_receipts(coordinate: &str, relays: &[String], wait: Duration) -> Result<u64> {
    let pool = Relays::connect(relays, wait).await?;
    let filter = Filter::new()
        .kind(Kind::Custom(ZAP_RECEIPT_KIND))
        .custom_tag(SingleLetterTag::from_char('a').unwrap(), coordinate)
        .limit(500);
    let events = pool.events(filter).await?;
    pool.shutdown().await;
    let raws: Vec<RawEvent> = events.iter().map(crate::fetch::raw).collect();
    Ok(zap_total_sats(&raws))
}

async fn run_intent(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    tx: &crate::wake::Outbox<LiveOutcome>,
    intent: LiveIntent,
) -> Result<Vec<LiveOutcome>> {
    match intent {
        LiveIntent::Refresh => refreshed(api, signer, relays, wait, tx, None).await,
        LiveIntent::Save(form) => {
            api.set_event(signer, &form.to_patch()).await?;
            refreshed(api, signer, relays, wait, tx, Some("Saved")).await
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
            refreshed(api, signer, relays, wait, tx, None).await
        }
        LiveIntent::History(limit) => {
            history(api, signer, relays, wait, tx, limit).await?;
            Ok(Vec::new())
        }
        LiveIntent::Topup(_) | LiveIntent::Withdraw { .. } => Ok(Vec::new()),
        LiveIntent::AddForward { name, target } => {
            api.create_forward(signer, &ForwardRequest { name, target })
                .await?;
            refreshed(api, signer, relays, wait, tx, None).await
        }
        LiveIntent::RemoveForward(id) => {
            api.delete_forward(signer, id).await?;
            refreshed(api, signer, relays, wait, tx, None).await
        }
        LiveIntent::CreateKey(form) => {
            let r = api.create_key(signer, form.to_details()).await?;
            Ok(vec![LiveOutcome::NewKey(r.key)])
        }
        LiveIntent::CreateGoal { name, sats } => {
            let who = signer.public_key().await?;
            let mut tags = vec![Tag::parse(["amount", &(sats * MSATS_PER_SAT).to_string()])?];
            let mut relay_tag = vec!["relays".to_string()];
            relay_tag.extend(relays.iter().cloned());
            tags.push(Tag::parse(relay_tag)?);
            let unsigned = EventBuilder::new(Kind::Custom(GOAL_KIND), name)
                .tags(tags)
                .finalize_unsigned(who);
            let event = signer.sign_event(unsigned).await?;
            let pool = Relays::connect(relays, wait).await?;
            let accepted = pool.publish(&event).await?;
            pool.shutdown().await;
            if accepted == 0 {
                return Err(anyhow!("no relay accepted the goal"));
            }
            Ok(vec![LiveOutcome::Goal(event.id.to_hex())])
        }
        LiveIntent::LoadZaps(coordinate) => Ok(vec![LiveOutcome::Zaps(
            zap_receipts(&coordinate, relays, wait).await?,
        )]),
        LiveIntent::Copy(_) => Ok(Vec::new()),
    }
}
