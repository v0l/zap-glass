use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::{Filter, SingleLetterTag};
use zap_stream_api_common::{ForwardRequest, PatchAccount};

use crate::account::Relays;
use crate::live_api::LiveApi;
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::live_stream::{Current, RAID_KIND, StreamState, ended_tags, raid_tags, stream_state};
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
    Goal(String),
    Stream(Box<StreamState>),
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
        self.rt.spawn(async move {
            let signer = match signer {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(LiveOutcome::Notice(format!("{e:#}")));
                    return;
                }
            };
            let out = run_intent(&api, &*signer, &relays, wait, &tx, intent).await;
            for o in out.unwrap_or_else(|e| {
                tracing::error!("{e:#}");
                vec![LiveOutcome::Notice(format!("{e:#}"))]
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
                    screen.topup_qr = glass_bench::ui::qr::QrModules::new(&pr);
                    screen.notice.clear();
                }
                LiveOutcome::Goal(id) => {
                    screen.form.goal = id;
                    screen.queue_fill();
                    self.live_handle(LiveIntent::Save(screen.form.clone()));
                }
                LiveOutcome::Stream(state) => screen.show_stream(state.current),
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
    let mut out = Vec::new();
    match own_stream(signer, relays, wait).await {
        Ok(state) => out.push(LiveOutcome::Stream(Box::new(state))),
        Err(e) => tracing::warn!("{e:#}"),
    }
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(ms, "live stream state loaded");
    Ok(out)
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

pub async fn own_stream(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
) -> Result<StreamState> {
    let events = stream_events(signer, relays, wait).await?;
    let who = signer.public_key().await?.to_hex();
    Ok(stream_state(&events, &who))
}

async fn publish(
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    kind: u16,
    content: &str,
    tags: &[Vec<String>],
) -> Result<String> {
    let who = signer.public_key().await?;
    let tags = tags
        .iter()
        .map(|t| Tag::parse(t.iter().map(String::as_str)))
        .collect::<Result<Vec<_>, _>>()?;
    let unsigned = EventBuilder::new(Kind::Custom(kind), content)
        .tags(tags)
        .finalize_unsigned(who);
    let event = signer.sign_event(unsigned).await?;
    let pool = Relays::connect(relays, wait).await?;
    let accepted = pool.publish(&event).await?;
    pool.shutdown().await;
    if accepted == 0 {
        return Err(anyhow!("no relay accepted the event"));
    }
    tracing::info!(kind, accepted, "event published");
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
        LiveIntent::Topup(sats) => {
            let r = api.topup(signer, sats * MSATS_PER_SAT).await?;
            Ok(vec![LiveOutcome::Invoice(r.pr)])
        }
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
            let amount = vec!["amount".to_string(), (sats * MSATS_PER_SAT).to_string()];
            let mut relay_tag = vec!["relays".to_string()];
            relay_tag.extend(relays.iter().cloned());
            let tags = [amount, relay_tag];
            let id = publish(signer, relays, wait, GOAL_KIND, &name, &tags).await?;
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
            refreshed(api, signer, relays, wait, tx, None).await
        }
        LiveIntent::Copy(_) => Ok(Vec::new()),
    }
}
