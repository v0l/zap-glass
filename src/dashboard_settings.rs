use std::fmt;

use chrono::{DateTime, Local, Timelike, Utc};
use glasswork::core::flow::Justify;
use glasswork::core::text_focus::KeyboardHint;
use glasswork::widgets::{Align, Id, Query, Responses, Space, Tree};
use serde_json::Value;
use url::Url;
use zap_stream_api_common::{
    CreateStreamKeyRequest, ForwardRequest, PatchEvent, PatchEventDetails,
};

use crate::account_screen::{CopyField, copy_field};
use crate::dashboard_editor::{EditorIntent, parse_start, start_text};
use crate::dialog::{self, OUTER_PAD_DP, WIDTH_DP};
use crate::home::{self, SM_DP};
use crate::live_api::{HIDDEN, KeyItem, LiveApi, TWITCH_INGESTS_URL};
use crate::live_dashboard::Modal;
use crate::live_screen::*;
use crate::providers_page::ProvidersScreen;
use crate::screen::{Page, Thumb, ThumbLayer, View};
use crate::signer::Signer;

pub const RESTREAM_TEXT: &str =
    "Send your stream to Twitch, YouTube and other platforms at the same time as zap.stream.";
pub const PRIMARY_KEY_TEXT: &str = "Creates a new stream every time you go live.";
pub const SHOW_KEY_TEXT: &str = "Always goes live as that show, so its page and chat carry over.";
pub const NO_SHOWS_TEXT: &str =
    "No shows yet. Schedule one to get a key you can reuse for every episode.";
pub const NWC_TEXT: &str = "Configure Nostr Wallet Connect for automated topups.";
pub const NWC_NOTE: &str = "NWC requires 'pay_invoice' permissions. The server will validate your connection before saving.";
pub const NWC_READY: &str = "\u{2705} NWC is configured and ready for automated topups";
pub const NWC_ADDED: &str = "NWC configured successfully!";
pub const NWC_REMOVED: &str = "NWC removed successfully!";
pub const NWC_SCHEME: &str = "nostr+walletconnect://";
const NWC_PLACEHOLDER: &str = "nostr+walletconnect://...";
pub const PROVIDER_TEXT: &str = "Choose your preferred streaming provider. Each provider may have different pricing, features, and terms of service.";
const SHOWN_PROVIDERS: usize = 3;
const SECRET_DOT: &str = "\u{2022}";
const PANEL_INSET_DP: f32 = 50.0;
const SUMMARY_ROWS: u32 = 3;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(HIDDEN)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsIntent {
    LoadKeys,
    Schedule(ShowDraft),
    Reschedule {
        stream_id: String,
        starts: DateTime<Utc>,
    },
    Edit {
        show: Show,
        draft: ShowDraft,
    },
    Delete(String),
    AddTwitch {
        name: String,
        key: Secret,
    },
    SetNwc(Option<Secret>),
}

pub enum SettingsOutcome {
    Shows(Vec<Show>),
    Scheduled { title: String, key: String },
    ShowSaved,
    ForwardAdded,
    Nwc(&'static str),
}

pub(crate) async fn run_settings(
    api: &LiveApi,
    signer: &dyn Signer,
    intent: SettingsIntent,
    send: impl Fn(SettingsOutcome),
) -> anyhow::Result<bool> {
    match intent {
        SettingsIntent::LoadKeys => {}
        SettingsIntent::Schedule(draft) => {
            let request = draft
                .request()
                .ok_or_else(|| anyhow::anyhow!("the start time has passed"))?;
            let made = api.create_key(signer, &request).await?;
            send(SettingsOutcome::Scheduled {
                title: draft.title.trim().to_string(),
                key: made.key,
            });
        }
        SettingsIntent::Reschedule { stream_id, starts } => {
            api.set_event(signer, &reschedule_patch(&stream_id, starts))
                .await?;
            send(SettingsOutcome::ShowSaved);
        }
        SettingsIntent::Edit { show, draft } => {
            api.set_event(signer, &draft.edit_patch(&show)).await?;
            send(SettingsOutcome::ShowSaved);
        }
        SettingsIntent::Delete(stream_id) => api.delete_stream(signer, &stream_id).await?,
        SettingsIntent::AddTwitch { name, key } => {
            let template = api.twitch_ingest(TWITCH_INGESTS_URL).await?;
            let target = template.replace("{stream_key}", &key.0);
            api.create_forward(signer, &ForwardRequest { name, target })
                .await?;
            send(SettingsOutcome::ForwardAdded);
            return Ok(true);
        }
        SettingsIntent::SetNwc(uri) => {
            api.set_nwc(signer, uri.as_ref().map(|u| u.0.as_str()))
                .await?;
            send(SettingsOutcome::Nwc(if uri.is_some() {
                NWC_ADDED
            } else {
                NWC_REMOVED
            }));
            return Ok(true);
        }
    }
    send(SettingsOutcome::Shows(sorted_shows(
        &api.keys(signer).await?,
    )));
    Ok(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Twitch,
    Youtube,
    Facebook,
    Kick,
    Trovo,
    Custom,
}

pub const SERVICES: [Service; 6] = [
    Service::Twitch,
    Service::Youtube,
    Service::Facebook,
    Service::Kick,
    Service::Trovo,
    Service::Custom,
];

impl Service {
    pub fn slug(self) -> &'static str {
        match self {
            Service::Twitch => "twitch",
            Service::Youtube => "youtube",
            Service::Facebook => "facebook",
            Service::Kick => "kick",
            Service::Trovo => "trovo",
            Service::Custom => "custom",
        }
    }

    pub fn parse(slug: &str) -> Option<Service> {
        SERVICES.into_iter().find(|s| s.slug() == slug)
    }

    pub fn fixed_base(self) -> Option<&'static str> {
        match self {
            Service::Youtube => Some("rtmp://a.rtmp.youtube.com:1935/live2/"),
            Service::Facebook => Some("rtmps://live-api-s.facebook.com:443/rtmp/"),
            Service::Trovo => Some("rtmp://livepush.trovo.live:1935/live/"),
            Service::Kick => Some("rtmps://fa723fc1b171.global-contribute.live-video.net:443/app/"),
            Service::Twitch | Service::Custom => None,
        }
    }
}

