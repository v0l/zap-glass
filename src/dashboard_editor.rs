use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use chrono::{Local, NaiveDateTime, TimeZone};
use glasswork::core::flow::{Edges, Justify};
use glasswork::core::text_field::TextField;
use glasswork::core::text_focus::KeyboardHint;
use glasswork::widgets::{Align, Id, Query, Responses, Tree};
use nostr::event::{Event, EventBuilder, FinalizeUnsignedEvent, Kind, Tag};
use nostr::filter::{Filter, SingleLetterTag};
use nostr::key::PublicKey;
use nostr::types::Timestamp;
use serde_json::Value;
use zap_stream_api_common::PatchEvent;

use crate::dialog::{self, Kind as DialogKind, Modal as Shell};
use crate::event_cache::EventCache;
use crate::feed;
use crate::home::SM_DP;
use crate::live_api::{LiveApi, spec};
use crate::live_dashboard::{Modal, modal_close, modal_dialog, site_check};
use crate::live_screen::{InfoForm, LiveIntent, LiveScreen, WARNING_TEXT};
use crate::loader::unix_now;
use crate::model::{CATEGORIES, LIVE_EVENT_KIND, RawEvent};
use crate::signer::Signer;

pub const GOAL_KIND: u16 = 9041;
pub const MSATS_PER_SAT: u64 = 1000;
pub const RATE_KIND: u16 = 1009;
pub const RATE_AUTHOR: &str = "npub1sn0rtcjcf543gj4wsg7fa59s700d5ztys5ctj0g69g2x6802npjqhjjtws";
const RATE_SYMBOL: &str = "BTCUSD";
const SATS_PER_BTC: f64 = 1e8;
const GAME_LIMIT: &str = "10";
pub const SEARCH_PAUSE: Duration = Duration::from_millis(500);
const IGDB_COVERS: &str = "https://images.igdb.com/igdb/image/upload/t_cover_big";
const START_FORMAT: &str = "%m/%d/%Y, %I:%M %p";
const START_FORMATS: [&str; 3] = [START_FORMAT, "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M"];
const WIDE_TEXT_DP: f32 = 1280.0;
const HEAD_DP: f32 = 56.0;
const SHEET_TALL: f32 = 0.92;
const SUMMARY_ROWS: u32 = 5;
const PREVIEW_MAX_H_DP: f32 = 200.0;
const PREVIEW_RATIO: f32 = 16.0 / 9.0;
const AMOUNT_DP: f32 = 193.0;
const AMOUNT_SMALL_DP: f32 = 151.0;
const UNIT_DP: f32 = 101.0;
const COVER_RATIO: f32 = 264.0 / 374.0;
const UNITS: [&str; 2] = ["SATS", "USD"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamStatus {
    Live,
    Planned,
    Ended,
}

impl StreamStatus {
    pub const ALL: [StreamStatus; 3] = [
        StreamStatus::Live,
        StreamStatus::Planned,
        StreamStatus::Ended,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            StreamStatus::Live => "live",
            StreamStatus::Planned => "planned",
            StreamStatus::Ended => "ended",
        }
    }

    pub fn parse(text: &str) -> Option<StreamStatus> {
        StreamStatus::ALL.into_iter().find(|s| s.tag() == text)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub cover: Option<String>,
}

impl Game {
    pub fn internal(id: &str) -> Option<Game> {
        let c = CATEGORIES
            .iter()
            .find(|c| id == c.id || id.strip_prefix("internal:") == Some(c.id))?;
        Some(Game {
            id: format!("internal:{}", c.id),
            name: c.name.to_string(),
            cover: None,
        })
    }

    pub fn from_api(v: &Value) -> Option<Game> {
        let id = match v.get("id")? {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return None,
        };
        let id = if id.contains(':') {
            id
        } else {
            format!("igdb:{id}")
        };
        Some(Game {
            id,
            name: v.get("name")?.as_str()?.to_string(),
            cover: v
                .pointer("/cover/image_id")
                .and_then(Value::as_str)
                .map(|image| format!("{IGDB_COVERS}/{image}.jpg")),
        })
    }
}

pub fn internal_games(query: &str) -> Vec<Game> {
    let q = query.to_lowercase();
    CATEGORIES
        .iter()
        .filter(|c| c.id.contains(&q) || c.tags.iter().any(|t| t.contains(&q)))
        .filter_map(|c| Game::internal(c.id))
        .collect()
}

pub fn is_game_tag(tag: &str) -> bool {
    let Some((prefix, id)) = tag.split_once(':') else {
        return false;
    };
    let word = |s: &str, digits: bool| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphabetic() || c == '-' || (digits && c.is_ascii_digit()))
    };
    word(prefix, false) && word(id, true)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub summary: String,
    pub image: String,
    pub stream: String,
    pub recording: String,
    pub status: Option<StreamStatus>,
    pub starts: Option<u64>,
    pub tags: Vec<String>,
    pub game: Option<String>,
    pub content_warning: bool,
    pub goal: String,
    pub goal_name: String,
    pub goal_amount: String,
    pub goal_usd: bool,
}

fn tag_of<'a>(e: &'a RawEvent, name: &str) -> Option<&'a str> {
    e.tags
        .iter()
        .find(|t| t.len() > 1 && t[0] == name)
        .map(|t| t[1].as_str())
}

