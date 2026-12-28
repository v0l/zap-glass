use glass_bench::core::flow::Justify;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::widgets::{Align, Id, Query, Responses, Run, Tree};

use crate::account::Profile;
use crate::account_screen::{AccountScreen, Intent};
use crate::dialog;

const DIALOG_WIDTH_DP: f32 = 440.0;
const WELCOME_TALLEST_DP: f32 = 660.0;
const KEY_TALLEST_DP: f32 = 360.0;
const REMOTE_TALLEST_DP: f32 = 620.0;
const SIGNUP_TALLEST_DP: f32 = 380.0;
const LINK_HEAD: usize = 18;
const LINK_TAIL: usize = 18;
const SIGNUP_STEPS: usize = 3;
const NAME_MAX_CHARS: usize = 64;
const EXTENSIONS: [(&str, &str); 3] = [
    ("Alby", "https://getalby.com/"),
    (
        "nos2x",
        "https://chrome.google.com/webstore/detail/nos2x/kpgefcfmnafjgpblomihpgmejjdanjjp",
    ),
    (
        "Nostore",
        "https://apps.apple.com/us/app/nostore/id1666553677",
    ),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Welcome,
    Key,
    Remote,
    Signup,
}

#[derive(Debug)]
pub struct LoginScreen {
    pub open: bool,
    pub step: Step,
    pub qr: Option<String>,
    pub qr_dismissed: bool,
    pub android_available: bool,
    finishing: bool,
}

impl Default for LoginScreen {
    fn default() -> Self {
        LoginScreen {
            open: false,
            step: Step::Welcome,
            qr: None,
            qr_dismissed: false,
            android_available: cfg!(target_os = "android"),
            finishing: false,
        }
    }
}

impl LoginScreen {
    pub fn show(&mut self, step: Step) {
        tracing::info!(?step, "sign in dialog");
        self.open = true;
        self.step = step;
        self.finishing = false;
    }

    pub fn wants_qr(&self) -> bool {
        self.open && self.step == Step::Remote
    }

    pub fn signing_up(&self) -> bool {
        self.open && self.step == Step::Signup
    }

    fn settle(&mut self, signed_in: bool) {
        if signed_in && self.step != Step::Signup {
            self.open = false;
        }
    }

    pub fn published(&mut self) {
        if self.finishing {
            self.open = false;
            self.finishing = false;
        }
    }
}

pub fn login_dialog() -> Id {
    Id::new("login-dialog")
}

pub fn login_close() -> Id {
    Id::new("login-close")
}

pub fn login_back() -> Id {
    Id::new("login-back")
}

pub fn login_scroll() -> Id {
    Id::new("login-scroll")
}

pub fn create_account() -> Id {
    Id::new("login-create")
}

pub fn method(i: usize) -> Id {
    Id::new("login-method").index(i as u32)
}

pub fn extension_link(i: usize) -> Id {
    Id::new("login-extension").index(i as u32)
}

pub fn bunker_field() -> Id {
    Id::new("account-bunker")
}

pub fn nsec_field() -> Id {
    Id::new("account-nsec")
}

pub fn connect() -> Id {
    Id::new("account-connect")
}

pub fn sign_in_key() -> Id {
    Id::new("account-nsec-login")
}

pub fn copy_link() -> Id {
    Id::new("login-copy-link")
}

pub fn name_field() -> Id {
    Id::new("login-name")
}

pub fn picture_button() -> Id {
    Id::new("login-picture")
}

pub fn continue_button() -> Id {
    Id::new("login-continue")
}

