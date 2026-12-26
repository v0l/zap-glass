use glass_bench::core::SizeClass;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::ui::qr::QrModules;
use glass_bench::widgets::settings::PITCH_DP;
use glass_bench::widgets::{
    Align, Id, Query, Responses, Role, SettingsChange, SettingsScreen, Space, Tree,
};

use crate::account::Profile;

pub const QR_SIDE_DP: f32 = 200.0;
pub const FORM_MAX_DP: f32 = 520.0;
pub const TAB_NAMES: [&str; 3] = ["Profile", "Follows", "Options"];

pub fn qr_node() -> Id {
    Id::new("login-qr")
}
pub fn bunker_field() -> Id {
    Id::new("login-bunker")
}
pub fn nsec_field() -> Id {
    Id::new("login-nsec")
}
pub fn connect() -> Id {
    Id::new("login-connect")
}
pub fn sign_in_key() -> Id {
    Id::new("login-key")
}
pub fn generate() -> Id {
    Id::new("login-generate")
}
pub fn android() -> Id {
    Id::new("login-android")
}
pub fn account_tabs() -> Id {
    Id::new("account-tabs")
}
pub fn save_profile() -> Id {
    Id::new("account-save")
}
pub fn reload() -> Id {
    Id::new("account-reload")
}
pub fn sign_out() -> Id {
    Id::new("account-sign-out")
}
pub fn profile_field(i: usize) -> Id {
    Id::new("profile-field").index(i as u32)
}
pub fn follows_list() -> Id {
    Id::new("follows-list")
}
pub fn account_avatar() -> Id {
    Id::new("account-avatar")
}
pub fn page_scroll() -> Id {
    Id::new("account-scroll")
}

pub const PROFILE_FIELDS: [&str; 6] = [
    "Name",
    "Display name",
    "About",
    "Picture URL",
    "NIP-05 address",
    "Lightning address",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    pub method: String,
    pub npub: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Bunker(String),
    Nsec(String),
    Generate,
    Android,
    SignOut,
    SaveProfile(Profile),
    Reload,
}

pub struct AccountScreen {
    pub session: Option<SessionView>,
    pub tab: usize,
    pub notice: String,
    pub qr: Option<QrModules>,
    pub profile: Profile,
    pub follows: Vec<String>,
    pub follow_pitch_dp: f32,
    pub intents: Vec<Intent>,
    pub settings: SettingsScreen,
    pub android_available: bool,
    pub store_name: String,
    pub fill: Option<Profile>,
    pub qr_dismissed: bool,
    pub live: bool,
    pub avatar_dp: f32,
}

fn settings_model() -> SettingsModel {
    SettingsModel::new(vec![Category::new(
        "general",
        "General",
        vec![
            Row::choice("language", "Language", &["English"], 0),
            Row::info("relays", "Relay list", "Set up in a later release"),
            Row::action("signout", "Sign out"),
        ],
    )])
}

impl Default for AccountScreen {
    fn default() -> Self {
        let mut settings = SettingsScreen::new(settings_model());
        settings.open("general");
        AccountScreen {
            session: None,
            tab: 0,
            notice: String::new(),
            qr: None,
            profile: Profile::default(),
            follows: Vec::new(),
            follow_pitch_dp: 0.0,
            intents: Vec::new(),
            settings,
            android_available: cfg!(target_os = "android"),
            store_name: String::new(),
            fill: None,
            qr_dismissed: false,
            live: false,
            avatar_dp: 0.0,
        }
    }
}

impl AccountScreen {
    pub fn set_profile(&mut self, profile: Profile) {
        self.fill = Some(profile.clone());
        self.profile = profile;
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
        if self.session.is_none() {
            if r.clicked(connect()) {
                let text = q.field_text(bunker_field()).trim().to_string();
                if text.is_empty() {
                    self.notice = "Paste a bunker:// URL first".to_string();
                } else {
                    self.intents.push(Intent::Bunker(text));
                }
            }
            if r.clicked(sign_in_key()) {
                let text = q.field_text(nsec_field()).trim().to_string();
                if text.is_empty() {
                    self.notice = "Paste an nsec first".to_string();
                } else {
                    self.intents.push(Intent::Nsec(text));
                }
            }
            if r.clicked(generate()) {
                self.intents.push(Intent::Generate);
            }
            if r.clicked(android()) {
                self.intents.push(Intent::Android);
            }
            return;
        }
        if r.changed(account_tabs()) {
            self.tab = (r.index(account_tabs()) as usize).min(TAB_NAMES.len() - 1);
        }
        if r.clicked(save_profile()) {
            let p = Profile {
                name: q.field_text(profile_field(0)).to_string(),
                display_name: q.field_text(profile_field(1)).to_string(),
                about: q.field_text(profile_field(2)).to_string(),
                picture: q.field_text(profile_field(3)).to_string(),
                nip05: q.field_text(profile_field(4)).to_string(),
                lud16: q.field_text(profile_field(5)).to_string(),
            };
            self.intents.push(Intent::SaveProfile(p));
        }
        if r.clicked(reload()) {
            self.intents.push(Intent::Reload);
        }
        if r.clicked(sign_out()) {
            self.intents.push(Intent::SignOut);
        }
        self.settings.apply(r);
        for e in self.settings.events.drain(..) {
            if let SettingsChange::Run(path) = e
                && path.ends_with("signout")
            {
                self.intents.push(Intent::SignOut);
            }
        }
    }

