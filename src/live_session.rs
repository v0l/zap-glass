use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};
use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use zap_stream_api_common::{ForwardRequest, PatchAccount};

use crate::account::Relays;
use crate::live_api::LiveApi;
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::session::Controller;

pub const GOAL_KIND: u16 = 9041;
pub const MSATS_PER_SAT: u64 = 1000;

pub enum LiveOutcome {
    Account(AccountView),
    Notice(String),
    Invoice(String),
    Goal(String),
    NewKey(String),
}

pub struct LiveLink {
    api: Arc<LiveApi>,
    tx: Sender<LiveOutcome>,
    rx: Mutex<Receiver<LiveOutcome>>,
}

impl Controller {
    pub fn configure_live(&self, api_url: &str, timeout: Duration) {
        let (tx, rx) = channel();
        if let Ok(mut slot) = self.live.lock() {
            *slot = Some(LiveLink {
                api: Arc::new(LiveApi::new(api_url, timeout)),
                tx,
                rx: Mutex::new(rx),
            });
        }
    }

    fn live_parts(&self) -> Option<(Arc<LiveApi>, Sender<LiveOutcome>)> {
        let slot = self.live.lock().ok()?;
        let l = slot.as_ref()?;
        Some((l.api.clone(), l.tx.clone()))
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
            let out = run_intent(&api, &*signer, &relays, wait, intent).await;
            for o in out.unwrap_or_else(|e| {
                tracing::error!("{e:#}");
                vec![LiveOutcome::Notice(format!("{e:#}"))]
            }) {
                let _ = tx.send(o);
            }
        });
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
            self.live_handle(intent);
        }
        let Ok(slot) = self.live.lock() else { return };
        let Some(link) = slot.as_ref() else { return };
        let Ok(rx) = link.rx.lock() else { return };
        while let Ok(o) = rx.try_recv() {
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
                LiveOutcome::NewKey(k) => {
                    screen.notice = "Created a new stream key".to_string();
                    let _ = k;
                    self.live_handle(LiveIntent::Refresh);
                }
            }
        }
    }
}

async fn refreshed(api: &LiveApi, signer: &dyn crate::signer::Signer) -> Result<LiveOutcome> {
    let info = api.account(signer).await?;
    let mut view = AccountView::from(&info);
    view.extra_keys = api.keys(signer).await.map(|k| k.len()).unwrap_or(0);
    Ok(LiveOutcome::Account(view))
}

async fn run_intent(
    api: &LiveApi,
    signer: &dyn crate::signer::Signer,
    relays: &[String],
    wait: Duration,
    intent: LiveIntent,
) -> Result<Vec<LiveOutcome>> {
    match intent {
        LiveIntent::Refresh => Ok(vec![refreshed(api, signer).await?]),
        LiveIntent::Save(form) => {
            api.set_event(signer, &form.to_patch()).await?;
            Ok(vec![
                refreshed(api, signer).await?,
                LiveOutcome::Notice("Saved".to_string()),
            ])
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
            Ok(vec![refreshed(api, signer).await?])
        }
        LiveIntent::Topup(sats) => {
            let r = api.topup(signer, sats * MSATS_PER_SAT).await?;
            Ok(vec![LiveOutcome::Invoice(r.pr)])
        }
        LiveIntent::AddForward { name, target } => {
            api.create_forward(signer, &ForwardRequest { name, target })
                .await?;
            Ok(vec![refreshed(api, signer).await?])
        }
        LiveIntent::RemoveForward(id) => {
            api.delete_forward(signer, id).await?;
            Ok(vec![refreshed(api, signer).await?])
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
        LiveIntent::Copy(_) | LiveIntent::LoadZaps(_) => Ok(Vec::new()),
    }
}