pub fn apply(r: &Responses, q: &Query, account: &mut AccountScreen) -> Option<&'static str> {
    let signed_in = account.session.is_some();
    account.login.settle(signed_in);
    if !account.login.open {
        return None;
    }
    if r.clicked(login_close()) || r.cancelled(login_dialog()) {
        account.login.open = false;
        account.notice.clear();
        return None;
    }
    let mut go = None;
    match account.login.step {
        Step::Welcome => {
            if r.clicked(create_account()) {
                go = Some(Step::Signup);
            }
            if r.clicked(method(0)) && account.login.android_available {
                account.intents.push(Intent::Android);
            }
            if r.clicked(method(1)) {
                go = Some(Step::Key);
            }
            if r.clicked(method(2)) {
                go = Some(Step::Remote);
            }
        }
        Step::Key => {
            if r.clicked(sign_in_key()) || r.activated(nsec_field()) {
                submit(account, q, nsec_field(), Intent::Nsec);
            }
        }
        Step::Remote => {
            if r.clicked(connect()) || r.activated(bunker_field()) {
                submit(account, q, bunker_field(), Intent::Bunker);
            }
            if r.clicked(copy_link())
                && let Some(uri) = &account.login.qr
            {
                account.intents.push(Intent::Copy(copy_link(), uri.clone()));
            }
        }
        Step::Signup => signup(r, q, account),
    }
    if r.clicked(login_back()) {
        go = Some(Step::Welcome);
    }
    if let Some(step) = go {
        account.notice.clear();
        account.copied = None;
        account.login.show(step);
        if step == Step::Signup {
            account.profile = Profile::default();
        }
    }
    (0..EXTENSIONS.len())
        .find(|i| r.clicked(extension_link(*i)))
        .map(|i| EXTENSIONS[i].1)
}

fn submit(
    account: &mut AccountScreen,
    q: &Query,
    field: Id,
    intent: impl FnOnce(String) -> Intent,
) {
    let text = q.field_text(field).trim().to_string();
    if !text.is_empty() {
        account.intents.push(intent(text));
    }
}

fn signup(r: &Responses, q: &Query, account: &mut AccountScreen) {
    let pick = r.clicked(picture_button());
    let next = r.clicked(continue_button()) || r.activated(name_field());
    if !pick && !next {
        return;
    }
    let name: String = q
        .field_text(name_field())
        .trim()
        .chars()
        .take(NAME_MAX_CHARS)
        .collect();
    if next && name.is_empty() {
        return;
    }
    if account.session.is_none() {
        account.intents.push(Intent::Generate);
    }
    if pick {
        account.upload_error = None;
        account.intents.push(Intent::PickPicture);
    }
    if next {
        account.login.finishing = true;
        let profile = Profile {
            name,
            ..account.profile.clone()
        };
        account.set_profile(profile.clone());
        account.intents.push(Intent::SaveProfile(profile));
    }
}

pub fn build(t: &mut Tree, q: &Query, account: &AccountScreen) {
    let login = &account.login;
    if !login.open {
        return;
    }
    let tallest_dp = match login.step {
        Step::Welcome => WELCOME_TALLEST_DP,
        Step::Key => KEY_TALLEST_DP,
        Step::Remote => REMOTE_TALLEST_DP,
        Step::Signup => SIGNUP_TALLEST_DP,
    };
    let frame = dialog::Modal {
        id: login_dialog(),
        kind: dialog::Kind::Closable(login_close()),
        scroll: login_scroll(),
        panel: "dialog_auth_panel",
        sheet: "dialog_auth_panel",
        width_dp: DIALOG_WIDTH_DP,
        tallest_dp,
    };
    dialog::modal(t, frame, |t| match login.step {
        Step::Welcome => welcome(t, account),
        Step::Key => key(t, q, account),
        Step::Remote => remote(t, q, account),
        Step::Signup => profile(t, q, account),
    });
}

