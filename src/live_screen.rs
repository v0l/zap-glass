use glass_bench::core::SizeClass;
use glass_bench::core::flow::{Edges, Justify};
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::ui::qr::QrModules;
use glass_bench::widgets::{Align, Id, Query, Responses, Role, Space, Tree};
use zap_stream_api_common::{AccountInfo, PatchEvent};

use crate::model::{CATEGORIES, Status};

pub const FORM_MAX_DP: f32 = 560.0;
pub const COLUMN_MAX_DP: f32 = 620.0;
pub const COLUMN_GAP_DP: f32 = 24.0;
pub const QR_SIDE_DP: f32 = 180.0;
pub const DIALOG_MAX_DP: f32 = 360.0;
pub const WARNING_TEXT: &str = "nsfw";
pub const WIZARD_MAX_DP: f32 = 448.0;
pub const WIZARD_COLUMN_DP: f32 = 480.0;

pub fn goal_amount_widths(row_w: f32) -> (f32, f32) {
    let num = 34.21 + 0.11022 * row_w;
    let sel = 44.33 + 0.10833 * row_w;
    (num, sel)
}
pub const INTRO_STEPS: [(&str, &str, &str); 4] = [
    ("step-1", "Info", "Create Stream"),
    ("step-2", "Category", "Choose a category"),
    ("step-3", "Forwarding", "Stream Forwarding (optional)"),
    ("step-4", "Goal", "Stream Goal (optional)"),
];
pub const FINAL_TITLE: &str = "Configure your streaming software";
pub const FORWARD_PLATFORMS: [&str; 6] = [
    "Twitch",
    "Youtube",
    "Facebook Gaming",
    "Kick",
    "Trovo",
    "Custom",
];
pub const FORWARD_HELP: &str =
    "This allows you to forward your stream to other platforms to reach a wider audience.";
pub const FORWARD_HELP_MORE: &str =
    "To get started, grab your stream key from the platform you wish to forward to.";
pub const GOAL_HELP: &str = "Stream goals encourage viewers to support streamers via donations.Leave blank if you do not wish to set up any goals.";
pub const FINAL_HELP: &str = "To go live, copy and paste your Server URL and Stream Key below into your streaming software settings and press 'Start Streaming'. We recommend OBS.";

pub fn is_intro(step: Step) -> bool {
    matches!(
        step,
        Step::Info | Step::Category | Step::Forward | Step::Goal | Step::Final
    )
}

pub fn intro_index(step: Step) -> Option<usize> {
    Some(match step {
        Step::Info => 0,
        Step::Category => 1,
        Step::Forward => 2,
        Step::Goal => 3,
        Step::Final => 4,
        _ => return None,
    })
}

pub fn intro_title(step: Step) -> &'static str {
    match step {
        Step::Final => FINAL_TITLE,
        step => INTRO_STEPS[intro_index(step).unwrap_or(0)].2,
    }
}

pub fn upload_button() -> Id {
    Id::new("live-upload")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Intro,
    Info,
    Category,
    Forward,
    Goal,
    Final,
    Dashboard,
    Summary,
}

pub const STEPS: [Step; 8] = [
    Step::Intro,
    Step::Info,
    Step::Category,
    Step::Forward,
    Step::Goal,
    Step::Final,
    Step::Dashboard,
    Step::Summary,
];

pub const SETUP_STEPS: [Step; 6] = [
    Step::Intro,
    Step::Info,
    Step::Category,
    Step::Forward,
    Step::Goal,
    Step::Final,
];

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Intro => "intro",
            Step::Info => "info",
            Step::Category => "category",
            Step::Forward => "forward",
            Step::Goal => "goal",
            Step::Final => "final",
            Step::Dashboard => "dashboard",
            Step::Summary => "summary",
        }
    }

    pub fn parse(name: &str) -> Option<Step> {
        STEPS.iter().copied().find(|s| s.name() == name)
    }

    pub fn setup_index(self) -> Option<usize> {
        SETUP_STEPS.iter().position(|s| *s == self)
    }

    pub fn next(self) -> Step {
        match self {
            Step::Intro => Step::Info,
            Step::Info => Step::Category,
            Step::Category => Step::Forward,
            Step::Forward => Step::Goal,
            Step::Goal => Step::Final,
            Step::Final => Step::Dashboard,
            other => other,
        }
    }

    pub fn previous(self) -> Step {
        match self {
            Step::Info => Step::Intro,
            Step::Category => Step::Info,
            Step::Forward => Step::Category,
            Step::Goal => Step::Forward,
            Step::Final => Step::Goal,
            other => other,
        }
    }
}

pub fn intro_step(name: &str) -> Option<Step> {
    Some(match name {
        "step-1" => Step::Info,
        "step-2" => Step::Category,
        "step-3" => Step::Forward,
        "step-4" => Step::Goal,
        "final" => Step::Final,
        _ => return None,
    })
}