fn custom_target_ok(target: &str) -> bool {
    target.strip_prefix("rtmp://").is_some_and(|rest| {
        Url::parse(&format!("http://{rest}"))
            .is_ok_and(|u| u.host_str().is_some_and(|h| !h.is_empty()) && u.path() != "/")
    })
}

pub fn forward_intent(service: Service, name: &str, input: &str) -> Result<LiveIntent, String> {
    let (name, input) = (name.trim(), input.trim());
    if service == Service::Custom {
        if !input.starts_with("rtmp://") {
            return Err("Stream url must start with rtmp://".to_string());
        }
        if !custom_target_ok(input) {
            return Err("Not a valid URL".to_string());
        }
    } else if input.chars().count() < 2 {
        return Err("Stream Key is required".to_string());
    }
    if name.chars().count() < 2 {
        return Err("Name is required".to_string());
    }
    let name = name.to_string();
    Ok(match service {
        Service::Twitch => LiveIntent::Settings(SettingsIntent::AddTwitch {
            name,
            key: Secret(input.to_string()),
        }),
        Service::Custom => LiveIntent::AddForward {
            name,
            target: input.to_string(),
        },
        other => LiveIntent::AddForward {
            name,
            target: format!("{}{input}", other.fixed_base().unwrap_or_default()),
        },
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowAction {
    Reschedule,
    Edit,
    Delete,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Show {
    pub key_id: u64,
    pub key: String,
    pub stream_id: Option<String>,
    pub title: String,
    pub summary: String,
    pub image: String,
    pub tags: Vec<String>,
    pub status: String,
    pub starts: Option<i64>,
    pub has_event: bool,
}

pub fn start_time(at: i64) -> Option<String> {
    DateTime::from_timestamp(at, 0).map(|t| {
        t.with_timezone(&Local)
            .format("%b %-d, %Y, %-I:%M %p")
            .to_string()
    })
}

impl fmt::Debug for Show {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Show")
            .field("key_id", &self.key_id)
            .field("stream_id", &self.stream_id)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl Show {
    pub fn actions(&self) -> &'static [ShowAction] {
        match self.status.as_str() {
            "ended" => &[ShowAction::Reschedule, ShowAction::Edit, ShowAction::Delete],
            "planned" => &[ShowAction::Edit, ShowAction::Delete],
            _ => &[ShowAction::Edit],
        }
    }

    pub fn offers(&self, action: ShowAction) -> bool {
        self.actions().contains(&action)
            && self.stream_id.is_some()
            && (action != ShowAction::Edit || self.has_event)
    }

    pub fn when(&self) -> String {
        let Some(at) = self.starts.and_then(start_time) else {
            return "No start time".to_string();
        };
        if self.status == "ended" {
            format!("Last aired {at}")
        } else {
            format!("Starts {at}")
        }
    }
}

pub fn show_from(item: &KeyItem) -> Show {
    let tags: Vec<(&str, &str)> = item
        .stream
        .as_ref()
        .and_then(|e| e["tags"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t.get(0)?.as_str()?, t.get(1).and_then(Value::as_str)?)))
        .collect();
    let first = |name: &str| {
        tags.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.to_string())
    };
    Show {
        key_id: item.id,
        key: item.key.clone(),
        stream_id: item
            .stream_id
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| first("d")),
        title: first("title").unwrap_or_default(),
        summary: first("summary").unwrap_or_default(),
        image: first("image").unwrap_or_default(),
        tags: tags
            .iter()
            .filter(|(n, _)| *n == "t")
            .map(|(_, v)| v.to_string())
            .collect(),
        status: first("status").unwrap_or_else(|| "planned".to_string()),
        starts: first("starts").and_then(|s| s.parse().ok()),
        has_event: item.stream.is_some(),
    }
}

pub fn sorted_shows(items: &[KeyItem]) -> Vec<Show> {
    let mut shows: Vec<Show> = items.iter().map(show_from).collect();
    shows.sort_by_key(|s| {
        let starts = s.starts.unwrap_or(0);
        match s.status.as_str() {
            "live" => (0, -starts),
            "planned" => (1, starts),
            _ => (2, -starts),
        }
    });
    shows
}

pub fn future_start(text: &str) -> Option<DateTime<Utc>> {
    let at = i64::try_from(parse_start(text)?).ok()?;
    DateTime::from_timestamp(at, 0).filter(|t| *t > Utc::now())
}

pub fn default_start() -> String {
    let t = Local::now() + chrono::Duration::days(1);
    start_text(t.with_minute(0).unwrap_or(t).timestamp().max(0) as u64)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowDraft {
    pub title: String,
    pub summary: String,
    pub image: String,
    pub tags: String,
    pub start: String,
}

impl ShowDraft {
    pub fn valid(&self) -> bool {
        let image = self.image.trim();
        self.title.trim().chars().count() >= 2
            && future_start(&self.start).is_some()
            && (image.is_empty() || image.starts_with("http://") || image.starts_with("https://"))
    }

    pub fn request(&self) -> Option<CreateStreamKeyRequest> {
        let given = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        let tags = split_tags(&self.tags);
        Some(CreateStreamKeyRequest {
            event: PatchEventDetails {
                title: Some(self.title.trim().to_string()),
                summary: given(&self.summary),
                image: given(&self.image),
                tags: (!tags.is_empty()).then_some(tags),
                content_warning: None,
                goal: None,
            },
            expires: None,
            status: Some("planned".to_string()),
            starts: Some(future_start(&self.start)?),
            ends: None,
        })
    }

    pub fn edit_patch(&self, show: &Show) -> PatchEvent {
        let mut tags = split_tags(&self.tags);
        tags.extend(show.tags.iter().filter(|t| t.contains(':')).cloned());
        PatchEvent {
            title: Some(self.title.trim().to_string()),
            summary: Some(self.summary.trim().to_string()),
            image: Some(self.image.trim().to_string()),
            tags: Some(tags),
            ..blank_patch(show.stream_id.clone())
        }
    }
}

fn blank_patch(id: Option<String>) -> PatchEvent {
    PatchEvent {
        id,
        title: None,
        summary: None,
        image: None,
        tags: None,
        content_warning: None,
        goal: None,
        pinned: None,
        status: None,
        starts: None,
        ends: None,
    }
}

pub fn reschedule_patch(stream_id: &str, starts: DateTime<Utc>) -> PatchEvent {
    PatchEvent {
        status: Some("planned".to_string()),
        starts: Some(starts),
        ..blank_patch(Some(stream_id.to_string()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Restream,
    Keys,
    Topup,
    Provider,
}

pub const TABS: [(Tab, &str); 4] = [
    (Tab::Restream, "Restream"),
    (Tab::Keys, "Stream keys"),
    (Tab::Topup, "Auto topup"),
    (Tab::Provider, "Provider"),
];

impl Tab {
    pub fn parse(name: &str) -> Option<Tab> {
        TABS.into_iter()
            .find(|(_, label)| label.to_lowercase().replace(' ', "-") == name)
            .map(|(tab, _)| tab)
    }
}

fn stills_keys() -> Vec<KeyItem> {
    [
        (1, "Friday Show", "planned", "1924992000"),
        (2, "Old Show", "ended", "1750000000"),
    ]
    .into_iter()
    .map(|(id, title, status, starts)| KeyItem {
        id,
        key: "sample-show-key".to_string(),
        stream_id: Some(format!("stream-{id}")),
        stream: Some(serde_json::json!({
            "tags": [["title", title], ["status", status], ["starts", starts]]
        })),
    })
    .collect()
}

#[derive(Clone, PartialEq, Eq)]
pub enum Sub {
    Schedule,
    Scheduled { title: String, key: String },
    Reschedule(Show),
    Edit(Show),
}

#[derive(Default)]
pub struct SettingsState {
    pub tab: Tab,
    pub sub: Option<Sub>,
    pub shows: Option<Vec<Show>>,
    pub draft: ShowDraft,
    pub nwc_done: Option<&'static str>,
    pub nwc_text: String,
}

pub struct Outside<'a> {
    pub view: &'a View,
    pub providers: &'a ProvidersScreen,
    pub thumbs: &'a mut Vec<Thumb>,
}

pub fn tab_button(tab: Tab) -> Id {
    Id::new("dash-tab").index(tab as u32)
}
pub fn tabs_scroll() -> Id {
    Id::new("dash-tabs")
}
pub fn schedule_button() -> Id {
    Id::new("dash-schedule")
}
pub fn submit_button() -> Id {
    Id::new("dash-submit")
}
pub fn done_button() -> Id {
    Id::new("dash-done")
}
pub fn show_button(action: ShowAction, i: usize) -> Id {
    Id::new("dash-show").index(i as u32 * 3 + action as u32)
}
pub fn show_key_copy(i: usize) -> Id {
    Id::new("dash-show-key").index(i as u32)
}
pub fn show_url_copy(i: usize) -> Id {
    Id::new("dash-show-url").index(i as u32)
}
pub fn show_title_field() -> Id {
    Id::new("dash-show-title")
}
pub fn show_summary_field() -> Id {
    Id::new("dash-show-summary")
}
pub fn show_image_field() -> Id {
    Id::new("dash-show-image")
}
pub fn show_upload() -> Id {
    Id::new("dash-show-upload")
}
pub fn show_tags_field() -> Id {
    Id::new("dash-show-tags")
}
pub fn show_start_field() -> Id {
    Id::new("dash-show-start")
}
pub fn nwc_field() -> Id {
    Id::new("dash-nwc")
}
pub fn nwc_enable() -> Id {
    Id::new("dash-nwc-enable")
}
pub fn nwc_remove() -> Id {
    Id::new("dash-nwc-remove")
}
pub fn all_providers() -> Id {
    Id::new("dash-all-providers")
}

fn inner_width(t: &Tree) -> f32 {
    let panel = if t.width < SM_DP {
        t.width
    } else {
        (t.width - OUTER_PAD_DP * 2.0).clamp(0.0, WIDTH_DP)
    };
    panel - PANEL_INSET_DP
}

fn section(t: &mut Tree, title: &str, name: &str) {
    t.col().part("dash_section").align(Align::Stretch);
    t.text("dash_heading", &title.to_uppercase()).named(name);
}

fn sized(t: &Tree, part: &str) -> String {
    if home::compact_buttons(t.width) {
        format!("{part}_small")
    } else {
        part.to_string()
    }
}

fn primary(t: &mut Tree, id: Id, name: &str, label: &str, on: bool) {
    let part = sized(
        t,
        if on {
            "dash_primary"
        } else {
            "dash_primary_off"
        },
    );
    t.row()
        .part(&part)
        .id(id)
        .focusable()
        .disabled(!on)
        .align(Align::Center)
        .justify(Justify::Center)
        .named(name);
    t.text(&format!("{part}_text"), label)
        .named(&format!("{name}.text"));
    t.end();
}

fn button(t: &mut Tree, part: &str, id: Id, name: &str, label: &str) {
    let part = sized(t, part);
    dialog::button(t, &part, id, name, label, false, false);
}

fn copyable(t: &mut Tree, label: &str, name: &str, shown: &str, id: Id, done: Option<Id>) {
    t.col().part("dash_copy").align(Align::Stretch).flex(1.0);
    t.text("dash_note", label);
    copy_field(
        t,
        &CopyField {
            part: "settings_copy_text",
            value: shown,
            show_end: false,
            id,
            done: done == Some(id),
            name,
        },
    );
    t.end();
}

impl LiveScreen {
    pub fn show_stills_settings(&mut self, tab: Tab) {
        if let Some(a) = self.account.as_mut() {
            a.forwards = [(1, "My Twitch"), (2, "Kick channel")]
                .map(|(id, name)| ForwardView {
                    id,
                    name: name.to_string(),
                    disabled: false,
                })
                .to_vec();
        }
        self.open_settings_tab(tab);
        self.settings.shows = Some(sorted_shows(&stills_keys()));
    }

    pub fn show_stills_schedule(&mut self) {
        self.show_stills_settings(Tab::Keys);
        self.open_sub(Sub::Schedule);
    }

    pub fn settings_title(&self) -> String {
        match &self.settings.sub {
            None => "Settings".to_string(),
            Some(Sub::Schedule) => "Schedule a show".to_string(),
            Some(Sub::Scheduled { .. }) => "Show scheduled".to_string(),
            Some(Sub::Reschedule(s)) => format!("Reschedule {}", s.title),
            Some(Sub::Edit(s)) => s.title.clone(),
        }
    }

    pub(crate) fn settings_tallest_dp(&self, small: bool, providers: usize) -> f32 {
        let forwards = self.account.as_ref().map_or(0, |a| a.forwards.len()) as f32;
        let shows = self.settings.shows.as_ref().map_or(0, Vec::len) as f32;
        let cards = providers.min(SHOWN_PROVIDERS) as f32;
        let (desk, phone) = match (&self.settings.sub, self.settings.tab) {
            (Some(Sub::Schedule), _) => (700.0, 720.0),
            (Some(Sub::Edit(_)), _) => (620.0, 660.0),
            (Some(_), _) => (320.0, 360.0),
            (None, Tab::Restream) => (430.0 + 53.0 * forwards, 500.0 + 53.0 * forwards),
            (None, Tab::Keys) => (340.0 + 190.0 * shows, 450.0 + 280.0 * shows),
            (None, Tab::Topup) => (300.0, 340.0),
            (None, Tab::Provider) => (260.0 + 210.0 * cards, 290.0 + 320.0 * cards),
        };
        if small { phone } else { desk }
    }

    pub fn open_settings_tab(&mut self, tab: Tab) {
        self.modal = Some(Modal::Settings);
        self.settings = SettingsState {
            shows: self.settings.shows.take(),
            ..SettingsState::default()
        };
        self.fill.extend([
            (forward_name_field(), String::new()),
            (forward_target_field(), String::new()),
            (nwc_field(), String::new()),
        ]);
        self.select_tab(tab);
    }

    fn select_tab(&mut self, tab: Tab) {
        self.settings.tab = tab;
        self.settings.nwc_done = None;
        self.notice.clear();
        self.menu = None;
        if tab == Tab::Keys {
            self.ask(SettingsIntent::LoadKeys);
        }
    }

    fn ask(&mut self, intent: SettingsIntent) {
        self.intents.push(LiveIntent::Settings(intent));
    }

    pub(crate) fn settings_outcome(&mut self, outcome: SettingsOutcome) {
        match outcome {
            SettingsOutcome::Shows(shows) => self.settings.shows = Some(shows),
            SettingsOutcome::Scheduled { title, key } => {
                self.settings.sub = Some(Sub::Scheduled { title, key });
            }
            SettingsOutcome::ShowSaved => self.settings.sub = None,
            SettingsOutcome::ForwardAdded => self.fill.extend([
                (forward_name_field(), String::new()),
                (forward_target_field(), String::new()),
            ]),
            SettingsOutcome::Nwc(done) => {
                self.settings.nwc_done = Some(done);
                self.settings.nwc_text.clear();
                self.fill.push((nwc_field(), String::new()));
            }
        }
    }

    fn open_sub(&mut self, sub: Sub) {
        let show = match &sub {
            Sub::Edit(s) | Sub::Reschedule(s) => s.clone(),
            _ => Show::default(),
        };
        let plain: Vec<String> = show
            .tags
            .iter()
            .filter(|t| !t.contains(':'))
            .cloned()
            .collect();
        self.settings.draft = ShowDraft {
            title: show.title,
            summary: show.summary,
            image: show.image,
            tags: plain.join(", "),
            start: default_start(),
        };
        let d = &self.settings.draft;
        self.fill.extend([
            (show_title_field(), d.title.clone()),
            (show_summary_field(), d.summary.clone()),
            (show_image_field(), d.image.clone()),
            (show_tags_field(), d.tags.clone()),
            (show_start_field(), d.start.clone()),
        ]);
        self.notice.clear();
        self.settings.sub = Some(sub);
    }

    pub fn shows_providers(&self) -> bool {
        self.modal == Some(Modal::Settings) && self.settings.tab == Tab::Provider
    }

    pub fn forget_account(&mut self) {
        self.account = None;
        self.requested = false;
        self.settings = SettingsState {
            tab: self.settings.tab,
            ..SettingsState::default()
        };
        self.modal = None;
    }

    pub fn close_modal(&mut self) {
        if self.modal == Some(Modal::Settings) && self.settings.sub.take().is_some() {
            self.notice.clear();
            return;
        }
        if self.modal == Some(Modal::Topup) {
            self.intents.push(LiveIntent::Refresh);
        }
        self.modal = None;
        self.menu = None;
    }

    pub(crate) fn apply_settings(&mut self, r: &Responses, q: &Query) {
        if self.modal != Some(Modal::Settings) {
            return;
        }
        let filled = self.fill.is_empty();
        if filled {
            self.settings.nwc_text = q.field_text(nwc_field()).trim().to_string();
            if matches!(self.settings.sub, Some(Sub::Schedule | Sub::Edit(_))) {
                let d = &mut self.settings.draft;
                d.title = q.field_text(show_title_field()).to_string();
                d.summary = q.field_text(show_summary_field()).to_string();
                d.image = q.field_text(show_image_field()).to_string();
                d.tags = q.field_text(show_tags_field()).to_string();
            }
            if matches!(self.settings.sub, Some(Sub::Schedule | Sub::Reschedule(_))) {
                self.settings.draft.start = q.field_text(show_start_field()).to_string();
            }
        }
        for (tab, _) in TABS {
            if r.clicked(tab_button(tab)) {
                self.select_tab(tab);
            }
        }
        if r.clicked(schedule_button()) {
            self.open_sub(Sub::Schedule);
        }
        if r.clicked(done_button()) {
            self.settings.sub = None;
        }
        if r.clicked(show_upload()) && !self.editor.uploading {
            self.editor.uploading = true;
            self.editor.upload_error.clear();
            self.intents.push(LiveIntent::Editor(EditorIntent::Upload));
        }
        if r.clicked(submit_button()) {
            self.submit_sub();
        }
        if r.clicked(nwc_enable()) && self.settings.nwc_text.starts_with(NWC_SCHEME) {
            self.settings.nwc_done = None;
            let uri = Secret(self.settings.nwc_text.clone());
            self.ask(SettingsIntent::SetNwc(Some(uri)));
        }
        if r.clicked(nwc_remove()) {
            self.settings.nwc_done = None;
            self.ask(SettingsIntent::SetNwc(None));
        }
        if r.clicked(all_providers()) {
            self.modal = None;
            self.goto = Some(Page::Providers);
        }
        self.apply_shows(r);
    }

    fn submit_sub(&mut self) {
        let draft = &self.settings.draft;
        let intent = match &self.settings.sub {
            Some(Sub::Schedule) if draft.valid() => Some(SettingsIntent::Schedule(draft.clone())),
            Some(Sub::Reschedule(s)) => s
                .stream_id
                .clone()
                .zip(future_start(&draft.start))
                .map(|(stream_id, starts)| SettingsIntent::Reschedule { stream_id, starts }),
            Some(Sub::Edit(s)) => Some(SettingsIntent::Edit {
                show: s.clone(),
                draft: draft.clone(),
            }),
            _ => None,
        };
        if let Some(intent) = intent {
            self.ask(intent);
        }
    }

    fn apply_shows(&mut self, r: &Responses) {
        let url = self.current_key().map(|e| e.url.clone());
        if let Some(Sub::Scheduled { key, .. }) = &self.settings.sub {
            if r.clicked(show_key_copy(0)) {
                self.intents.push(LiveIntent::Copy(key.clone()));
                self.copied = Some(show_key_copy(0));
            }
            if r.clicked(show_url_copy(0))
                && let Some(url) = url
            {
                self.intents.push(LiveIntent::Copy(url));
                self.copied = Some(show_url_copy(0));
            }
            return;
        }
        let Some(shows) = &self.settings.shows else {
            return;
        };
        let mut open = None;
        let mut delete = None;
        for (i, s) in shows.iter().enumerate() {
            if r.clicked(show_key_copy(i)) {
                self.intents.push(LiveIntent::Copy(s.key.clone()));
                self.copied = Some(show_key_copy(i));
            }
            if r.clicked(show_url_copy(i))
                && let Some(url) = &url
            {
                self.intents.push(LiveIntent::Copy(url.clone()));
                self.copied = Some(show_url_copy(i));
            }
            if r.clicked(show_button(ShowAction::Reschedule, i)) {
                open = Some(Sub::Reschedule(s.clone()));
            }
            if r.clicked(show_button(ShowAction::Edit, i)) {
                open = Some(Sub::Edit(s.clone()));
            }
            if r.clicked(show_button(ShowAction::Delete, i))
                && let Some(id) = &s.stream_id
            {
                delete = Some(id.clone());
            }
        }
        if let Some(id) = delete {
            self.ask(SettingsIntent::Delete(id));
        }
        if let Some(sub) = open {
            self.open_sub(sub);
        }
    }

    pub(crate) fn settings_body(&self, t: &mut Tree, a: &AccountView, outside: Outside<'_>) {
        if let Some(sub) = &self.settings.sub {
            self.sub_body(t, sub);
            return;
        }
        let inner = inner_width(t);
        let small = t.width < SM_DP;
        t.col().part("dash_tab_rule").w(inner).align(Align::Stretch);
        t.scroll_x(tabs_scroll()).part("dash_tabs").w(inner);
        let row = t.row().part("dash_tab_row");
        if !small {
            row.w(inner);
        }
        for (i, (tab, label)) in TABS.into_iter().enumerate() {
            let part = if tab == self.settings.tab {
                "dash_tab_on"
            } else {
                "dash_tab"
            };
            t.row()
                .part(part)
                .id(tab_button(tab))
                .focusable()
                .selected(tab == self.settings.tab)
                .named(&format!("tab.{i}"));
            t.text(&format!("{part}_text"), label)
                .named(&format!("tab.{i}.text"));
            t.end();
        }
        t.end();
        t.end();
        t.end();
        match self.settings.tab {
            Tab::Restream => self.restream_tab(t, a),
            Tab::Keys => self.keys_tab(t),
            Tab::Topup => self.nwc_tab(t, a),
            Tab::Provider => self.provider_tab(t, outside),
        }
    }

    fn restream_tab(&self, t: &mut Tree, a: &AccountView) {
        t.col().part("dash_body").align(Align::Stretch);
        t.text("dash_text", RESTREAM_TEXT).named("text");
        if !a.forwards.is_empty() {
            section(t, "Sending to", "sending");
            t.col().part("dash_list").align(Align::Stretch);
            for (i, f) in a.forwards.iter().enumerate() {
                let part = if i + 1 == a.forwards.len() {
                    "dash_row_last"
                } else {
                    "dash_row"
                };
                t.row().part(part).align(Align::Center);
                t.text("dash_row_name", &f.name)
                    .flex(1.0)
                    .named(&format!("forward.{i}"));
                button(
                    t,
                    "dash_button",
                    forward_remove(i),
                    &format!("forward.{i}.remove"),
                    "Remove",
                );
                t.end();
            }
            t.end();
            t.end();
        }
        section(t, "Add a destination", "add");
        t.col().part("dash_form").align(Align::Stretch);
        let half = (inner_width(t) - 8.0) * 0.5;
        if t.width < SM_DP {
            self.select_box(t, IntroSelect::Platform, 40.0, false, Some(inner_width(t)));
            self.input_box(
                t,
                forward_name_field(),
                "Display name",
                "input.1",
                40.0,
                false,
            );
        } else {
            t.row().gaps(8.0, 8.0).align(Align::Stretch);
            self.select_box(t, IntroSelect::Platform, 40.0, false, Some(half));
            self.input_box(
                t,
                forward_name_field(),
                "Display name",
                "input.1",
                40.0,
                true,
            );
            t.end();
        }
        let hint = if self.service() == Service::Custom {
            "rtmp://"
        } else {
            "Stream key"
        };
        self.secret_box(t, forward_target_field(), hint, "input.2");
        primary(t, forward_add(), "button.0", "Add forward", true);
        t.end();
        t.end();
        t.end();
    }

    pub fn service(&self) -> Service {
        SERVICES[self.platform.min(SERVICES.len() - 1)]
    }

    fn keys_tab(&self, t: &mut Tree) {
        let small = t.width < SM_DP;
        t.col().part("dash_body_tight").align(Align::Stretch);
        t.grid(if small { 1 } else { 2 }).gaps(8.0, 8.0);
        for (i, (name, text)) in [
            ("Primary key", PRIMARY_KEY_TEXT),
            ("Show key", SHOW_KEY_TEXT),
        ]
        .into_iter()
        .enumerate()
        {
            t.col().part("dash_tip").align(Align::Stretch);
            t.text("dash_tip_name", name);
            t.text("dash_text", text).named(&format!("tip.{i}"));
            t.end();
        }
        t.end();
        t.row().part("dash_head").align(Align::Center);
        t.text("dash_title", "Your shows").flex(1.0).named("shows");
        button(
            t,
            "dash_accent",
            schedule_button(),
            "button.schedule",
            "Schedule a show",
        );
        t.end();
        match &self.settings.shows {
            None => {
                if self.notice.is_empty() {
                    t.busy();
                }
            }
            Some(shows) if shows.is_empty() => {
                t.text("dash_empty", NO_SHOWS_TEXT).named("empty");
            }
            Some(shows) => {
                t.col().part("dash_list").align(Align::Stretch);
                for (i, s) in shows.iter().enumerate() {
                    self.show_row(t, i, s, i + 1 == shows.len());
                }
                t.end();
            }
        }
        t.end();
    }

    fn show_row(&self, t: &mut Tree, i: usize, s: &Show, last: bool) {
        let name = format!("show.{i}");
        t.col()
            .part(if last { "dash_show_last" } else { "dash_show" })
            .align(Align::Stretch)
            .named(&name);
        t.row().part("dash_head").align(Align::Start);
        t.col().flex(1.0).align(Align::Stretch);
        let title = if s.title.is_empty() {
            "Untitled show"
        } else {
            &s.title
        };
        t.text("dash_show_name", title)
            .named(&format!("{name}.title"));
        t.text("dash_note", &s.when())
            .named(&format!("{name}.when"));
        t.end();
        t.row().part("dash_pill");
        t.text("dash_pill_text", &s.status.to_uppercase())
            .named(&format!("{name}.state"));
        t.end();
        t.end();
        let small = t.width < SM_DP;
        t.grid(if small { 1 } else { 2 }).gaps(8.0, 8.0);
        self.key_fields(t, i, &s.key);
        t.end();
        t.row().part("dash_actions");
        for (action, part, label) in [
            (ShowAction::Reschedule, "dash_button", "Reschedule"),
            (ShowAction::Edit, "dash_button", "Edit details"),
            (ShowAction::Delete, "dash_danger", "Delete"),
        ] {
            if s.offers(action) {
                button(
                    t,
                    part,
                    show_button(action, i),
                    &format!("{name}.{}", label.to_lowercase()),
                    label,
                );
            }
        }
        t.end();
        t.end();
    }

    fn key_fields(&self, t: &mut Tree, i: usize, key: &str) {
        if let Some(e) = self.current_key() {
            copyable(
                t,
                "Server URL",
                &format!("show.{i}.url"),
                &e.url,
                show_url_copy(i),
                self.copied,
            );
        }
        let hidden = SECRET_DOT.repeat(key.chars().count());
        copyable(
            t,
            "Stream key",
            &format!("show.{i}.key"),
            &hidden,
            show_key_copy(i),
            self.copied,
        );
    }

    fn sub_body(&self, t: &mut Tree, sub: &Sub) {
        t.col().part("dash_body").align(Align::Stretch);
        let labelled = |t: &mut Tree, label: &str| {
            t.col().part("dash_input").align(Align::Stretch);
            t.text("dash_label", label);
        };
        let d = &self.settings.draft;
        match sub {
            Sub::Schedule | Sub::Edit(_) => {
                labelled(t, "Title");
                self.input_box(
                    t,
                    show_title_field(),
                    "Name of the show",
                    "show.title",
                    40.0,
                    false,
                );
                t.end();
                labelled(t, "Summary");
                t.col()
                    .part("intro_box")
                    .align(Align::Stretch)
                    .named("show.summary");
                t.field(show_summary_field(), "")
                    .part("intro_plain")
                    .surface_none()
                    .multiline(SUMMARY_ROWS);
                t.end();
                t.end();
                labelled(t, "Cover Image");
                t.row().gaps(8.0, 8.0).align(Align::Stretch);
                self.input_box(t, show_image_field(), "https://", "show.image", 40.0, true);
                self.upload_button(t, t.width >= SM_DP, show_upload(), "show.upload");
                t.end();
                if !self.editor.upload_error.is_empty() {
                    t.text("dash_error", &self.editor.upload_error)
                        .named("show.upload.error");
                }
                t.end();
                labelled(t, "Tags");
                self.input_box(
                    t,
                    show_tags_field(),
                    "Separate with commas",
                    "show.tags",
                    40.0,
                    false,
                );
                t.end();
                if matches!(sub, Sub::Schedule) {
                    labelled(t, "Start time");
                    self.start_box(t);
                    t.end();
                    primary(
                        t,
                        submit_button(),
                        "button.submit",
                        "Schedule show",
                        d.valid(),
                    );
                } else {
                    primary(t, submit_button(), "button.submit", "Save", true);
                }
            }
            Sub::Scheduled { title, key } => {
                t.text(
                    "dash_text",
                    &format!(
                        "Put this in OBS once. The key is reusable for every episode of {title}."
                    ),
                )
                .named("text");
                self.key_fields(t, 0, key);
                button(t, "dash_neutral", done_button(), "button.done", "Done");
            }
            Sub::Reschedule(_) => {
                t.text(
                    "dash_text",
                    "The next episode uses the same key, page and chat.",
                )
                .named("text");
                labelled(t, "Start time");
                self.start_box(t);
                t.end();
                primary(
                    t,
                    submit_button(),
                    "button.submit",
                    "Reschedule",
                    future_start(&d.start).is_some(),
                );
            }
        }
        t.end();
    }

    fn start_box(&self, t: &mut Tree) {
        self.input_box(
            t,
            show_start_field(),
            "MM/DD/YYYY, HH:MM AM",
            "show.start",
            40.0,
            false,
        );
    }

    fn secret_box(&self, t: &mut Tree, id: Id, placeholder: &str, name: &str) {
        t.col()
            .part("intro_box")
            .h(40.0)
            .align(Align::Stretch)
            .named(name);
        t.field(id, placeholder)
            .part("intro_plain")
            .surface_none()
            .h(24.0)
            .keyboard(KeyboardHint::Password);
        t.end();
    }

    fn nwc_tab(&self, t: &mut Tree, a: &AccountView) {
        section(t, "Nostr Wallet Connect (NWC)", "nwc");
        if a.has_nwc {
            t.row().part("dash_good");
            t.text("dash_good_text", NWC_READY).flex(1.0).named("ready");
            t.end();
            button(
                t,
                "dash_remove",
                nwc_remove(),
                "button.remove",
                "Remove NWC",
            );
        } else {
            t.text("dash_text", NWC_TEXT).named("text");
            self.input_box(t, nwc_field(), NWC_PLACEHOLDER, "input.0", 40.0, false);
            let typed = !self.settings.nwc_text.is_empty();
            let valid = self.settings.nwc_text.starts_with(NWC_SCHEME);
            if typed && !valid {
                t.text(
                    "dash_error",
                    "NWC URI must start with 'nostr+walletconnect://'",
                )
                .named("invalid");
            }
            let part = sized(
                t,
                if valid {
                    "dash_neutral"
                } else {
                    "dash_neutral_off"
                },
            );
            t.row()
                .part(&part)
                .id(nwc_enable())
                .focusable()
                .disabled(!valid)
                .align(Align::Center)
                .justify(Justify::Center)
                .named("button.0");
            t.text(&format!("{part}_text"), "Enable NWC")
                .named("button.0.text");
            t.end();
        }
        if let Some(done) = self.settings.nwc_done {
            t.row().part("dash_good");
            t.text("dash_good_text", done).flex(1.0).named("done");
            t.end();
        }
        t.text("dash_small", NWC_NOTE).named("note");
        t.end();
    }

    fn provider_tab(&self, t: &mut Tree, outside: Outside<'_>) {
        let Outside {
            view,
            providers,
            thumbs,
        } = outside;
        t.col().part("dash_body_tight").align(Align::Stretch);
        t.text("dash_text", PROVIDER_TEXT).named("text");
        t.col().gap(Space::Md).align(Align::Stretch);
        let from = thumbs.len();
        for entry in view
            .social
            .providers
            .iter()
            .enumerate()
            .take(SHOWN_PROVIDERS)
        {
            crate::providers_page::card(t, view, providers, thumbs, entry);
        }
        for thumb in &mut thumbs[from..] {
            thumb.layer = ThumbLayer::Pinned;
        }
        t.end();
        t.row()
            .part("dash_link")
            .id(all_providers())
            .focusable()
            .align(Align::Center)
            .align_self(Align::Start, Align::Inherit)
            .named("link.all");
        t.text("dash_link_text", "View all providers");
        t.end();
        t.end();
    }
}