fn web_url(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn playlist_url(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    web_url(&lower) && (lower.ends_with(".m3u8") || lower.ends_with(".m3u"))
}

pub fn d_tag(e: &RawEvent) -> Option<&str> {
    tag_of(e, "d")
}

impl Draft {
    pub fn set_tags<'a>(&mut self, tags: impl IntoIterator<Item = &'a str>) {
        self.tags.clear();
        self.game = None;
        for t in tags {
            if !is_game_tag(t) {
                self.add_tag(t);
            } else if self.game.is_none() {
                self.game = Some(t.to_string());
            }
        }
    }

    pub fn add_tag(&mut self, tag: &str) {
        let tag = tag.trim();
        if !tag.is_empty() && !self.tags.iter().any(|t| t == tag) {
            self.tags.push(tag.to_string());
        }
    }

    pub fn from_details(d: &InfoForm) -> Draft {
        let mut out = Draft {
            title: d.title.clone(),
            summary: d.summary.clone(),
            image: d.image.clone(),
            content_warning: d.content_warning,
            goal: d.goal.clone(),
            status: Some(StreamStatus::Live),
            ..Draft::default()
        };
        out.set_tags(d.tags.iter().map(String::as_str));
        out
    }

    pub fn from_event(e: &RawEvent) -> Draft {
        let text = |name: &str| tag_of(e, name).unwrap_or_default().to_string();
        let mut out = Draft {
            title: text("title"),
            summary: text("summary"),
            image: text("image"),
            stream: text("streaming"),
            recording: text("recording"),
            status: Some(
                tag_of(e, "status")
                    .and_then(StreamStatus::parse)
                    .unwrap_or(StreamStatus::Live),
            ),
            starts: tag_of(e, "starts").and_then(|v| v.parse().ok()),
            content_warning: tag_of(e, "content-warning").is_some(),
            goal: text("goal"),
            ..Draft::default()
        };
        out.set_tags(
            e.tags
                .iter()
                .filter(|t| t.len() > 1 && t[0] == "t")
                .map(|t| t[1].as_str()),
        );
        out
    }

    pub fn can_save(&self, editing: bool) -> bool {
        editing || self.problem().is_none()
    }

    pub fn problem(&self) -> Option<&'static str> {
        if self.title.chars().count() < 2 {
            return Some("the title needs at least 2 characters");
        }
        if !playlist_url(&self.stream) {
            return Some("the stream URL must be an http(s) .m3u8 playlist");
        }
        if !self.image.is_empty() && !web_url(&self.image) {
            return Some("the cover image must be an http(s) URL");
        }
        None
    }

    pub fn new_goal(&self) -> Option<(&str, f64)> {
        let amount: f64 = self.goal_amount.trim().parse().ok()?;
        let name = self.goal_name.trim();
        (self.goal.is_empty() && !name.is_empty() && amount.is_finite() && amount > 0.0)
            .then_some((name, amount))
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut out: Vec<String> = self.tags.iter().map(|t| t.trim().to_string()).collect();
        out.extend(self.game.clone());
        out
    }

    pub fn event_tags(&self, prior: Option<&RawEvent>, now: u64) -> Vec<Vec<String>> {
        let now = now.to_string();
        let d = prior.and_then(d_tag).unwrap_or(&now);
        let status = self.status.unwrap_or(StreamStatus::Live);
        let starts = self.starts.map_or_else(|| now.clone(), |s| s.to_string());
        let pair = |k: &str, v: &str| vec![k.to_string(), v.to_string()];
        let mut tags = vec![
            pair("d", d),
            pair("title", &self.title),
            pair("summary", &self.summary),
            pair("image", &self.image),
            pair("status", status.tag()),
            pair("starts", &starts),
        ];
        if status == StreamStatus::Live {
            tags.push(pair("streaming", &self.stream));
        }
        if status == StreamStatus::Ended {
            let ends = prior.and_then(|e| tag_of(e, "ends")).unwrap_or(&now);
            tags.push(pair("ends", ends));
            if !self.recording.is_empty() {
                tags.push(pair("recording", &self.recording));
            }
        }
        tags.extend(self.tags.iter().map(|t| pair("t", t.trim())));
        if self.content_warning {
            tags.push(pair("content-warning", WARNING_TEXT));
        }
        if !self.goal.is_empty() {
            tags.push(pair("goal", &self.goal));
        }
        if let Some(game) = &self.game {
            tags.push(pair("t", game));
        }
        tags
    }

    pub fn to_patch(&self, id: Option<String>) -> PatchEvent {
        let mut form = InfoForm {
            title: self.title.clone(),
            summary: self.summary.clone(),
            image: self.image.clone(),
            tags: self.all_tags(),
            content_warning: self.content_warning,
            goal: self.goal.clone(),
        }
        .to_patch();
        form.id = id;
        form
    }
}

pub fn start_text(at: u64) -> String {
    Local
        .timestamp_opt(at as i64, 0)
        .earliest()
        .map(|t| t.format(START_FORMAT).to_string())
        .unwrap_or_default()
}

