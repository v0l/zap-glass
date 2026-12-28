use glass_bench::core::SizeClass;
use glass_bench::core::flow::{Inset, Justify};
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::ui::qr::QrModules;
use glass_bench::widgets::{Align, Id, Query, Responses, Role, Space, Tree};

use crate::account::Profile;
use crate::home::SM_DP;
use crate::profile_check::FieldError;
use crate::screen::Page;
use crate::theme::ACCENTS;

pub const QR_SIDE_DP: f32 = 200.0;
pub const FORM_MAX_DP: f32 = 520.0;
pub const TAB_NAMES: [&str; 2] = ["Account", "Profile"];
const XL_MIN_DP: f32 = 1280.0;
const DOT_PARTS: [&str; 9] = [
    "settings_dot_0",
    "settings_dot_1",
    "settings_dot_2",
    "settings_dot_3",
    "settings_dot_4",
    "settings_dot_5",
    "settings_dot_6",
    "settings_dot_7",
    "settings_dot_8",
];
const PIN: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
};
const NSEC_HINT: &str = "Anyone with this key can post as you. Keep it in a password manager.";
const NIP05_HINT: &str = "Usernames are not unique on Nostr. The nostr address is your unique human-readable address that is unique to you upon registration.";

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
pub fn account_tab(i: usize) -> Id {
    Id::new("account-tab").index(i as u32)
}
pub fn copy_public() -> Id {
    Id::new("copy-public-key")
}
pub fn copy_secret() -> Id {
    Id::new("copy-private-key")
}
pub fn accent_dot(i: usize) -> Id {
    Id::new("accent-dot").index(i as u32)
}
pub fn wallet_field() -> Id {
    Id::new("wallet-nwc")
}
pub fn wallet_connect() -> Id {
    Id::new("wallet-connect")
}
pub fn wallet_remove() -> Id {
    Id::new("wallet-remove")
}
pub fn edit_picture() -> Id {
    Id::new("edit-picture")
}
pub fn save_profile() -> Id {
    Id::new("save-profile")
}
pub fn profile_field(i: usize) -> Id {
    Id::new("profile-field").index(i as u32)
}
pub fn page_scroll() -> Id {
    Id::new("account-scroll")
}

pub const ABOUT_FIELD: usize = 1;

pub const PROFILE_LIMITS: [usize; 5] = [100, 500, 256, 256, 256];

pub const PROFILE_FIELDS: [&str; 5] = [
    "Name",
    "About",
    "Website",
    "Nostr Address",
    "Lightning Address",
];

pub fn profile_texts(p: &Profile) -> [&str; 5] {
    [&p.name, &p.about, &p.website, &p.nip05, &p.lud16]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    pub method: String,
    pub npub: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Nip05,
    Lud16,
}

pub const CHECKED_FIELDS: [(Field, usize); 2] = [(Field::Nip05, 3), (Field::Lud16, 4)];

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Check(Field, String),
    PickPicture,
    Bunker(String),
    Nsec(String),
    Generate,
    Android,
    SignOut,
    SaveProfile(Profile),
    Reload,
    Copy(Id, String),
    CopySecret,
    Wallet(String),
    RemoveWallet,
}

pub struct AccountScreen {
    pub session: Option<SessionView>,
    pub notice: String,
    pub upload_error: Option<String>,
    pub field_errors: [Option<FieldError>; 2],
    watched: [Option<String>; 2],
    pub qr: Option<QrModules>,
    pub profile: Profile,
    pub intents: Vec<Intent>,
    pub android_available: bool,
    pub store_name: String,
    pub fill: Option<Profile>,
    pub qr_dismissed: bool,
    pub accent: String,
    pub accent_picked: bool,
    pub wallet: bool,
    pub balance_sats: Option<u64>,
    pub copied: Option<Id>,
}

impl Default for AccountScreen {
    fn default() -> Self {
        AccountScreen {
            session: None,
            notice: String::new(),
            upload_error: None,
            field_errors: [None; 2],
            watched: [None, None],
            qr: None,
            profile: Profile::default(),
            intents: Vec::new(),
            android_available: cfg!(target_os = "android"),
            store_name: String::new(),
            fill: None,
            qr_dismissed: false,
            accent: ACCENTS[0].to_string(),
            accent_picked: false,
            wallet: false,
            balance_sats: None,
            copied: None,
        }
    }
}