pub fn title_field() -> Id {
    Id::new("live-title")
}
pub fn summary_field() -> Id {
    Id::new("live-summary")
}
pub fn image_field() -> Id {
    Id::new("live-image")
}
pub fn tags_field() -> Id {
    Id::new("live-tags")
}
pub fn goal_field() -> Id {
    Id::new("live-goal")
}
pub fn goal_name_field() -> Id {
    Id::new("live-goal-name")
}
pub fn goal_amount_field() -> Id {
    Id::new("live-goal-amount")
}
pub fn warning_toggle() -> Id {
    Id::new("live-warning")
}
pub fn category_chip(i: usize) -> Id {
    Id::new("live-category").index(i as u32)
}
pub fn forward_name_field() -> Id {
    Id::new("live-forward-name")
}
pub fn forward_target_field() -> Id {
    Id::new("live-forward-target")
}
pub fn forward_add() -> Id {
    Id::new("live-forward-add")
}
pub fn forward_remove(i: usize) -> Id {
    Id::new("live-forward-remove").index(i as u32)
}
pub fn topup_field() -> Id {
    Id::new("live-topup-amount")
}
pub fn topup_go() -> Id {
    Id::new("live-topup-go")
}
pub fn topup_qr() -> Id {
    Id::new("live-topup-qr")
}
pub fn key_qr() -> Id {
    Id::new("live-key-qr")
}
pub fn show_key() -> Id {
    Id::new("live-show-key")
}
pub fn copy_key() -> Id {
    Id::new("live-copy-key")
}
pub fn copy_url() -> Id {
    Id::new("live-copy-url")
}
pub fn new_key() -> Id {
    Id::new("live-new-key")
}
pub fn dialog() -> Id {
    Id::new("live-dialog")
}
pub fn dialog_cancel() -> Id {
    Id::new("live-dialog-cancel")
}
pub fn dialog_confirm() -> Id {
    Id::new("live-dialog-confirm")
}
pub fn endpoint_chip(i: usize) -> Id {
    Id::new("live-endpoint").index(i as u32)
}
pub fn save() -> Id {
    Id::new("live-save")
}
pub fn refresh() -> Id {
    Id::new("live-refresh")
}
pub fn next_button() -> Id {
    Id::new("live-next")
}
pub fn back_button() -> Id {
    Id::new("live-back")
}
pub fn accept_tos() -> Id {
    Id::new("live-accept-tos")
}
pub fn open_setup() -> Id {
    Id::new("live-open-setup")
}
pub fn open_summary() -> Id {
    Id::new("live-open-summary")
}
pub fn open_dashboard() -> Id {
    Id::new("live-open-dashboard")
}
pub fn page_scroll() -> Id {
    Id::new("live-scroll")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroSelect {
    Category,
    Platform,
    Goal,
    Currency,
}

pub const INTRO_SELECTS: [IntroSelect; 4] = [
    IntroSelect::Category,
    IntroSelect::Platform,
    IntroSelect::Goal,
    IntroSelect::Currency,
];

pub fn select_trigger(kind: IntroSelect) -> Id {
    Id::new("live-select").index(kind as u32)
}

pub fn select_option(kind: IntroSelect, i: usize) -> Id {
    Id::new("live-select-option").index(kind as u32 * 32 + i as u32)
}

pub fn select_menu() -> Id {
    Id::new("live-select-menu")
}

pub const CURRENCIES: [&str; 2] = ["SATS", "USD"];

pub fn select_options(kind: IntroSelect) -> Vec<&'static str> {
    match kind {
        IntroSelect::Category => CATEGORIES.iter().map(|c| c.name).collect(),
        IntroSelect::Platform => FORWARD_PLATFORMS.to_vec(),
        IntroSelect::Goal => vec!["New Goal"],
        IntroSelect::Currency => CURRENCIES.to_vec(),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EndpointView {
    pub name: String,
    pub url: String,
    pub key: String,
    pub capabilities: Vec<String>,
    pub cost_unit: String,
    pub cost_rate: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForwardView {
    pub id: u64,
    pub name: String,
    pub disabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccountView {
    pub balance: i64,
    pub tos_accepted: bool,
    pub tos_link: String,
    pub endpoints: Vec<EndpointView>,
    pub forwards: Vec<ForwardView>,
    pub details: InfoForm,
    pub has_nwc: bool,
    pub extra_keys: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoForm {
    pub title: String,
    pub summary: String,
    pub image: String,
    pub tags: Vec<String>,
    pub content_warning: bool,
    pub goal: String,
}

impl InfoForm {
    pub fn category_tag(&self) -> Option<&str> {
        self.tags.iter().map(String::as_str).find(|t| {
            t.strip_prefix("internal:")
                .is_some_and(|id| CATEGORIES.iter().any(|c| c.id == id))
        })
    }

    pub fn plain_tags(&self) -> Vec<String> {
        self.tags
            .iter()
            .filter(|t| !t.starts_with("internal:"))
            .cloned()
            .collect()
    }

    pub fn set_category(&mut self, id: &str) {
        self.tags.retain(|t| !t.starts_with("internal:"));
        self.tags.push(format!("internal:{id}"));
    }

    pub fn to_details(&self) -> zap_stream_api_common::PatchEventDetails {
        zap_stream_api_common::PatchEventDetails {
            title: Some(self.title.trim().to_string()),
            summary: Some(self.summary.trim().to_string()),
            image: Some(self.image.trim().to_string()),
            tags: Some(self.tags.clone()),
            content_warning: self.content_warning.then(|| WARNING_TEXT.to_string()),
            goal: Some(self.goal.trim().to_string()),
        }
    }

    pub fn to_patch(&self) -> PatchEvent {
        PatchEvent {
            id: None,
            title: Some(self.title.trim().to_string()),
            summary: Some(self.summary.trim().to_string()),
            image: Some(self.image.trim().to_string()),
            tags: Some(self.tags.clone()),
            content_warning: Some(if self.content_warning {
                WARNING_TEXT.to_string()
            } else {
                String::new()
            }),
            goal: Some(self.goal.trim().to_string()),
            pinned: None,
            status: None,
            starts: None,
            ends: None,
        }
    }
}

pub fn split_tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in text.split(',') {
        let t = t.trim();
        if !t.is_empty() && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

impl From<&AccountInfo> for AccountView {
    fn from(a: &AccountInfo) -> AccountView {
        let d = a.details.as_ref();
        AccountView {
            balance: a.balance,
            tos_accepted: a.tos.accepted,
            tos_link: a.tos.link.clone(),
            endpoints: a
                .endpoints
                .iter()
                .map(|e| EndpointView {
                    name: e.name.clone(),
                    url: e.url.clone(),
                    key: e.key.clone(),
                    capabilities: e.capabilities.clone(),
                    cost_unit: e.cost.unit.clone(),
                    cost_rate: e.cost.rate,
                })
                .collect(),
            forwards: a
                .forwards
                .iter()
                .map(|f| ForwardView {
                    id: f.id,
                    name: f.name.clone(),
                    disabled: f.disabled,
                })
                .collect(),
            details: InfoForm {
                title: d.and_then(|d| d.title.clone()).unwrap_or_default(),
                summary: d.and_then(|d| d.summary.clone()).unwrap_or_default(),
                image: d.and_then(|d| d.image.clone()).unwrap_or_default(),
                tags: d.and_then(|d| d.tags.clone()).unwrap_or_default(),
                content_warning: d
                    .and_then(|d| d.content_warning.as_ref())
                    .is_some_and(|w| !w.is_empty()),
                goal: d.and_then(|d| d.goal.clone()).unwrap_or_default(),
            },
            has_nwc: a.has_nwc,
            extra_keys: 0,
        }
    }
}

impl AccountView {
    pub fn minutes_of_streaming(&self, endpoint: usize) -> Option<f64> {
        let e = self.endpoints.get(endpoint)?;
        if e.cost_rate <= 0.0 {
            return None;
        }
        let per_minute = match e.cost_unit.as_str() {
            "min" => e.cost_rate as f64,
            "sec" | "second" => e.cost_rate as f64 * 60.0,
            "hour" => e.cost_rate as f64 / 60.0,
            _ => return None,
        };
        Some(self.balance.max(0) as f64 / per_minute)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SummaryView {
    pub title: String,
    pub duration_secs: u64,
    pub viewers: Option<u64>,
    pub zaps_sats: Option<u64>,
    pub coordinate: String,
}

pub fn duration_text(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}h {m:02}m {s:02}s")
    } else {
        format!("{m}m {s:02}s")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LiveIntent {
    Refresh,
    Save(InfoForm),
    CreateKey(InfoForm),
    AcceptTos,
    Topup(u64),
    AddForward { name: String, target: String },
    RemoveForward(u64),
    CreateGoal { name: String, sats: u64 },
    Copy(String),
    LoadZaps(String),
}

pub struct LiveScreen {
    pub step: Step,
    pub account: Option<AccountView>,
    pub signed_in: bool,
    pub form: InfoForm,
    pub endpoint: usize,
    pub key_shown: bool,
    pub confirm_key: bool,
    pub notice: String,
    pub status: Status,
    pub summary: Option<SummaryView>,
    pub topup_qr: Option<QrModules>,
    pub key_qr: Option<QrModules>,
    pub intents: Vec<LiveIntent>,
    pub fill: Vec<(Id, String)>,
    pub requested: bool,
    pub zaps_requested: Option<String>,
    pub menu: Option<IntroSelect>,
    pub platform: usize,
    pub currency: usize,
}

impl Default for LiveScreen {
    fn default() -> Self {
        LiveScreen {
            step: Step::Dashboard,
            account: None,
            signed_in: false,
            form: InfoForm::default(),
            endpoint: 0,
            key_shown: false,
            confirm_key: false,
            notice: String::new(),
            status: Status::Unknown,
            summary: None,
            topup_qr: None,
            key_qr: None,
            intents: Vec::new(),
            fill: Vec::new(),
            requested: false,
            zaps_requested: None,
            menu: None,
            platform: 0,
            currency: 0,
        }
    }
}

pub fn stills_account() -> AccountView {
    AccountView {
        balance: 21_000,
        tos_accepted: true,
        tos_link: "https://zap.stream/tos".to_string(),
        endpoints: vec![
            EndpointView {
                name: "Good".to_string(),
                url: "rtmp://localhost:1935/live".to_string(),
                key: "sample-stream-key-0000".to_string(),
                capabilities: vec![
                    "variant:source".to_string(),
                    "variant:720:2500000".to_string(),
                ],
                cost_unit: "min".to_string(),
                cost_rate: 0.5,
            },
            EndpointView {
                name: "Best".to_string(),
                url: "rtmp://localhost:1935/live".to_string(),
                key: "sample-stream-key-1111".to_string(),
                capabilities: vec!["variant:source".to_string()],
                cost_unit: "min".to_string(),
                cost_rate: 1.0,
            },
        ],
        forwards: vec![ForwardView {
            id: 1,
            name: "Backup platform".to_string(),
            disabled: false,
        }],
        details: InfoForm {
            title: "Evening coding stream".to_string(),
            summary: "Building a zap.stream client in Rust".to_string(),
            image: "https://example.com/cover.jpg".to_string(),
            tags: vec![
                "rust".to_string(),
                "internal:science-and-technology".to_string(),
            ],
            content_warning: false,
            goal: String::new(),
        },
        has_nwc: false,
        extra_keys: 1,
    }
}

pub fn stills_summary() -> SummaryView {
    SummaryView {
        title: "Evening coding stream".to_string(),
        duration_secs: 5_025,
        viewers: Some(42),
        zaps_sats: Some(21_000),
        coordinate: String::new(),
    }
}

impl LiveScreen {
    pub fn load_stills_data(&mut self, step: Step) {
        self.signed_in = true;
        self.account = Some(stills_account());
        self.summary = Some(stills_summary());
        self.status = Status::Live;
        self.requested = true;
        self.form = stills_account().details;
        self.go(step);
    }

    pub fn set_account(&mut self, account: AccountView) {
        self.form = account.details.clone();
        self.account = Some(account);
        self.queue_fill();
    }

    pub fn queue_fill(&mut self) {
        let f = &self.form;
        self.fill = match self.step {
            Step::Info => vec![
                (title_field(), f.title.clone()),
                (summary_field(), f.summary.clone()),
                (image_field(), f.image.clone()),
            ],
            Step::Goal => vec![(goal_field(), f.goal.clone())],
            Step::Dashboard => vec![
                (title_field(), f.title.clone()),
                (summary_field(), f.summary.clone()),
                (image_field(), f.image.clone()),
                (tags_field(), f.plain_tags().join(", ")),
                (goal_field(), f.goal.clone()),
            ],
            _ => Vec::new(),
        };
    }

    pub fn go(&mut self, step: Step) {
        self.step = step;
        self.notice.clear();
        self.menu = None;
        self.queue_fill();
    }

    fn read_fields(&mut self, q: &Query) {
        if !self.fill.is_empty() {
            return;
        }
        if matches!(self.step, Step::Info | Step::Dashboard) {
            self.form.title = q.field_text(title_field()).to_string();
            self.form.summary = q.field_text(summary_field()).to_string();
            self.form.image = q.field_text(image_field()).to_string();
        }
        if matches!(self.step, Step::Goal | Step::Dashboard) {
            self.form.goal = q.field_text(goal_field()).to_string();
        }
        if self.step == Step::Dashboard {
            let category = self.form.category_tag().map(str::to_string);
            self.form.tags = split_tags(q.field_text(tags_field()));
            if let Some(c) = category {
                self.form.tags.push(c);
            }
        }
    }

    pub fn current_key(&self) -> Option<&EndpointView> {
        let a = self.account.as_ref()?;
        a.endpoints
            .get(self.endpoint.min(a.endpoints.len().saturating_sub(1)))
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
        if !self.signed_in {
            return;
        }
        self.read_fields(q);
        if r.clicked(refresh()) {
            self.intents.push(LiveIntent::Refresh);
        }
        if let Some(a) = &self.account {
            for i in 0..a.endpoints.len() {
                if r.clicked(endpoint_chip(i)) {
                    self.endpoint = i;
                    self.key_qr = None;
                    self.key_shown = false;
                }
            }
        }
        if r.clicked(show_key()) {
            self.key_shown = !self.key_shown;
            self.key_qr = if self.key_shown {
                self.current_key().and_then(|e| {
                    QrModules::new(&format!("{}/{}", e.url.trim_end_matches('/'), e.key))
                })
            } else {
                None
            };
        }
        if r.clicked(copy_key())
            && let Some(e) = self.current_key()
        {
            self.intents.push(LiveIntent::Copy(e.key.clone()));
        }
        if r.clicked(copy_url())
            && let Some(e) = self.current_key()
        {
            self.intents.push(LiveIntent::Copy(e.url.clone()));
        }
        if r.clicked(new_key()) {
            self.confirm_key = true;
        }
        if r.clicked(dialog_cancel()) || r.cancelled(dialog()) {
            self.confirm_key = false;
        }
        if r.clicked(dialog_confirm()) {
            self.confirm_key = false;
            self.intents.push(LiveIntent::CreateKey(self.form.clone()));
        }
        if r.clicked(accept_tos()) {
            self.intents.push(LiveIntent::AcceptTos);
        }
        if r.changed(warning_toggle()) {
            self.form.content_warning = r.value(warning_toggle()) > 0.5;
        }
        for (i, c) in CATEGORIES.iter().enumerate() {
            if r.clicked(category_chip(i)) {
                self.form.set_category(c.id);
            }
        }
        if r.cancelled(select_menu()) {
            self.menu = None;
        }
        for kind in INTRO_SELECTS {
            if r.clicked(select_trigger(kind)) {
                self.menu = if self.menu == Some(kind) {
                    None
                } else {
                    Some(kind)
                };
            }
        }
        if let Some(kind) = self.menu {
            for j in 0..select_options(kind).len() {
                if r.clicked(select_option(kind, j)) {
                    match kind {
                        IntroSelect::Category => {
                            if let Some(c) = CATEGORIES.get(j) {
                                self.form.set_category(c.id);
                            }
                        }
                        IntroSelect::Platform => self.platform = j,
                        IntroSelect::Goal => {}
                        IntroSelect::Currency => self.currency = j,
                    }
                    self.menu = None;
                }
            }
        }
        if r.clicked(save()) {
            self.intents.push(LiveIntent::Save(self.form.clone()));
        }
        if r.clicked(forward_add()) {
            let name = q.field_text(forward_name_field()).trim().to_string();
            let target = q.field_text(forward_target_field()).trim().to_string();
            if name.is_empty() || target.is_empty() {
                self.notice = "Give the destination a name and an rtmp:// address".to_string();
            } else {
                self.intents.push(LiveIntent::AddForward { name, target });
            }
        }
        if let Some(a) = &self.account {
            for (i, f) in a.forwards.iter().enumerate() {
                if r.clicked(forward_remove(i)) {
                    self.intents.push(LiveIntent::RemoveForward(f.id));
                }
            }
        }
        if r.clicked(topup_go()) {
            match q.field_text(topup_field()).trim().parse::<u64>() {
                Ok(sats) if sats > 0 => self.intents.push(LiveIntent::Topup(sats)),
                _ => self.notice = "Enter the top up in whole sats".to_string(),
            }
        }
        if r.clicked(open_setup()) {
            self.go(Step::Intro);
        }
        if r.clicked(open_summary()) {
            self.go(Step::Summary);
        }
        if r.clicked(open_dashboard()) {
            self.go(Step::Dashboard);
        }
        if r.clicked(next_button()) {
            self.advance(q);
        }
        if r.clicked(back_button()) {
            let back = self.step.previous();
            self.go(back);
        }
    }

    fn advance(&mut self, q: &Query) {
        match self.step {
            Step::Info | Step::Category => {
                self.intents.push(LiveIntent::Save(self.form.clone()));
            }
            Step::Goal => {
                let name = q.field_text(goal_name_field()).trim().to_string();
                let amount = q.field_text(goal_amount_field()).trim().to_string();
                if self.form.goal.trim().is_empty() && !name.is_empty() {
                    match amount.parse::<u64>() {
                        Ok(sats) if sats > 0 => {
                            self.intents.push(LiveIntent::CreateGoal { name, sats });
                        }
                        _ => {
                            self.notice = "Enter the goal amount in whole sats".to_string();
                            return;
                        }
                    }
                } else {
                    self.intents.push(LiveIntent::Save(self.form.clone()));
                }
            }
            _ => {}
        }
        let next = self.step.next();
        self.go(next);
    }

    fn follow_summary(&mut self) {
        if self.step != Step::Summary {
            return;
        }
        let Some(s) = &self.summary else { return };
        if s.zaps_sats.is_none()
            && !s.coordinate.is_empty()
            && self.zaps_requested.as_deref() != Some(s.coordinate.as_str())
        {
            self.zaps_requested = Some(s.coordinate.clone());
            self.intents
                .push(LiveIntent::LoadZaps(s.coordinate.clone()));
        }
    }

    pub fn build(&mut self, t: &mut Tree, r: &Responses, q: &Query, class: SizeClass) {
        self.apply(r, q);
        self.follow_summary();
        t.col().expand().align(Align::Stretch);
        let intro = is_intro(self.step);
        if !intro {
            t.row().pad(Space::Md).gap(Space::Sm).align(Align::Center);
            t.label("Go live").text_size(20.0);
            t.spacer();
            if self.signed_in {
                t.button(refresh(), "Reload");
            }
            t.end();
        }
        if !self.signed_in {
            t.col().pad(Space::Md).gap(Space::Sm).align(Align::Stretch);
            t.label("Sign in first").role(Role::Title);
            t.label("Open the You tab and sign in with Nostr to reach the dashboard")
                .role(Role::Hint)
                .wrap_lines(3);
            t.end();
            t.end();
            return;
        }
        if self.account.is_none() {
            t.col().pad(Space::Md).gap(Space::Sm).align(Align::Stretch);
            if self.notice.is_empty() {
                t.label("Loading your account").role(Role::Hint);
                t.busy();
            } else {
                t.label(&self.notice).role(Role::Hint).wrap_lines(4);
            }
            t.end();
            t.end();
            return;
        }
        t.scroll(page_scroll()).expand();
        if intro {
            self.wizard(t, class);
            t.end();
            t.end();
            return;
        }
        let width = if class.side_nav() {
            2.0 * COLUMN_MAX_DP + COLUMN_GAP_DP
        } else {
            FORM_MAX_DP
        }
        .min(t.width);
        t.col()
            .pad(Space::Md)
            .gap(Space::Md)
            .align(Align::Stretch)
            .max_w(width);
        match self.step {
            Step::Dashboard => self.dashboard(t, class),
            Step::Summary => self.summary_page(t),
            step => self.setup(t, step),
        }
        t.end();
        t.end();
        t.end();
    }

    pub fn sheet(&self, t: &mut Tree) {
        if self.confirm_key {
            self.key_dialog(t);
        }
    }

    fn notice_line(&self, t: &mut Tree) {
        if !self.notice.is_empty() {
            t.label(&self.notice).role(Role::Hint).wrap_lines(4);
        }
    }

    fn setup_header(&self, t: &mut Tree, step: Step, heading: &str) {
        if let Some(i) = step.setup_index() {
            t.label(&format!("Step {} of {}", i + 1, SETUP_STEPS.len()))
                .role(Role::Hint);
            t.progress((i + 1) as f32 / SETUP_STEPS.len() as f32);
        }
        t.label(heading).text_size(22.0).wrap_lines(2);
    }

    fn setup(&self, t: &mut Tree, step: Step) {
        let Some(a) = self.account.clone() else {
            return;
        };
        if step == Step::Intro {
            self.setup_header(t, step, "Welcome to zap.stream");
            t.label("Viewers can tip you any amount. Tips go straight to your wallet.")
                .role(Role::Hint)
                .wrap_lines(4);
            t.label("Endpoint costs").role(Role::Title);
            for e in &a.endpoints {
                t.panel().gap(Space::Xs).align(Align::Stretch);
                t.label(&e.name).role(Role::Title);
                t.label(&format!("{} sats per {}", e.cost_rate, e.cost_unit))
                    .role(Role::Hint);
                t.label(&e.capabilities.join(", "))
                    .role(Role::Hint)
                    .wrap_lines(3);
                t.end();
            }
            if !a.tos_accepted {
                t.label("Accept the terms of service to stream")
                    .role(Role::Hint)
                    .wrap_lines(2);
                t.label(&a.tos_link).role(Role::Caption).wrap_lines(2);
                t.button(accept_tos(), "Accept terms");
            }
            self.notice_line(t);
            t.button(next_button(), "Create stream");
        }
    }

    fn wizard(&self, t: &mut Tree, class: SizeClass) {
        let desk = class.side_nav();
        let avail = t.width - crate::home::side_width_dp(t.width);
        let width = avail.min(WIZARD_COLUMN_DP);
        let top = if desk { 32.0 } else { 16.0 };
        t.col().align(Align::Stretch).padding(Edges {
            left: 0.0,
            right: 0.0,
            top,
            bottom: top,
        });
        t.col()
            .align_self(Align::Center, Align::Inherit)
            .w(width)
            .align(Align::Stretch)
            .padding(Edges {
                left: 16.0,
                right: 16.0,
                top: 0.0,
                bottom: 0.0,
            });
        t.col().align(Align::Stretch).gaps(0.0, 16.0);
        self.step_row(t);
        let title = self.title();
        t.label(title).part("intro_title").named("title");
        match self.step {
            Step::Info => self.wizard_info(t, desk),
            Step::Category => self.wizard_category(t, desk),
            Step::Forward => self.wizard_forward(t, desk),
            Step::Goal => self.wizard_goal(t, desk),
            Step::Final => self.wizard_final(t, desk),
            _ => {}
        }
        t.end();
        t.end();
        t.end();
    }

    fn title(&self) -> &'static str {
        intro_title(self.step)
    }

    fn step_row(&self, t: &mut Tree) {
        let at = intro_index(self.step).unwrap_or(0);
        let done = |i: usize| self.step != Step::Final && i <= at;
        t.row()
            .gaps(8.0, 8.0)
            .align(Align::Stretch)
            .named("steps")
            .margin(Edges {
                bottom: 24.0,
                ..Edges::default()
            });
        for (i, (_, name, _)) in INTRO_STEPS.iter().enumerate() {
            t.col()
                .gaps(0.0, 8.0)
                .flex(1.0)
                .align(Align::Stretch)
                .named(&format!("steps.item.{i}"));
            t.col()
                .h(4.0)
                .part(if done(i) {
                    "intro_bar_done"
                } else {
                    "intro_bar"
                })
                .named(&format!("steps.bar.{i}"));
            t.end();
            t.label(name).part(if done(i) {
                "intro_step_done"
            } else {
                "intro_step"
            });
            t.end();
        }
        t.end();
    }

    fn upload_button(&self, t: &mut Tree, desk: bool) {
        t.row()
            .part(if desk {
                "intro_upload"
            } else {
                "intro_upload_small"
            })
            .align(Align::Center)
            .id(upload_button())
            .focusable()
            .named("button.0");
        t.label("Upload").part(if desk {
            "intro_upload_text"
        } else {
            "intro_upload_small_text"
        });
        t.svg("intro_upload_icon", "upload");
        t.end();
    }

    fn primary_button(&self, t: &mut Tree, desk: bool, id: Id, label: &str, name: &str) {
        t.row()
            .part(if desk {
                "intro_button"
            } else {
                "intro_button_small"
            })
            .align(Align::Center)
            .justify(Justify::Center)
            .id(id)
            .focusable()
            .named(name);
        t.label(label).part(if desk {
            "intro_button_text"
        } else {
            "intro_button_small_text"
        });
        t.end();
    }

    fn wizard_info(&self, t: &mut Tree, desk: bool) {
        self.input_box(t, title_field(), "Stream Title", "input.0", 40.0, false);
        self.input_box(t, summary_field(), "Description", "input.1", 40.0, false);
        t.row().gaps(8.0, 8.0).align(Align::Stretch);
        self.input_box(
            t,
            image_field(),
            "Cover image URL (optional)",
            "input.2",
            40.0,
            true,
        );
        self.upload_button(t, desk);
        t.end();
        t.label("Recommended size: 1920x1080 (16:9)")
            .part("intro_note")
            .named("note");
        self.primary_button(t, desk, next_button(), "Continue", "button.1");
    }

    fn input_box(&self, t: &mut Tree, id: Id, placeholder: &str, name: &str, h: f32, flex: bool) {
        if flex {
            t.col()
                .part("intro_box")
                .h(h)
                .flex(1.0)
                .align(Align::Stretch)
                .named(name);
        } else {
            t.col()
                .part("intro_box")
                .h(h)
                .align(Align::Stretch)
                .named(name);
        }
        t.field(id, placeholder)
            .part("intro_plain")
            .surface_none()
            .h(h - 16.0);
        t.end();
    }

    fn wizard_category(&self, t: &mut Tree, desk: bool) {
        t.col().gaps(0.0, 4.0).align(Align::Stretch);
        t.label("Category").part("intro_label");
        self.select_box(t, IntroSelect::Category, 40.0, false, None);
        t.end();
        t.col().gaps(0.0, 4.0).align(Align::Stretch);
        t.label("Tags").part("intro_label");
        self.input_box(t, tags_field(), "Music,DJ,English", "input.1", 38.4, false);
        t.end();
        self.primary_button(t, desk, next_button(), "Continue", "button");
    }

    fn wizard_forward(&self, t: &mut Tree, desk: bool) {
        t.col().gap(Space::None).align(Align::Stretch).named("text");
        t.label(FORWARD_HELP).part("intro_text").wrap_lines(2);
        t.label(FORWARD_HELP_MORE).part("intro_text").wrap_lines(2);
        t.end();
        t.col().gaps(0.0, 8.0).align(Align::Stretch);
        if desk {
            t.row().gaps(8.0, 8.0).align(Align::Stretch);
            self.select_box(t, IntroSelect::Platform, 40.0, true, None);
            self.input_box(
                t,
                forward_name_field(),
                "Display name",
                "input.1",
                40.0,
                true,
            );
            t.end();
        } else {
            self.select_box(t, IntroSelect::Platform, 38.0, false, None);
            self.input_box(
                t,
                forward_name_field(),
                "Display name",
                "input.1",
                40.0,
                false,
            );
        }
        self.input_box(
            t,
            forward_target_field(),
            "Stream key",
            "input.2",
            40.0,
            false,
        );
        t.row()
            .part(if desk {
                "intro_forward"
            } else {
                "intro_forward_small"
            })
            .align(Align::Center)
            .justify(Justify::Center)
            .id(forward_add())
            .focusable()
            .named("button.0");
        t.label("Add forward").part(if desk {
            "intro_forward_text"
        } else {
            "intro_forward_small_text"
        });
        t.end();
        t.end();
        self.primary_button(t, desk, next_button(), "Continue", "button.1");
    }

    fn wizard_goal(&self, t: &mut Tree, desk: bool) {
        t.label(GOAL_HELP).part("intro_text").named("text");
        self.select_box(t, IntroSelect::Goal, 38.0, false, None);
        let row_w = if desk { WIZARD_MAX_DP } else { t.width - 32.0 };
        let (num, sel) = goal_amount_widths(row_w);
        t.row().gaps(8.0, 8.0).align(Align::Stretch);
        self.input_box(t, goal_name_field(), "Goal Name", "input.1", 40.0, true);
        t.row().gap(Space::None).align(Align::Stretch);
        t.col()
            .part("intro_box")
            .h(40.0)
            .w(num)
            .align(Align::Stretch)
            .named("input.2");
        t.field(goal_amount_field(), "")
            .part("intro_plain")
            .surface_none()
            .h(24.0)
            .keyboard(KeyboardHint::Number);
        t.end();
        self.select_box(t, IntroSelect::Currency, 40.0, false, Some(sel));
        t.end();
        t.end();
        self.primary_button(t, desk, next_button(), "Continue", "button");
    }

    fn select_box(&self, t: &mut Tree, kind: IntroSelect, h: f32, flex: bool, w: Option<f32>) {
        let name = match kind {
            IntroSelect::Category | IntroSelect::Platform | IntroSelect::Goal => "input.0",
            IntroSelect::Currency => "input.3",
        };
        let text = match kind {
            IntroSelect::Category => self.selected_category(),
            IntroSelect::Platform => {
                FORWARD_PLATFORMS[self.platform.min(FORWARD_PLATFORMS.len() - 1)].to_string()
            }
            IntroSelect::Goal => "New Goal".to_string(),
            IntroSelect::Currency => {
                CURRENCIES[self.currency.min(CURRENCIES.len() - 1)].to_string()
            }
        };
        let mut b = t
            .col()
            .part("intro_box")
            .h(h)
            .align(Align::Stretch)
            .id(select_trigger(kind))
            .focusable()
            .named(name);
        if let Some(w) = w {
            b = b.w(w);
        }
        if flex {
            b = b.flex(1.0);
        }
        let _ = b;
        t.label(&text)
            .part("intro_plain")
            .surface_none()
            .wrap_lines(1);
        t.end();
        if self.menu != Some(kind) {
            return;
        }
        let full = (t.width - crate::home::side_width_dp(t.width)).min(WIZARD_COLUMN_DP) - 32.0;
        let panel = if let Some(w) = w {
            w
        } else if flex {
            (full - 8.0) * 0.5
        } else {
            full
        };
        t.menu(select_menu(), select_trigger(kind));
        t.col()
            .part("intro_menu")
            .gaps(0.0, 4.0)
            .align(Align::Stretch)
            .w(panel);
        for (j, opt) in select_options(kind).iter().enumerate() {
            t.row()
                .part("intro_option")
                .align(Align::Stretch)
                .id(select_option(kind, j))
                .focusable()
                .named(&format!("{name}.option.{j}"));
            t.label(opt)
                .part("intro_plain")
                .surface_none()
                .wrap_lines(1);
            t.end();
        }
        t.end();
        t.end();
    }

    fn wizard_final(&self, t: &mut Tree, desk: bool) {
        t.label(FINAL_HELP).part("intro_text").named("text");
        self.primary_button(t, desk, open_dashboard(), "Go to Dashboard", "button");
    }

    pub fn selected_category(&self) -> String {
        self.form
            .category_tag()
            .and_then(|t| t.strip_prefix("internal:"))
            .and_then(|id| CATEGORIES.iter().find(|c| c.id == id))
            .map(|c| c.name.to_string())
            .unwrap_or_else(|| "Select a category".to_string())
    }

    fn category_chips(&self, t: &mut Tree) {
        let selected = self.form.category_tag();
        t.grid(2).gap(Space::Sm);
        for (i, c) in CATEGORIES.iter().enumerate() {
            let on = selected == Some(format!("internal:{}", c.id).as_str());
            t.button(category_chip(i), c.name).selected(on);
        }
        t.end();
    }

    fn forwards(&self, t: &mut Tree, a: &AccountView) {
        for (i, f) in a.forwards.iter().enumerate() {
            t.row().gap(Space::Sm).align(Align::Center);
            t.label(&f.name).wrap_lines(1).flex(1.0);
            if f.disabled {
                t.badge("off");
            }
            t.button(forward_remove(i), "Remove");
            t.end();
        }
        t.field(forward_name_field(), "Name");
        t.field(forward_target_field(), "rtmp://host/app/key")
            .keyboard(KeyboardHint::Url);
        t.button(forward_add(), "Add destination");
    }

    fn key_block(&self, t: &mut Tree, a: &AccountView) {
        if a.endpoints.is_empty() {
            t.label("This server offers no stream endpoints")
                .role(Role::Hint);
            return;
        }
        if a.endpoints.len() > 1 {
            t.wrap().gap(Space::Sm);
            for (i, e) in a.endpoints.iter().enumerate() {
                t.button(endpoint_chip(i), &e.name)
                    .selected(i == self.endpoint);
            }
            t.end();
        }
        let e = &a.endpoints[self.endpoint.min(a.endpoints.len() - 1)];
        t.label("Server URL").role(Role::Hint);
        t.label(&e.url).wrap_lines(2);
        t.button(copy_url(), "Copy URL");
        t.label("Stream key").role(Role::Hint);
        t.label(&crate::live_api::shown_key(&e.key, self.key_shown))
            .wrap_lines(2);
        t.col().gap(Space::Sm).align(Align::Stretch);
        t.button(
            show_key(),
            if self.key_shown {
                "Hide key"
            } else {
                "Show key"
            },
        );
        t.button(copy_key(), "Copy key");
        t.button(new_key(), "Create another key");
        t.end();
        if self.key_shown && self.key_qr.is_some() {
            t.label("Scan with a phone encoder")
                .role(Role::Hint)
                .wrap_lines(2);
            t.custom(key_qr(), QR_SIDE_DP, QR_SIDE_DP);
        }
        if a.extra_keys > 0 {
            t.label(&format!("{} additional keys on this account", a.extra_keys))
                .role(Role::Caption)
                .wrap_lines(2);
        }
    }

    fn go_live_card(&self, t: &mut Tree, a: &AccountView) {
        t.panel().gap(Space::Sm).align(Align::Stretch);
        t.row().gap(Space::Sm).align(Align::Center);
        t.label("Stream status").role(Role::Title).flex(1.0);
        t.badge(status_text(self.status));
        t.end();
        let hint = match self.status {
            Status::Live => "You are live. Stop streaming in your encoder to end the broadcast",
            Status::Planned => "A stream is planned. Start your encoder to go live",
            _ => "Offline. Start your encoder with the details below to go live",
        };
        t.label(hint).role(Role::Hint).wrap_lines(3);
        self.key_block(t, a);
        if self.summary.is_some() {
            t.button(open_summary(), "Last stream summary");
        }
        t.end();
    }

    fn account_card(&self, t: &mut Tree, a: &AccountView) {
        t.panel().gap(Space::Sm).align(Align::Stretch);
        t.label("Account").role(Role::Title);
        t.label(&format!("Balance: {} sats", a.balance));
        if let Some(m) = a.minutes_of_streaming(self.endpoint) {
            t.label(&format!("About {:.1} hours of streaming", m / 60.0))
                .role(Role::Hint);
        }
        if !a.tos_accepted {
            t.label("Terms of service not accepted")
                .role(Role::Hint)
                .wrap_lines(2);
            t.button(accept_tos(), "Accept terms");
        }
        t.field(topup_field(), "Top up in sats")
            .keyboard(KeyboardHint::Number);
        t.button(topup_go(), "Get invoice");
        if self.topup_qr.is_some() {
            t.label("Pay this Lightning invoice").role(Role::Hint);
            t.custom(topup_qr(), QR_SIDE_DP, QR_SIDE_DP);
        }
        self.notice_line(t);
        t.end();
    }

    fn info_card(&self, t: &mut Tree) {
        t.panel().gap(Space::Sm).align(Align::Stretch);
        t.label("Stream info").role(Role::Title);
        t.field(title_field(), "Stream title");
        t.field(summary_field(), "Description");
        t.field(image_field(), "Cover image URL")
            .keyboard(KeyboardHint::Url);
        t.field(tags_field(), "Tags, separated by commas");
        t.label("Category").role(Role::Hint);
        self.category_chips(t);
        t.field(goal_field(), "Goal event id");
        t.row().gap(Space::Sm).align(Align::Center);
        t.toggle(warning_toggle(), self.form.content_warning);
        t.label("Content warning").flex(1.0);
        t.end();
        t.button(save(), "Save");
        t.end();
    }

    fn forward_card(&self, t: &mut Tree, a: &AccountView) {
        t.panel().gap(Space::Sm).align(Align::Stretch);
        t.label("Stream forwarding").role(Role::Title);
        self.forwards(t, a);
        t.end();
    }

    fn dashboard(&self, t: &mut Tree, class: SizeClass) {
        let Some(a) = self.account.clone() else {
            return;
        };
        if class.side_nav() {
            t.row().gap(Space::Lg).align(Align::Start);
            t.col()
                .gap(Space::Md)
                .align(Align::Stretch)
                .max_w(COLUMN_MAX_DP)
                .flex(1.0);
            self.go_live_card(t, &a);
            self.account_card(t, &a);
            t.end();
            t.col()
                .gap(Space::Md)
                .align(Align::Stretch)
                .max_w(COLUMN_MAX_DP)
                .flex(1.0);
            self.info_card(t);
            self.forward_card(t, &a);
            t.end();
            t.end();
        } else {
            self.go_live_card(t, &a);
            self.info_card(t);
            self.account_card(t, &a);
            self.forward_card(t, &a);
        }
        t.button(open_setup(), "Run the setup steps again");
    }

    fn summary_page(&self, t: &mut Tree) {
        t.label("Stream summary").text_size(24.0);
        match &self.summary {
            Some(s) => {
                t.label(&s.title).role(Role::Title).wrap_lines(2);
                t.grid(2).gap(Space::Sm);
                stat(t, "Duration", &duration_text(s.duration_secs));
                stat(
                    t,
                    "Viewers",
                    &s.viewers
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "n/a".into()),
                );
                stat(
                    t,
                    "Zapped",
                    &s.zaps_sats
                        .map(|v| format!("{v} sats"))
                        .unwrap_or_else(|| "loading".into()),
                );
                t.end();
            }
            None => {
                t.label("No ended stream found yet").role(Role::Hint);
            }
        }
        t.button(open_dashboard(), "Back to dashboard");
    }

    fn key_dialog(&self, t: &mut Tree) {
        let _ = t.dialog(dialog()).dismissable();
        t.panel()
            .gap(Space::Sm)
            .align(Align::Stretch)
            .max_w(DIALOG_MAX_DP)
            .align_self(Align::Center, Align::Center);
        t.label("Create another stream key?").role(Role::Title);
        t.label("The new key is tied to its own stream event. Your current key keeps working.")
            .role(Role::Hint)
            .wrap_lines(5);
        t.row().gap(Space::Sm);
        t.button(dialog_cancel(), "Cancel");
        t.button(dialog_confirm(), "Create key").default_focus();
        t.end();
        t.end();
        t.end();
    }
}

fn stat(t: &mut Tree, label: &str, value: &str) {
    t.panel().gap(Space::Xs).align(Align::Stretch);
    t.label(label).role(Role::Hint);
    t.label(value).text_size(22.0).wrap_lines(1);
    t.end();
}

pub fn status_text(s: Status) -> &'static str {
    match s {
        Status::Live => "Live",
        Status::Planned => "Planned",
        Status::Ended => "Ended",
        Status::Unknown => "Offline",
    }
}