pub fn parse_start(text: &str) -> Option<u64> {
    let text = text.trim();
    let naive = START_FORMATS
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())?;
    let at = Local.from_local_datetime(&naive).earliest()?;
    u64::try_from(at.timestamp()).ok()
}

pub fn usd_to_sats(usd: f64, ask: f64) -> u64 {
    if !usd.is_finite() || !ask.is_finite() || ask <= 0.0 {
        return 0;
    }
    (usd / ask * SATS_PER_BTC).round() as u64
}

async fn newest_everywhere(relays: &[String], wait: Duration, filter: Filter) -> Option<Event> {
    let reading = feed::read(relays, vec![filter], wait, &EventCache::none());
    let answer = reading.until_every_relay_ends().await;
    answer.events.into_iter().max_by_key(|e| e.created_at)
}

pub(crate) async fn send(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    builder: EventBuilder,
) -> Result<Event> {
    let who = signer.public_key().await?;
    let event = signer.sign_event(builder.finalize_unsigned(who)).await?;
    let sent = crate::chat_net::publish(relays, &event, wait).await?;
    let accepted = sent.iter().filter(|p| p.ok).count();
    if accepted == 0 {
        let why = sent.first().map_or("no relay", |p| p.detail.as_str());
        bail!("no relay accepted the event: {why}");
    }
    tracing::info!(event = %event.id, kind = event.kind.as_u16(), relays = accepted, "published");
    Ok(event)
}

pub async fn publish_goal(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    name: &str,
    sats: u64,
) -> Result<String> {
    if sats == 0 {
        bail!("the goal amount must be at least 1 sat");
    }
    let msats = sats
        .checked_mul(MSATS_PER_SAT)
        .context("the goal amount is too large")?;
    let mut relay_tag = vec!["relays".to_string()];
    relay_tag.extend(relays.iter().cloned());
    let tags = vec![
        Tag::parse(["amount", &msats.to_string()])?,
        Tag::parse(relay_tag)?,
    ];
    let builder = EventBuilder::new(Kind::Custom(GOAL_KIND), name).tags(tags);
    let event = send(signer, relays, wait, builder).await?;
    Ok(event.id.to_hex())
}

pub async fn goals(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    cache: &EventCache,
    mut each: impl FnMut(Vec<(String, String)>),
) -> Result<Vec<(String, String)>> {
    let who = signer.public_key().await?;
    let filter = Filter::new().kind(Kind::Custom(GOAL_KIND)).author(who);
    let mut reading = feed::read(relays, vec![filter], wait, cache);
    let mut found: BTreeMap<(std::cmp::Reverse<Timestamp>, String), String> = BTreeMap::new();
    let listed = |found: &BTreeMap<_, String>| {
        found
            .iter()
            .map(|((_, id), name): (&(_, String), &String)| (id.clone(), name.clone()))
            .collect::<Vec<_>>()
    };
    while let Some(e) = reading.next().await {
        found.insert(
            (std::cmp::Reverse(e.created_at), e.id.to_hex()),
            e.content.clone(),
        );
        each(listed(&found));
    }
    tracing::info!(goals = found.len(), "goals read");
    Ok(listed(&found))
}

pub async fn own_stream(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    d: &str,
) -> Result<RawEvent> {
    let who = signer.public_key().await?;
    let filter = Filter::new()
        .kind(Kind::Custom(LIVE_EVENT_KIND))
        .author(who)
        .identifier(d);
    newest_everywhere(relays, wait, filter)
        .await
        .map(|e| crate::fetch::raw(&e))
        .with_context(|| format!("no stream of yours with d tag {d} on the relays"))
}

pub async fn btc_usd(relays: &[String], wait: Duration) -> Result<f64> {
    let filter = Filter::new()
        .kind(Kind::Custom(RATE_KIND))
        .author(PublicKey::parse(RATE_AUTHOR)?)
        .custom_tag(SingleLetterTag::from_char('d').unwrap(), RATE_SYMBOL)
        .limit(1);
    let mut reading = feed::read(relays, vec![filter], wait, &EventCache::none());
    let price = |e: Event| {
        e.tags.iter().find_map(|t| {
            let t = t.as_slice();
            (t.len() > 2 && t[0] == "d" && t[1] == RATE_SYMBOL)
                .then(|| t[2].parse().ok())
                .flatten()
        })
    };
    while let Some(e) = reading.next().await {
        if let Some(usd) = price(e) {
            return Ok(usd);
        }
    }
    bail!("no BTC price found on your relays, enter the amount in sats")
}

pub async fn make_goal(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    draft: &Draft,
) -> Result<Option<String>> {
    let Some((name, amount)) = draft.new_goal() else {
        return Ok(None);
    };
    let sats = if draft.goal_usd {
        usd_to_sats(amount, btc_usd(relays, wait).await?)
    } else {
        amount.round() as u64
    };
    publish_goal(signer, relays, wait, name, sats)
        .await
        .map(Some)
}

pub async fn publish_stream(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    draft: &Draft,
    prior: Option<&RawEvent>,
) -> Result<Event> {
    let tags = draft
        .event_tags(prior, unix_now())
        .into_iter()
        .map(Tag::parse)
        .collect::<Result<Vec<_>, _>>()?;
    let builder = EventBuilder::new(Kind::Custom(LIVE_EVENT_KIND), "").tags(tags);
    send(signer, relays, wait, builder).await
}