impl AccountScreen {
    pub fn watch(&mut self, field: Field, text: &str) {
        let i = field as usize;
        if self.watched[i].as_deref() == Some(text) {
            return;
        }
        if text.is_empty() {
            self.field_errors[i] = None;
        }
        self.watched[i] = Some(text.to_string());
        self.intents.push(Intent::Check(field, text.to_string()));
    }

    pub fn unwatch(&mut self) {
        self.watched = [None, None];
    }

    pub fn checked(&mut self, field: Field, value: &str, error: Option<FieldError>) {
        let i = field as usize;
        if self.watched[i].as_deref() == Some(value) {
            self.field_errors[i] = error;
        }
    }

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
        if (0..TAB_NAMES.len()).any(|i| r.clicked(account_tab(i))) {
            self.copied = None;
            self.notice.clear();
        }
        if r.clicked(save_profile()) {
            let text = |i| q.field_text(profile_field(i)).to_string();
            let p = Profile {
                name: text(0),
                about: text(1),
                website: text(2),
                nip05: text(3).to_lowercase(),
                lud16: text(4).to_lowercase(),
                ..self.profile.clone()
            };
            self.intents.push(Intent::SaveProfile(p));
        }
        if r.clicked(edit_picture()) {
            self.upload_error = None;
            self.intents.push(Intent::PickPicture);
        }
        if r.clicked(copy_public())
            && let Some(s) = &self.session
        {
            self.intents
                .push(Intent::Copy(copy_public(), s.npub.clone()));
        }
        if r.clicked(copy_secret()) {
            self.intents.push(Intent::CopySecret);
        }
        for (i, colour) in ACCENTS.iter().enumerate() {
            if r.clicked(accent_dot(i)) {
                self.accent = colour.to_string();
                self.accent_picked = true;
            }
        }
        let wallet = q.field_text(wallet_field()).trim();
        if (r.clicked(wallet_connect()) || r.activated(wallet_field())) && !wallet.is_empty() {
            self.intents.push(Intent::Wallet(wallet.to_string()));
        }
        if r.clicked(wallet_remove()) {
            self.intents.push(Intent::RemoveWallet);
        }
    }

    pub fn build(
        &mut self,
        t: &mut Tree,
        (r, q): (&Responses, &Query),
        class: SizeClass,
        page: &Page,
        width: f32,
    ) {
        self.apply(r, q);
        t.col().expand().align(Align::Stretch);
        match self.session.clone() {
            None => {
                t.row().pad(Space::Md).align(Align::Center);
                t.label("Account").text_size(20.0);
                t.end();
                self.login(t, class);
            }
            Some(s) => self.settings(t, q, &s, page == &Page::AccountProfile, width),
        }
        t.end();
    }

    pub(crate) fn notice_line(&self, t: &mut Tree) {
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

    fn settings(&self, t: &mut Tree, q: &Query, s: &SessionView, profile: bool, width: f32) {
        let small = width < SM_DP;
        let page = if small {
            "settings_page_small"
        } else {
            "settings_page"
        };
        t.scroll(page_scroll()).part("page_scroll").expand();
        t.row();
        t.col().part(page).flex(1.0);
        t.text("settings_title", "Settings")
            .text_size((width * 0.026).clamp(24.0, 34.0))
            .named("title");
        tabs(t, usize::from(profile));
        if profile {
            self.profile_panel(t, width);
        } else {
            self.account_panel(t, s, width);
            self.theme_panel(t);
            self.wallet_panel(t, q, width);
        }
        self.notice_line(t);
        t.end();
        t.end();
        t.end();
    }

    fn account_panel(&self, t: &mut Tree, s: &SessionView, width: f32) {
        let small = width < SM_DP;
        panel(t, 0, "Account");
        t.col().part("settings_field_group");
        t.text("settings_panel_label", "Public key")
            .named("panel.0.label");
        let field = CopyField {
            part: "settings_copy_text",
            value: &s.npub,
            show_end: false,
            id: copy_public(),
            done: self.copied == Some(copy_public()),
            name: "panel.0.input",
        };
        copy_field(t, &field);
        t.end();
        if s.method == "local" {
            t.col().part("settings_divided");
            if small {
                t.col().part("settings_key_stack");
                key_text(t);
            } else {
                t.row().part("settings_key_row").align(Align::Center);
                t.col().flex(1.0);
                key_text(t);
                t.end();
            }
            let part = if width >= XL_MIN_DP {
                "settings_copy_button"
            } else {
                "settings_copy_button_small"
            };
            let done = self.copied == Some(copy_secret());
            t.row();
            button(
                t,
                part,
                copy_secret(),
                &["panel.0.button"],
                Some(if done { "check" } else { "copy" }),
                if done { "Copied" } else { "Copy" },
            );
            t.end();
            t.end();
            t.end();
        } else {
            t.col().part("settings_divided");
            t.col();
            t.text("settings_strong", "Remote signer");
            t.text(
                "settings_panel_hint",
                "Your key stays in your signer. Log out here to disconnect it.",
            );
            t.end();
            t.end();
        }
        end_panel(t);
    }

    fn theme_panel(&self, t: &mut Tree) {
        t.col().part("settings_panel").named("panel.1");
        t.row()
            .part("settings_panel_head")
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .named("panel.1.head");
        t.text("settings_panel_title", "Theme")
            .named("panel.1.title");
        t.row().part("settings_pill").align(Align::Center);
        t.text("settings_pill_text", "LIVE");
        t.end();
        t.end();
        t.col().part("settings_panel_body");
        t.text(
            "settings_panel_text",
            "Accent colour for buttons, live badges and highlights.",
        )
        .named("panel.1.text");
        t.wrap().part("settings_dots");
        for (i, (colour, part)) in ACCENTS.iter().zip(DOT_PARTS).enumerate() {
            t.stack()
                .part("settings_dot")
                .id(accent_dot(i))
                .focusable()
                .selected(self.accent.eq_ignore_ascii_case(colour))
                .named(&format!("panel.1.button.{i}"));
            t.stack().part(part);
            t.end();
            t.end();
        }
        t.end();
        end_panel(t);
    }

    fn wallet_panel(&self, t: &mut Tree, q: &Query, width: f32) {
        let xl = width >= XL_MIN_DP;
        panel(t, 2, "Wallet");
        if self.wallet {
            t.row().part("settings_wallet_row").align(Align::Center);
            let balance = crate::screen::grouped(self.balance_sats.unwrap_or(0));
            t.text("settings_balance", &format!("{balance} sats"))
                .flex(1.0);
            let part = if xl {
                "settings_remove"
            } else {
                "settings_remove_small"
            };
            button(
                t,
                part,
                wallet_remove(),
                &["panel.2.button"],
                None,
                "Remove",
            );
            t.end();
        } else {
            t.col().part("settings_wallet");
            t.text(
                "settings_panel_text",
                "Connect a Nostr Wallet Connect wallet to zap without leaving the stream.",
            )
            .named("panel.2.text");
            t.row().part("settings_wallet_row");
            t.row()
                .part("settings_input")
                .align(Align::Center)
                .flex(1.0)
                .named("panel.2.input");
            t.field(wallet_field(), "nostr+walletconnect://")
                .keyboard(KeyboardHint::Password)
                .part("settings_field")
                .surface_none()
                .flex(1.0);
            t.end();
            let empty = q.field_text(wallet_field()).trim().is_empty();
            let part = match (xl, empty) {
                (true, false) => "settings_connect",
                (true, true) => "settings_connect_off",
                (false, false) => "settings_connect_small",
                (false, true) => "settings_connect_small_off",
            };
            button(
                t,
                part,
                wallet_connect(),
                &["panel.2.button"],
                None,
                "Connect",
            );
            t.end();
            t.end();
        }
        end_panel(t);
    }

    fn profile_panel(&self, t: &mut Tree, width: f32) {
        let small = width < SM_DP;
        panel(t, 0, "Profile");
        t.col().part("settings_profile");
        t.row().part("settings_picture_row").align(Align::Center);
        t.stack().part("settings_picture").named("picture.0");
        if !self.profile.picture.is_empty() {
            t.picture("settings_picture_image", Some(&self.profile.picture));
        }
        t.col()
            .part("settings_edit")
            .id(edit_picture())
            .focusable()
            .align(Align::Center)
            .justify(Justify::Center)
            .inset(PIN)
            .named("panel.0.button.0");
        t.text("settings_edit_text", "Edit");
        t.end();
        t.end();
        t.text("settings_note", "Click your picture to upload a new one.")
            .wrap_lines(3)
            .named("panel.0.text");
        t.end();
        for (i, label) in PROFILE_FIELDS.iter().enumerate() {
            t.col().part("settings_field_group");
            t.text("settings_panel_label", label);
            let about = i == ABOUT_FIELD;
            t.row()
                .part(if about {
                    "settings_area"
                } else {
                    "settings_input"
                })
                .align(Align::Center)
                .named(&format!("panel.0.input.{i}"));
            let hint = if i < 2 {
                KeyboardHint::Text
            } else {
                KeyboardHint::Url
            };
            let field = t
                .field(profile_field(i), "")
                .keyboard(hint)
                .part(if about {
                    "settings_area_field"
                } else {
                    "settings_field"
                })
                .flex(1.0);
            if about {
                field.multiline(4);
            }
            t.end();
            if let Some((field, _)) = CHECKED_FIELDS.iter().find(|(_, at)| *at == i)
                && let Some(error) = self.field_errors[*field as usize]
            {
                t.text("settings_error", error.message())
                    .wrap_lines(3)
                    .named(&format!("panel.0.error.{i}"));
            }
            if i == 3 {
                t.text("settings_panel_hint", NIP05_HINT);
            }
            t.end();
        }
        if let Some(error) = &self.upload_error {
            t.text("settings_upload_error", error)
                .wrap_lines(3)
                .named("panel.0.error");
        }
        let part = if small {
            "settings_save_small"
        } else {
            "settings_save"
        };
        t.row();
        button(
            t,
            part,
            save_profile(),
            &["panel.0.button.1", "picture.1"],
            None,
            "Save",
        );
        t.end();
        t.end();
        end_panel(t);
    }
}

