use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use glass_bench::widgets::{Align, Id, Tree};

use crate::content_pages::page_head;
use crate::live_screen::AccountView;
use crate::model::Provider;
use crate::screen::{Shell, Thumb, ThumbSource, View, list};

pub const NO_SIGNER: &str = "No signer, provide a Signer via the constructor or setSigner()";
const TWO_COLUMNS_DP: f32 = 1024.0;
const PICTURE_DP: f32 = 24.0;
const RECOMMENDERS: usize = 8;
const RECOMMENDERS_COUNTED: usize = 4;
const CAPABILITIES: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Info {
    Loading,
    Failed(String),
    Loaded(Box<AccountView>),
}

pub type Loaded = (String, Result<Box<AccountView>, String>);

pub struct ProvidersScreen {
    pub info: BTreeMap<String, Info>,
    pub intents: Vec<String>,
    pub current: String,
    pub chosen: Option<String>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
}

impl Default for ProvidersScreen {
    fn default() -> Self {
        let (tx, rx) = channel();
        ProvidersScreen {
            info: BTreeMap::new(),
            intents: Vec::new(),
            current: String::new(),
            chosen: None,
            tx,
            rx,
        }
    }
}

impl ProvidersScreen {
    pub fn outbox(&self, wake: crate::wake::WakeSlot) -> crate::wake::Outbox<Loaded> {
        crate::wake::Outbox::new(self.tx.clone(), wake)
    }

    pub fn take(&mut self) {
        while let Ok((coordinate, result)) = self.rx.try_recv() {
            let info = match result {
                Ok(view) => Info::Loaded(view),
                Err(cause) => Info::Failed(cause),
            };
            self.info.insert(coordinate, info);
        }
    }

    fn shown(&self, p: &Provider, signed_in: bool) -> Option<Info> {
        match self.info.get(&p.coordinate) {
            Some(info) => Some(info.clone()),
            None if p.trusted() && !signed_in => Some(Info::Failed(NO_SIGNER.to_string())),
            None => None,
        }
    }

    pub fn is_current(&self, p: &Provider) -> bool {
        api_base(&p.url) == self.current
    }
}

pub fn api_base(url: &str) -> &str {
    let url = url.trim_end_matches('/');
    url.strip_suffix(crate::live_api::API_PREFIX).unwrap_or(url)
}

pub fn load_button(i: usize) -> Id {
    Id::new("provider-load").index(i as u32)
}

pub fn select_button(i: usize) -> Id {
    Id::new("provider-select").index(i as u32)
}

pub fn owner_picture(i: usize) -> Id {
    Id::new("provider-owner").index(i as u32)
}

pub fn recommender_picture(i: usize, k: usize) -> Id {
    Id::new("provider-recommender")
        .index(i as u32)
        .child(&k.to_string())
}

pub fn price_range(view: &AccountView) -> String {
    let rates: Vec<f32> = view.endpoints.iter().map(|e| e.cost_rate).collect();
    let Some(first) = view.endpoints.first() else {
        return "N/A".to_string();
    };
    let min = rates.iter().copied().fold(f32::INFINITY, f32::min);
    let max = rates.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let unit = &first.cost_unit;
    if min == max {
        format!("{min} sats/{unit}")
    } else {
        format!("{min}-{max} sats/{unit}")
    }
}

pub fn capability(cap: &str) -> String {
    let mut parts = cap.split(':');
    match (parts.next(), parts.next()) {
        (Some("variant"), Some("source")) => "source".to_string(),
        (Some("variant"), Some(height)) => format!("{}p", height.trim_end_matches('h')),
        (Some("output"), Some(output)) => output.to_string(),
        _ => cap.to_string(),
    }
}