pub async fn patch_stream(
    api: &LiveApi,
    signer: &dyn Signer,
    draft: &Draft,
    id: Option<&str>,
) -> Result<()> {
    if let Some(id) = id.filter(|i| !i.is_empty()) {
        api.set_event(signer, &draft.to_patch(Some(id.to_string())))
            .await?;
    }
    api.set_event(signer, &draft.to_patch(None)).await
}

pub async fn search_games(api: &LiveApi, signer: &dyn Signer, query: &str) -> Result<Vec<Game>> {
    let found: Vec<Value> = api
        .call(
            signer,
            spec("games.search"),
            None,
            &[("q", query.to_string()), ("limit", GAME_LIMIT.to_string())],
            None,
        )
        .await?;
    Ok(found.iter().filter_map(Game::from_api).collect())
}

pub async fn game(api: &LiveApi, signer: &dyn Signer, id: &str) -> Result<Game> {
    let short = id.split_once(':').map_or(id, |(_, i)| i);
    let found: Value = api
        .call(signer, spec("games.get"), Some(short), &[], None)
        .await?;
    Game::from_api(&found).ok_or_else(|| anyhow!("unknown category {id}"))
}

pub async fn upload_cover(
    signer: Arc<dyn Signer>,
    relays: &[String],
    (wait, cache): (Duration, &EventCache),
    server: Option<&str>,
    data: Vec<u8>,
    deadline: Duration,
) -> Result<String> {
    if !crate::media::mime_of(&data).starts_with("image/") {
        bail!("that file is not a picture");
    }
    let server = match server {
        Some(s) => s.to_string(),
        None => crate::publish::first_servers(&*signer, relays, wait, cache)
            .await?
            .into_iter()
            .next()
            .context("no media server")?,
    };
    let blob = crate::publish::send_bytes(&server, data, signer, Some(deadline)).await?;
    Ok(blob.url)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Provider,
    New,
    Manual(Box<RawEvent>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Goal,
    Unit,
}

#[derive(Debug, Default)]
pub struct Editor {
    pub mode: Mode,
    pub draft: Draft,
    pub game: Option<Game>,
    pub goals: Vec<(String, String)>,
    pub games: Vec<Game>,
    pub query: String,
    pub menu: Option<Menu>,
    pub saving: bool,
    pub uploading: bool,
    pub error: String,
    pub upload_error: String,
    pub provider_id: Option<String>,
    start_text: String,
    searches: Arc<AtomicU64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorIntent {
    Goals,
    Game(String),
    Search(String),
    Upload,
    Save {
        draft: Box<Draft>,
        mode: Mode,
        provider_id: Option<String>,
    },
}

#[derive(Debug)]
pub enum EditorNews {
    Goals(Vec<(String, String)>),
    Game(Game),
    Games(String, Vec<Game>),
    Image(String),
    UploadFailed(String),
    GoalMade(String),
    Published(RawEvent),
    Saved,
    Failed(String),
}

impl Editor {
    pub fn searches(&self) -> Arc<AtomicU64> {
        self.searches.clone()
    }

    pub fn editing(&self) -> bool {
        self.mode != Mode::New
    }

    pub fn stream_fields(&self) -> bool {
        self.mode != Mode::Provider
    }

    pub fn can_save(&self) -> bool {
        !self.saving && self.draft.can_save(self.editing())
    }
}

pub fn title_field() -> Id {
    Id::new("editor-title")
}
pub fn summary_field() -> Id {
    Id::new("editor-summary")
}
pub fn image_field() -> Id {
    Id::new("editor-image")
}
pub fn upload() -> Id {
    Id::new("editor-upload")
}
pub fn stream_field() -> Id {
    Id::new("editor-stream")
}
pub fn status_pill(s: StreamStatus) -> Id {
    Id::new("editor-status").index(s as u32)
}
pub fn start_field() -> Id {
    Id::new("editor-start")
}
pub fn recording_field() -> Id {
    Id::new("editor-recording")
}
pub fn category_field() -> Id {
    Id::new("editor-category")
}
pub fn category_menu() -> Id {
    Id::new("editor-category-menu")
}
pub fn category_option(i: usize) -> Id {
    Id::new("editor-category-option").index(i as u32)
}
pub fn category_clear() -> Id {
    Id::new("editor-category-clear")
}
pub fn tag_field() -> Id {
    Id::new("editor-tag")
}
pub fn tag_remove(i: usize) -> Id {
    Id::new("editor-tag-remove").index(i as u32)
}
pub fn goal_select() -> Id {
    Id::new("editor-goal")
}
pub fn goal_menu() -> Id {
    Id::new("editor-goal-menu")
}
pub fn goal_option(i: usize) -> Id {
    Id::new("editor-goal-option").index(i as u32)
}
pub fn goal_name_field() -> Id {
    Id::new("editor-goal-name")
}
pub fn goal_amount_field() -> Id {
    Id::new("editor-goal-amount")
}
pub fn unit_select() -> Id {
    Id::new("editor-unit")
}
pub fn unit_menu() -> Id {
    Id::new("editor-unit-menu")
}
pub fn unit_option(i: usize) -> Id {
    Id::new("editor-unit-option").index(i as u32)
}
pub fn warning_check() -> Id {
    Id::new("editor-warning")
}
pub fn save() -> Id {
    Id::new("editor-save")
}
pub fn editor_scroll() -> Id {
    Id::new("editor-scroll")
}

pub fn fill_field(field: &mut TextField, id: Id, text: &str) {
    let own = [
        title_field(),
        summary_field(),
        image_field(),
        stream_field(),
        start_field(),
        recording_field(),
        category_field(),
        tag_field(),
        goal_name_field(),
        goal_amount_field(),
    ];
    if own.contains(&id) {
        *field = TextField::new(usize::MAX);
        field.set_multiline(id == summary_field());
    }
    field.set_text(text);
}

fn named_field(t: &mut Tree, label: &str, name: &str) {
    t.col().part("editor_field").align(Align::Stretch);
    t.text("intro_label", label).named(&format!("{name}.label"));
}

pub(crate) fn select(t: &mut Tree, part: &str, id: Id, text: &str, name: &str, w: Option<f32>) {
    let row = t
        .row()
        .part(part)
        .align(Align::Center)
        .id(id)
        .focusable()
        .named(name);
    if let Some(w) = w {
        row.w(w);
    }
    t.text("intro_select_text", text).flex(1.0).shrinks();
    t.svg("editor_chevron", "chevron-down");
    t.end();
}

pub(crate) fn options(
    t: &mut Tree,
    menu: Id,
    anchor: Id,
    (width, tall): (f32, Option<(Id, f32)>),
    option: fn(usize) -> Id,
    labels: &[&str],
    name: &str,
) {
    t.menu(menu, anchor);
    if let Some((scroll, max_h)) = tall {
        t.scroll(scroll).max_h(max_h);
    }
    t.col()
        .part("intro_menu")
        .gaps(0.0, 4.0)
        .align(Align::Stretch)
        .w(width);
    for (i, label) in labels.iter().enumerate() {
        t.row()
            .part("intro_option")
            .id(option(i))
            .focusable()
            .named(&format!("{name}.option.{i}"));
        t.text("intro_select_text", label).shrinks();
        t.end();
    }
    if tall.is_some() {
        t.end();
    }
    t.end();
    t.end();
}

impl LiveScreen {
    pub fn open_editor(&mut self, mode: Mode) {
        let details = self
            .account
            .as_ref()
            .map(|a| a.details.clone())
            .unwrap_or_default();
        let draft = match &mode {
            Mode::New => Draft::default(),
            Mode::Manual(e) => Draft::from_event(e),
            Mode::Provider => self.current.as_ref().map_or_else(
                || Draft::from_details(&details),
                |c| Draft::from_event(&c.event),
            ),
        };
        let provider_id = match mode {
            Mode::Provider => self
                .current
                .as_ref()
                .and_then(|c| d_tag(&c.event))
                .map(str::to_string),
            _ => None,
        };
        let game = draft.game.as_deref().and_then(Game::internal);
        if let Some(id) = draft.game.as_ref().filter(|_| game.is_none()) {
            self.intents
                .push(LiveIntent::Editor(EditorIntent::Game(id.clone())));
        }
        self.intents.push(LiveIntent::Editor(EditorIntent::Goals));
        let start_text = start_text(draft.starts.unwrap_or_else(unix_now));
        self.fill = vec![
            (title_field(), draft.title.clone()),
            (summary_field(), draft.summary.clone()),
            (image_field(), draft.image.clone()),
            (stream_field(), draft.stream.clone()),
            (recording_field(), draft.recording.clone()),
            (start_field(), start_text.clone()),
            (category_field(), String::new()),
            (tag_field(), String::new()),
            (goal_name_field(), String::new()),
            (goal_amount_field(), String::new()),
        ];
        let searches = self.editor.searches.clone();
        searches.fetch_add(1, Ordering::SeqCst);
        self.editor = Editor {
            mode,
            draft,
            game,
            start_text,
            provider_id,
            goals: std::mem::take(&mut self.editor.goals),
            searches,
            ..Editor::default()
        };
        self.modal = Some(Modal::Info);
        self.notice.clear();
    }

    pub fn editor_news(&mut self, news: EditorNews) {
        let e = &mut self.editor;
        match news {
            EditorNews::Goals(goals) => e.goals = goals,
            EditorNews::Game(game) => {
                if e.draft.game.as_ref() == Some(&game.id) {
                    e.game = Some(game);
                }
            }
            EditorNews::Games(query, games) => {
                if e.query == query {
                    e.games = games;
                }
            }
            EditorNews::Image(url) => {
                if !e.uploading {
                    return;
                }
                e.uploading = false;
                if self.modal == Some(Modal::Settings) {
                    self.settings.draft.image = url.clone();
                    self.fill
                        .push((crate::dashboard_settings::show_image_field(), url));
                } else {
                    e.draft.image = url.clone();
                    self.fill.push((image_field(), url));
                }
            }
            EditorNews::UploadFailed(why) => {
                e.uploading = false;
                e.upload_error = why;
            }
            EditorNews::GoalMade(id) => e.draft.goal = id,
            EditorNews::Published(event) => {
                e.saving = false;
                if e.mode == Mode::New {
                    self.open_stream = Some(event.clone());
                }
                let own = crate::live_stream::current_of(&event, &event.pubkey);
                self.show_stream(own);
                self.modal = None;
            }
            EditorNews::Saved => {
                e.saving = false;
                self.modal = None;
            }
            EditorNews::Failed(why) => {
                e.saving = false;
                e.error = why;
            }
        }
    }

    pub(crate) fn apply_editor(&mut self, r: &Responses, q: &Query) {
        if self.modal != Some(Modal::Info) || !self.fill.is_empty() {
            return;
        }
        let mut intents = Vec::new();
        let e = &mut self.editor;
        let text = |id: Id| q.field_text(id).to_string();
        e.draft.title = text(title_field());
        e.draft.summary = text(summary_field());
        e.draft.image = text(image_field());
        if e.mode != Mode::Provider {
            e.draft.stream = text(stream_field());
            if e.draft.status == Some(StreamStatus::Ended) {
                e.draft.recording = text(recording_field());
            }
            if e.draft.status == Some(StreamStatus::Planned) {
                let typed = text(start_field());
                if typed != e.start_text
                    && let Some(at) = parse_start(&typed)
                {
                    e.draft.starts = Some(at);
                    e.start_text = typed;
                }
            }
        }
        e.draft.goal_name = text(goal_name_field());
        e.draft.goal_amount = text(goal_amount_field());

        let query = text(category_field());
        if e.draft.game.is_none() && query != e.query {
            e.query = query.clone();
            e.games.clear();
            e.searches.fetch_add(1, Ordering::SeqCst);
            if !query.trim().is_empty() {
                intents.push(EditorIntent::Search(query));
            }
        }
        for (i, game) in e.games.iter().enumerate() {
            if r.clicked(category_option(i)) {
                e.draft.game = Some(game.id.clone());
                e.game = Some(game.clone());
            }
        }
        if e.draft.game.is_some() && !e.games.is_empty() || r.cancelled(category_menu()) {
            e.games.clear();
            e.query.clear();
            self.fill.push((category_field(), String::new()));
        }
        if r.clicked(category_clear()) {
            e.draft.game = None;
            e.game = None;
        }

        let typed = text(tag_field());
        let entered = r.activated(tag_field());
        if entered || typed.contains(',') {
            let mut parts: Vec<&str> = typed.split(',').collect();
            let rest = if entered { None } else { parts.pop() };
            for tag in parts {
                e.draft.add_tag(tag);
            }
            self.fill
                .push((tag_field(), rest.unwrap_or_default().to_string()));
        }
        if let Some(i) = (0..e.draft.tags.len()).find(|i| r.clicked(tag_remove(*i))) {
            e.draft.tags.remove(i);
        }

        for s in StreamStatus::ALL {
            if e.mode != Mode::Provider && r.clicked(status_pill(s)) {
                e.draft.status = Some(s);
            }
        }
        for (id, menu) in [(goal_select(), Menu::Goal), (unit_select(), Menu::Unit)] {
            if r.clicked(id) {
                e.menu = (e.menu != Some(menu)).then_some(menu);
            }
        }
        match e.menu {
            Some(Menu::Goal) => {
                for i in 0..=e.goals.len() {
                    if r.clicked(goal_option(i)) {
                        e.draft.goal = i
                            .checked_sub(1)
                            .map(|g| e.goals[g].0.clone())
                            .unwrap_or_default();
                        e.menu = None;
                    }
                }
            }
            Some(Menu::Unit) => {
                for i in 0..UNITS.len() {
                    if r.clicked(unit_option(i)) {
                        e.draft.goal_usd = i == 1;
                        e.menu = None;
                    }
                }
            }
            None => {}
        }
        if r.cancelled(goal_menu()) || r.cancelled(unit_menu()) {
            e.menu = None;
        }
        if r.clicked(warning_check()) {
            e.draft.content_warning = !e.draft.content_warning;
        }
        if r.clicked(upload()) && !e.uploading {
            e.uploading = true;
            e.upload_error.clear();
            intents.push(EditorIntent::Upload);
        }
        if r.clicked(save()) && e.can_save() {
            e.saving = true;
            e.error.clear();
            intents.push(EditorIntent::Save {
                draft: Box::new(e.draft.clone()),
                mode: e.mode.clone(),
                provider_id: e.provider_id.clone(),
            });
        }
        self.intents
            .extend(intents.into_iter().map(LiveIntent::Editor));
    }

    pub(crate) fn editor_dialog(&self, t: &mut Tree) {
        let sheet = t.width < SM_DP;
        let tall = if sheet {
            t.height * SHEET_TALL
        } else {
            t.height - dialog::OUTER_PAD_DP * 2.0
        };
        let shell = Shell {
            id: modal_dialog(),
            kind: DialogKind::Headed,
            scroll: editor_scroll(),
            panel: "editor_panel",
            sheet: "editor_sheet",
            width_dp: dialog::WIDTH_DP,
            tallest_dp: 0.0,
        };
        let title = if self.editor.mode == Mode::New {
            "New Stream"
        } else {
            "Edit Stream"
        };
        dialog::modal(t, shell, |t| {
            t.row()
                .part("editor_head")
                .align(Align::Center)
                .named("dialog.title");
            t.text("dialog_title_text", title)
                .flex(1.0)
                .shrinks()
                .named("dialog.title.text");
            t.row()
                .part("dialog_close")
                .id(modal_close())
                .focusable()
                .align(Align::Center)
                .justify(Justify::Center)
                .named("dialog.close");
            t.svg("dialog_close_icon", "x");
            t.end();
            t.end();
            t.scroll(editor_scroll()).max_h(tall - HEAD_DP);
            t.col().part("editor_body").align(Align::Stretch);
            self.editor_form(t);
            t.end();
            t.end();
        });
    }

    fn editor_form(&self, t: &mut Tree) {
        let e = &self.editor;
        let small = t.width < WIDE_TEXT_DP;
        let inner = if t.width < SM_DP {
            t.width
        } else {
            (t.width - dialog::OUTER_PAD_DP * 2.0).min(dialog::WIDTH_DP)
        } - 50.0;

        named_field(t, "Title", "editor.title");
        self.input_box(
            t,
            title_field(),
            "What are we streaming today?",
            "editor.title",
            40.0,
            false,
        );
        t.end();

        named_field(t, "Summary", "editor.summary");
        let rows_h = SUMMARY_ROWS as f32 * 24.0;
        t.col()
            .part("intro_box")
            .h(rows_h + 16.0)
            .align(Align::Stretch)
            .margin(Edges {
                bottom: 6.0,
                ..Edges::default()
            })
            .named("editor.summary");
        t.field(summary_field(), "A description of the stream")
            .part("intro_plain")
            .surface_none()
            .h(rows_h)
            .multiline(SUMMARY_ROWS);
        t.end();
        t.end();

        named_field(t, "Cover Image", "editor.image");
        if !e.draft.image.is_empty() {
            let w = inner.min(PREVIEW_MAX_H_DP * PREVIEW_RATIO);
            t.picture("editor_preview", Some(&e.draft.image))
                .size(w, w / PREVIEW_RATIO)
                .align_self(Align::Center, Align::Inherit)
                .margin(Edges {
                    bottom: 4.0,
                    ..Edges::default()
                })
                .named("editor.preview");
        }
        t.row().gaps(8.0, 8.0).align(Align::Stretch);
        self.input_box(t, image_field(), "https://", "editor.image", 40.0, true);
        self.upload_button(t, !small, upload(), "editor.upload");
        t.end();
        if !e.upload_error.is_empty() {
            t.text("editor_error", &e.upload_error)
                .wrap_lines(3)
                .named("editor.upload.error");
        }
        t.end();

        if e.stream_fields() {
            self.stream_inputs(t);
        }
        self.category_input(t, inner);
        self.tags_input(t);
        self.goal_input(t, inner, small);
        self.warning_box(t);

        t.col().part("editor_foot").align(Align::Stretch);
        let part = match (small, e.can_save()) {
            (false, true) => "dialog_primary",
            (false, false) => "dialog_primary_off",
            (true, true) => "dialog_primary_small",
            (true, false) => "dialog_primary_small_off",
        };
        t.row()
            .part(part)
            .id(save())
            .focusable()
            .disabled(!e.can_save())
            .align(Align::Center)
            .justify(Justify::Center)
            .named("editor.save");
        t.text(&format!("{part}_text"), "Save")
            .named("editor.save.text");
        t.end();
        if !e.error.is_empty() {
            t.text("editor_error", &e.error)
                .wrap_lines(6)
                .named("editor.error");
        }
        t.end();
    }

    fn stream_inputs(&self, t: &mut Tree) {
        let e = &self.editor;
        named_field(t, "Stream URL", "editor.stream");
        self.input_box(t, stream_field(), "https://", "editor.stream", 40.0, false);
        t.text("dialog_label", "Stream type should be HLS")
            .named("editor.stream.hint");
        t.end();

        named_field(t, "Status", "editor.status");
        t.row().part("dialog_units").align(Align::Center);
        for s in StreamStatus::ALL {
            let on = e.draft.status == Some(s);
            dialog::button(
                t,
                "dialog_unit",
                status_pill(s),
                &format!("editor.status.{}", s.tag()),
                &s.tag().to_uppercase(),
                on,
                false,
            );
        }
        t.end();
        t.end();

        match e.draft.status {
            Some(StreamStatus::Planned) => {
                named_field(t, "Start Time", "editor.start");
                self.input_box(
                    t,
                    start_field(),
                    "mm/dd/yyyy, --:-- --",
                    "editor.start",
                    40.0,
                    false,
                );
                t.end();
            }
            Some(StreamStatus::Ended) => {
                named_field(t, "Recording URL", "editor.recording");
                self.input_box(t, recording_field(), "", "editor.recording", 40.0, false);
                t.text("dialog_label", "HLS, MP4 or YouTube link")
                    .named("editor.recording.hint");
                t.end();
            }
            _ => {}
        }
    }

    fn category_input(&self, t: &mut Tree, inner: f32) {
        let e = &self.editor;
        named_field(t, "Category", "editor.category");
        if let Some(id) = &e.draft.game {
            t.row()
                .part("editor_category")
                .align(Align::Center)
                .named("editor.category.chosen");
            if let Some(cover) = e.game.as_ref().and_then(|g| g.cover.as_deref()) {
                t.picture("editor_cover", Some(cover))
                    .size(80.0 * COVER_RATIO, 80.0);
            }
            let name = e.game.as_ref().map_or(id.as_str(), |g| g.name.as_str());
            t.text("editor_category_name", name).flex(1.0).shrinks();
            t.row()
                .part("editor_clear")
                .id(category_clear())
                .focusable()
                .align(Align::Center)
                .justify(Justify::Center)
                .named("editor.category.clear");
            t.svg("editor_clear_icon", "x");
            t.end();
            t.end();
        } else {
            t.col()
                .id(Id::new("editor-category-anchor"))
                .align(Align::Stretch);
            self.input_box(
                t,
                category_field(),
                "Gaming",
                "editor.category",
                40.0,
                false,
            );
            t.end();
            if !e.games.is_empty() {
                t.menu(category_menu(), Id::new("editor-category-anchor"));
                t.col()
                    .part("intro_menu")
                    .align(Align::Stretch)
                    .max_w(inner);
                for (i, game) in e.games.iter().enumerate() {
                    t.row()
                        .part("editor_result")
                        .align(Align::Center)
                        .id(category_option(i))
                        .focusable()
                        .named(&format!("editor.category.option.{i}"));
                    if let Some(cover) = game.cover.as_deref() {
                        t.picture("editor_cover", Some(cover))
                            .size(40.0 * COVER_RATIO, 40.0);
                    }
                    t.text("editor_result_name", &game.name).shrinks();
                    t.end();
                }
                t.end();
                t.end();
            }
        }
        t.end();
    }

    fn tags_input(&self, t: &mut Tree) {
        let e = &self.editor;
        named_field(t, "Tags", "editor.tags");
        t.col().part("editor_tags").align(Align::Stretch);
        if !e.draft.tags.is_empty() {
            t.wrap().part("dialog_units");
            for (i, tag) in e.draft.tags.iter().enumerate() {
                t.row()
                    .part("editor_chip")
                    .align(Align::Center)
                    .named(&format!("editor.tag.{i}"));
                t.text("editor_chip_text", tag).shrinks();
                t.row()
                    .part("editor_chip_remove")
                    .id(tag_remove(i))
                    .focusable()
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .named(&format!("editor.tag.{i}.remove"));
                t.svg("editor_chip_icon", "x");
                t.end();
                t.end();
            }
            t.end();
        }
        self.input_box(
            t,
            tag_field(),
            "Music,DJ,English",
            "editor.tags",
            38.0,
            false,
        );
        t.end();
        t.end();
    }

    fn goal_input(&self, t: &mut Tree, inner: f32, small: bool) {
        let e = &self.editor;
        named_field(t, "Goal", "editor.goal");
        t.col().part("editor_tags").align(Align::Stretch);
        let chosen = e
            .goals
            .iter()
            .find(|g| g.0 == e.draft.goal)
            .map_or("New Goal", |g| g.1.as_str());
        select(
            t,
            "editor_select",
            goal_select(),
            chosen,
            "editor.goal",
            None,
        );
        if e.menu == Some(Menu::Goal) {
            let labels: Vec<&str> = std::iter::once("New Goal")
                .chain(e.goals.iter().map(|g| g.1.as_str()))
                .collect();
            options(
                t,
                goal_menu(),
                goal_select(),
                (inner, None),
                goal_option,
                &labels,
                "editor.goal",
            );
        }
        if e.draft.goal.is_empty() {
            t.row().gaps(8.0, 8.0).align(Align::Stretch);
            self.input_box(
                t,
                goal_name_field(),
                "Goal Name",
                "editor.goal.name",
                40.0,
                true,
            );
            let w = if t.width < SM_DP {
                AMOUNT_SMALL_DP
            } else {
                AMOUNT_DP
            };
            t.row().part("editor_amount").w(w).align(Align::Center);
            t.field(goal_amount_field(), "0")
                .part("intro_plain")
                .surface_none()
                .h(24.0)
                .flex(1.0)
                .keyboard(KeyboardHint::Number)
                .named("editor.goal.amount");
            let unit = UNITS[usize::from(e.draft.goal_usd)];
            let unit_w = if small { UNIT_DP - 20.0 } else { UNIT_DP };
            select(
                t,
                "editor_unit",
                unit_select(),
                unit,
                "editor.goal.unit",
                Some(unit_w),
            );
            t.end();
            t.end();
            if e.menu == Some(Menu::Unit) {
                options(
                    t,
                    unit_menu(),
                    unit_select(),
                    (UNIT_DP, None),
                    unit_option,
                    &UNITS,
                    "editor.goal.unit",
                );
            }
        }
        t.end();
        t.end();
    }

    fn warning_box(&self, t: &mut Tree) {
        let on = self.editor.draft.content_warning;
        t.row()
            .part("editor_warning")
            .id(warning_check())
            .focusable()
            .align(Align::Start)
            .selected(on)
            .named("editor.warning");
        t.col().part("editor_check");
        site_check(t, on);
        t.end();
        t.col().flex(1.0).align(Align::Stretch);
        t.text("editor_warning_title", "NSFW Content");
        t.text(
            "editor_warning_text",
            "Check here if this stream contains nudity or pornographic content.",
        )
        .wrap_lines(4);
        t.end();
        t.end();
    }
}