fn tabs(t: &mut Tree, selected: usize) {
    t.stack().part("settings_tabs").named("tabs");
    t.stack()
        .part("settings_tab_rule")
        .inset(Inset { top: None, ..PIN });
    t.end();
    t.row().part("settings_tab_row").inset(PIN);
    for (i, name) in TAB_NAMES.iter().enumerate() {
        t.row()
            .part("settings_tab")
            .id(account_tab(i))
            .focusable()
            .selected(i == selected)
            .named(&format!("tab.{i}"));
        t.text("settings_tab_text", name)
            .named(&format!("tab.{i}.text"));
        t.end();
    }
    t.end();
    t.end();
}

pub(crate) struct CopyField<'a> {
    pub part: &'a str,
    pub value: &'a str,
    pub show_end: bool,
    pub id: Id,
    pub done: bool,
    pub name: &'a str,
}

pub(crate) fn copy_field(t: &mut Tree, field: &CopyField) {
    t.row().part("settings_copy_box").align(Align::Center);
    t.row()
        .part("settings_copy_value")
        .align(Align::Center)
        .flex(1.0)
        .named(field.name);
    if field.show_end {
        t.scroll_x(field.id.index(1))
            .part("settings_copy_scroll")
            .flex(1.0)
            .from_end();
    } else {
        t.row().part("settings_copy_clip").flex(1.0);
    }
    t.text(field.part, field.value);
    t.end();
    t.end();
    t.stack()
        .part("settings_copy_icon")
        .id(field.id)
        .focusable();
    t.svg("settings_icon", if field.done { "check" } else { "copy" });
    t.end();
    t.end();
}