    pub fn build(&mut self, t: &mut Tree, r: &Responses, q: &Query, class: SizeClass) {
        self.apply(r, q);
        t.col().expand().align(Align::Stretch);
        t.row().pad(Space::Md).align(Align::Center);
        t.label("Account").text_size(20.0);
        t.end();
        match self.session.clone() {
            None => self.login(t, class),
            Some(s) => self.account(t, q, &s),
        }
        t.end();
    }

    fn notice_line(&self, t: &mut Tree) {
        if !self.notice.is_empty() {
            t.label(&self.notice).role(Role::Hint).wrap_lines(3);
        }
    }

    fn login(&self, t: &mut Tree, class: SizeClass) {
        t.scroll(page_scroll()).expand();
        t.col().pad(Space::Md).gap(Space::Md).align(Align::Stretch);
        let two_up = !matches!(class, SizeClass::Compact);
        if two_up {
            t.row().gap(Space::Lg).align(Align::Start);
        } else {
            t.col().gap(Space::Md).align(Align::Stretch);
        }
        t.col()
            .gap(Space::Sm)
            .align(Align::Stretch)
            .max_w(FORM_MAX_DP);
        t.label("Sign in with a remote signer").role(Role::Title);
        t.label("Paste a bunker:// URL from your signer app")
            .role(Role::Hint)
            .wrap_lines(3);
        t.field(bunker_field(), "bunker://...")
            .keyboard(KeyboardHint::Url);
        t.button(connect(), "Connect");
        t.end();
        t.col().gap(Space::Sm).align(Align::Center);
        t.label("Or scan with your signer").role(Role::Hint);
        t.custom(qr_node(), QR_SIDE_DP, QR_SIDE_DP);
        t.end();
        t.end();
        t.col()
            .gap(Space::Sm)
            .align(Align::Stretch)
            .max_w(FORM_MAX_DP);
        t.label("Use a key on this device").role(Role::Title);
        t.label(&format!(
            "Stored only in the credential store: {}",
            self.store_name
        ))
        .role(Role::Hint)
        .wrap_lines(3);
        t.field(nsec_field(), "nsec1...")
            .keyboard(KeyboardHint::Password);
        t.button(sign_in_key(), "Sign in with key");
        t.button(generate(), "Create a new key");
        t.end();
        if self.android_available {
            t.button(android(), "Sign in with an Android signer");
        }
        self.notice_line(t);
        t.end();
        t.end();
    }

    fn account(&mut self, t: &mut Tree, q: &Query, s: &SessionView) {
        t.col().pad(Space::Md).gap(Space::Sm).align(Align::Stretch);
        t.custom(account_avatar(), self.avatar_dp, self.avatar_dp)
            .align_self(Align::Start, Align::Inherit);
        t.label(&format!("Signed in with {}", s.method))
            .role(Role::Hint);
        t.label(&s.npub).wrap_lines(2);
        t.segmented(account_tabs(), &TAB_NAMES.join("\n"), self.tab);
        t.end();
        match self.tab {
            0 => self.profile_tab(t),
            1 => self.follows_tab(t, q),
            _ => {
                let rows = self.settings.row_count();
                let window = q.window(self.settings.list, rows, PITCH_DP);
                self.settings.build(t, window);
            }
        }
    }

    fn profile_tab(&self, t: &mut Tree) {
        t.scroll(page_scroll()).expand();
        t.col().pad(Space::Md).gap(Space::Sm).align(Align::Stretch);
        for (i, name) in PROFILE_FIELDS.iter().enumerate() {
            t.label(name).role(Role::Hint);
            let hint = if i < 3 {
                KeyboardHint::Text
            } else {
                KeyboardHint::Url
            };
            t.field(profile_field(i), name).keyboard(hint);
        }
        t.col().gap(Space::Sm).align(Align::Stretch);
        t.button(save_profile(), "Save profile");
        t.button(reload(), "Reload");
        t.button(sign_out(), "Sign out");
        t.end();
        self.notice_line(t);
        t.end();
        t.end();
    }

    fn follows_tab(&self, t: &mut Tree, q: &Query) {
        t.col().pad(Space::Md).gap(Space::Xs).align(Align::Stretch);
        t.label(&format!("Following {}", self.follows.len()))
            .role(Role::Title);
        t.end();
        let count = self.follows.len();
        let pitch = self.follow_pitch_dp;
        let window = q.window(follows_list(), count, pitch);
        t.vlist(follows_list(), count, pitch, window)
            .pad(Space::Md)
            .expand();
        for f in &self.follows[window.0..window.1] {
            t.label(f).wrap_lines(1);
        }
        t.end();
    }
}