fn welcome(t: &mut Tree, account: &AccountScreen) {
    t.col().part("dialog_auth_welcome").align(Align::Center);
    t.row()
        .part("dialog_auth_logo")
        .align(Align::Center)
        .justify(Justify::Center)
        .named("dialog.logo");
    t.svg("dialog_auth_logo_icon", "logo");
    t.end();
    t.text("dialog_heading_text", "Welcome to zap.stream")
        .named("dialog.title");
    t.text(
        "dialog_auth_intro",
        "Watch, stream and get paid in sats. No email or password needed.",
    )
    .named("dialog.text.0");
    t.end();
    primary(t, create_account(), "Create an account", true);
    t.row()
        .part("dialog_auth_line")
        .align(Align::Center)
        .justify(Justify::Center);
    rule(t);
    t.text("dialog_auth_label", "Already on nostr?");
    rule(t);
    t.end();
    let android = account.login.android_available;
    let methods = [
        (
            "nostrich",
            "Nostr extension",
            "Use a signer app on this phone",
        ),
        ("login", "Private key", "Paste your nsec. Less secure."),
        (
            "login",
            "Remote signer",
            "Use a bunker URL or scan a QR code. Your key stays in the signer.",
        ),
    ];
    let order: &[usize] = if android { &[0, 1, 2] } else { &[2, 1] };
    t.col().part("dialog_auth_methods").align(Align::Stretch);
    for &i in order {
        let (icon, name, note) = methods[i];
        t.row()
            .part("dialog_auth_method")
            .id(method(i))
            .focusable()
            .align(Align::Center)
            .named(&format!("dialog.method.{i}"));
        t.row()
            .part("dialog_auth_method_badge")
            .align(Align::Center)
            .justify(Justify::Center)
            .named(&format!("dialog.method.icon.{i}"));
        t.svg("dialog_auth_method_icon", icon);
        t.end();
        t.col()
            .part("dialog_auth_method_words")
            .flex(1.0)
            .align(Align::Stretch);
        t.text("dialog_auth_method_name", name)
            .named(&format!("dialog.method.name.{i}"));
        t.text("dialog_auth_method_note", note)
            .named(&format!("dialog.method.note.{i}"));
        t.end();
        t.svg("dialog_auth_chevron", "chevron-right");
        t.end();
    }
    t.end();
    notice(t, account);
    if android {
        extension_footer(t);
    }
}

fn extension_footer(t: &mut Tree) {
    t.row()
        .part("dialog_auth_footer")
        .align(Align::Center)
        .justify(Justify::Center)
        .named("dialog.text.1");
    let link = |i: usize| extension_run(EXTENSIONS[i].0, i);
    let runs = [
        plain("Get an extension: "),
        link(0),
        plain(", "),
        link(1),
        plain(" or "),
        link(2),
    ];
    t.rich("dialog_auth_footer_text", &runs)
        .named("dialog.text.1.text");
    t.end();
}

fn plain(text: &str) -> Run<'_> {
    Run {
        text,
        part: None,
        id: None,
    }
}

fn extension_run(text: &str, i: usize) -> Run<'_> {
    Run {
        text,
        part: Some("dialog_auth_link"),
        id: Some(extension_link(i)),
    }
}

fn rule(t: &mut Tree) {
    t.stack().part("dialog_auth_rule").flex(1.0);
    t.end();
}

fn header(t: &mut Tree, step: Option<usize>) {
    t.row().part("dialog_auth_header").align(Align::Center);
    t.row()
        .part("dialog_auth_back")
        .id(login_back())
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center)
        .named("dialog.back");
    t.svg("dialog_auth_back_icon", "chevron-left");
    t.end();
    if let Some(done) = step {
        t.row()
            .part("dialog_auth_steps")
            .flex(1.0)
            .align(Align::Center);
        for i in 0..SIGNUP_STEPS {
            let part = if i <= done {
                "dialog_auth_step_done"
            } else {
                "dialog_auth_step"
            };
            t.stack()
                .part(part)
                .flex(1.0)
                .named(&format!("dialog.step.{i}"));
            t.end();
        }
        t.end();
    }
    t.end();
}

fn top(t: &mut Tree, step: Option<usize>, title: &str, note: &[Run<'_>], note_name: &str) {
    t.col().part("dialog_auth_top").align(Align::Stretch);
    header(t, step);
    t.col().part("dialog_auth_heading").align(Align::Stretch);
    t.text("dialog_heading_text", title).named("dialog.title");
    t.rich("dialog_auth_note", note).named(note_name);
    t.end();
    t.end();
}

fn input(t: &mut Tree, label: &str, id: Id, placeholder: &str, keyboard: KeyboardHint) {
    t.text("dialog_auth_label", label).named("dialog.label");
    t.col()
        .part("dialog_auth_input")
        .align(Align::Stretch)
        .named("dialog.input");
    t.field(id, placeholder)
        .part("dialog_auth_field")
        .surface_none()
        .keyboard(keyboard);
    t.end();
}

fn filled(q: &Query, field: Id) -> bool {
    !q.field_text(field).trim().is_empty()
}

fn primary(t: &mut Tree, id: Id, label: &str, enabled: bool) {
    let (part, text) = if enabled {
        ("dialog_auth_button", "dialog_primary_text")
    } else {
        ("dialog_auth_button_off", "dialog_auth_button_off_text")
    };
    t.row()
        .part(part)
        .id(id)
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center)
        .named("dialog.button");
    t.text(text, label).named("dialog.button.text");
    t.end();
}