fn capabilities(view: &AccountView) -> String {
    let mut all: Vec<&str> = Vec::new();
    for cap in view.endpoints.iter().flat_map(|e| &e.capabilities) {
        if !all.contains(&cap.as_str()) {
            all.push(cap);
        }
    }
    let shown: Vec<String> = all
        .iter()
        .take(CAPABILITIES)
        .map(|c| capability(c))
        .collect();
    let more = all.len().saturating_sub(CAPABILITIES);
    if more > 0 {
        format!("{} +{more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

fn avatar(t: &mut Tree, thumbs: &mut Vec<Thumb>, view: &View, id: Id, pubkey: &str, name: &str) {
    t.custom(id, PICTURE_DP, PICTURE_DP).named(name);
    thumbs.push(Thumb::new(
        id,
        ThumbSource::avatar(Some(&view.social.face(pubkey))),
        None,
    ));
}

pub(crate) fn card(
    t: &mut Tree,
    view: &View,
    screen: &ProvidersScreen,
    thumbs: &mut Vec<Thumb>,
    (i, p): (usize, &Provider),
) {
    let name = format!("provider.{i}");
    let current = screen.is_current(p);
    let info = screen.shown(p, view.signed_in);
    t.col()
        .part(if current {
            "provider_card_current"
        } else {
            "provider_card"
        })
        .named(&name);

    t.row().part("provider_owner_row").align(Align::Center);
    let picture = if p.recommendations.is_empty() {
        format!("{name}.picture")
    } else {
        format!("{name}.picture.0")
    };
    avatar(t, thumbs, view, owner_picture(i), &p.pubkey, &picture);
    t.text("provider_owner", &view.social.name(&p.pubkey))
        .named(&format!("{name}.owner"));
    t.end();

    let button = !current && info.is_none();
    let small = view.size_dp.0 < crate::home::SM_DP;
    if small && button {
        t.col().part("provider_head_stacked");
        t.col();
    } else {
        t.row().part("provider_head").align(Align::Center);
        t.col().flex(1.0);
    }
    t.row().part("provider_title_row").align(Align::Center);
    t.text("provider_name", &p.name)
        .flex(1.0)
        .named(&format!("{name}.name"));
    if current {
        t.text("provider_current", "Current")
            .named(&format!("{name}.current"));
    }
    t.end();
    if !p.description.is_empty() {
        t.text("provider_description", &p.description)
            .named(&format!("{name}.description"));
    }
    t.end();
    t.row().part("provider_actions").align(Align::Center);
    t.text("provider_host", &p.host())
        .named(&format!("{name}.host"));
    if button {
        t.action_button(
            if small {
                "provider_button_small"
            } else {
                "provider_button"
            },
            load_button(i),
            &format!("{name}.button"),
            None,
            "Load provider info",
        );
    }
    if !current && matches!(info, Some(Info::Loaded(_))) {
        t.action_button(
            if small {
                "provider_button_small"
            } else {
                "provider_button"
            },
            select_button(i),
            &format!("{name}.select"),
            None,
            "Select",
        );
    }
    t.end();
    t.end();

    if info.is_some() {
        t.col().part("provider_status");
    }
    let status = info.is_some();
    match info {
        Some(Info::Loading) => {
            t.text("provider_loading", "Loading provider information...")
                .named(&format!("{name}.loading"));
        }
        Some(Info::Failed(cause)) => {
            t.text("provider_error", &format!("Error: {cause}"))
                .named(&format!("{name}.error"));
        }
        Some(Info::Loaded(account)) => {
            let tos = if account.tos_accepted {
                "Accepted"
            } else {
                "Not Accepted"
            };
            let rows = [
                (
                    "balance",
                    "Balance",
                    format!(
                        "{} sats",
                        crate::screen::grouped(account.balance.max(0) as u64)
                    ),
                ),
                ("tos", "TOS Status", tos.to_string()),
                ("price", "Price Range", price_range(&account)),
                ("capabilities", "Capabilities", capabilities(&account)),
            ];
            t.grid(2).part("provider_facts");
            for (key, label, value) in rows {
                t.col();
                t.text("provider_fact_label", label);
                t.text("provider_fact_value", &value)
                    .named(&format!("{name}.{key}"));
                t.end();
            }
            t.end();
        }
        None => {}
    }
    if status {
        t.end();
    }

    if p.recommendations.is_empty() {
        t.col().part("provider_tail");
        t.end();
    } else {
        t.col().part("provider_recommended");
        let label = if p.score > 0.0 {
            format!("Recommended by: (WoT: {})", (p.score * 10.0).round() / 10.0)
        } else {
            "Recommended by:".to_string()
        };
        t.text("provider_recommended_label", &label)
            .named(&format!("{name}.recommended"));
        t.row().part("provider_avatars").align(Align::Center);
        for (k, r) in p.recommendations.iter().take(RECOMMENDERS).enumerate() {
            avatar(
                t,
                thumbs,
                view,
                recommender_picture(i, k),
                &r.pubkey,
                &format!("{name}.picture.{}", k + 1),
            );
        }
        if p.recommendations.len() > RECOMMENDERS_COUNTED {
            let more = p.recommendations.len() - RECOMMENDERS_COUNTED;
            t.text("provider_recommended_label", &format!("+{more}"));
        }
        t.end();
        t.end();
    }
    t.end();
}

impl Shell {
    pub(crate) fn providers_page(
        &self,
        t: &mut Tree,
        view: &View,
        screen: &ProvidersScreen,
        thumbs: &mut Vec<Thumb>,
    ) {
        let width = view.size_dp.0;
        let small = width < crate::home::SM_DP;
        t.scroll(list()).part("page_scroll").expand();
        t.row();
        t.col()
            .part(if small {
                "providers_small"
            } else {
                "providers"
            })
            .flex(1.0);
        page_head(
            t,
            view,
            "Stream Providers",
            "Choose your preferred streaming provider. Each provider may have different pricing, features, and terms of service.",
        );
        crate::content_pages::note(t, view, "", "");
        t.grid(if width >= TWO_COLUMNS_DP { 2 } else { 1 })
            .part("provider_grid")
            .named("grid");
        for entry in view.social.providers.iter().enumerate() {
            card(t, view, screen, thumbs, entry);
        }
        t.end();
        t.end();
        t.end();
        t.end();
    }
}