pub(crate) fn panel(t: &mut Tree, n: usize, title: &str) {
    panel_with(t, n, title, |_| {});
}

pub(crate) fn panel_with(t: &mut Tree, n: usize, title: &str, action: impl FnOnce(&mut Tree)) {
    t.col().part("settings_panel").named(&format!("panel.{n}"));
    t.row()
        .part("settings_panel_head")
        .align(Align::Center)
        .named(&format!("panel.{n}.head"));
    t.text("settings_panel_title", title)
        .named(&format!("panel.{n}.title"));
    action(t);
    t.end();
    t.col().part("settings_panel_body");
}

pub(crate) fn end_panel(t: &mut Tree) {
    t.end();
    t.end();
}

fn key_text(t: &mut Tree) {
    t.col();
    t.text("settings_strong", "Private key");
    t.text("settings_panel_hint", NSEC_HINT);
    t.end();
}

fn button(t: &mut Tree, part: &str, id: Id, names: &[&str], icon: Option<&str>, label: &str) {
    let mut row = t.row().part(part).align(Align::Center).id(id).focusable();
    for name in names {
        row = row.named(name);
    }
    if let Some(icon) = icon {
        t.svg("settings_icon", icon);
    }
    t.text(&format!("{part}_text"), label)
        .named(&format!("{}.text", names[0]));
    t.end();
}