fn notice(t: &mut Tree, account: &AccountScreen) {
    let upload = account.upload_error.as_deref();
    let shown = upload
        .filter(|_| account.login.step == Step::Signup)
        .unwrap_or(&account.notice);
    if !shown.is_empty() {
        t.text("dialog_auth_note", shown).named("dialog.notice");
    }
}

fn key(t: &mut Tree, q: &Query, account: &AccountScreen) {
    let advice = if account.login.android_available {
        [
            plain("Your key is stored in this browser. A "),
            extension_run("signer extension", 0),
            plain(" keeps it safer."),
        ]
    } else {
        [
            plain("Your key is stored in this browser. A "),
            plain("remote signer"),
            plain(" keeps it safer."),
        ]
    };
    top(t, None, "Log in with private key", &advice, "dialog.text");
    t.col().part("dialog_auth_entry").align(Align::Stretch);
    input(
        t,
        "Private key",
        nsec_field(),
        "nsec1...",
        KeyboardHint::Password,
    );
    t.end();
    notice(t, account);
    primary(t, sign_in_key(), "Log In", filled(q, nsec_field()));
}

fn remote(t: &mut Tree, q: &Query, account: &AccountScreen) {
    top(
        t,
        None,
        "Log in with a remote signer",
        &[plain("Approve the connection in your signer app (NIP-46).")],
        "dialog.text.0",
    );
    t.col().part("dialog_auth_form").align(Align::Stretch);
    input(
        t,
        "Bunker URL",
        bunker_field(),
        "bunker://...",
        KeyboardHint::Url,
    );
    notice(t, account);
    primary(t, connect(), "Connect", filled(q, bunker_field()));
    t.end();
    let Some(uri) = &account.login.qr else { return };
    t.col().part("dialog_auth_scan").align(Align::Center);
    t.text("dialog_auth_label", "Or scan this with your signer app")
        .named("dialog.text.1");
    t.qr("dialog_auth_qr", uri).named("dialog.qr");
    t.row()
        .part("dialog_auth_copy")
        .id(copy_link())
        .focusable()
        .align(Align::Center)
        .named("dialog.copy");
    t.text("dialog_auth_copy_text", &shortened(uri));
    let icon = if account.copied == Some(copy_link()) {
        "check"
    } else {
        "copy"
    };
    t.svg("dialog_auth_copy_icon", icon);
    t.end();
    t.end();
}

fn shortened(uri: &str) -> String {
    let count = uri.chars().count();
    if count <= LINK_HEAD + LINK_TAIL {
        return uri.to_string();
    }
    let head: String = uri.chars().take(LINK_HEAD).collect();
    let tail: String = uri.chars().skip(count - LINK_TAIL).collect();
    format!("{head}...{tail}")
}

fn profile(t: &mut Tree, q: &Query, account: &AccountScreen) {
    top(
        t,
        Some(0),
        "Set up your profile",
        &[plain(
            "This is how viewers will see you. You can change it later.",
        )],
        "dialog.text",
    );
    t.row().part("dialog_auth_profile").align(Align::Center);
    t.row()
        .part("dialog_auth_picture")
        .id(picture_button())
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center)
        .named("dialog.picture");
    if account.profile.picture.is_empty() {
        t.svg("dialog_auth_picture_icon", "camera-plus");
    } else {
        t.picture("dialog_auth_picture_image", Some(&account.profile.picture));
    }
    t.end();
    t.col()
        .part("dialog_auth_entry")
        .flex(1.0)
        .align(Align::Stretch);
    input(
        t,
        "Display name",
        name_field(),
        "Satoshi",
        KeyboardHint::Text,
    );
    t.end();
    t.end();
    notice(t, account);
    primary(t, continue_button(), "Continue", filled(q, name_field()));
}
