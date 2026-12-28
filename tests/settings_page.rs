use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::account::Profile;
use zap_glass::account_screen::{
    Intent, SessionView, accent_dot, account_tab, copy_public, copy_secret, profile_field,
    save_profile, wallet_connect, wallet_field, wallet_remove,
};
use zap_glass::app::{App, scale_for};
use zap_glass::auth::Auth;
use zap_glass::clipboard::MemorySink;
use zap_glass::config::{ConfigStore, RedbStore};
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn controller(keys: Option<&Keys>) -> (Controller, Arc<MemorySink>) {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    if let Some(k) = keys {
        auth.login_local(k).unwrap();
    }
    let c = Controller::new(
        auth,
        Duration::from_secs(1),
        Duration::from_secs(1),
        vec!["ws://127.0.0.1:1".to_string()],
    )
    .unwrap();
    let sink = Arc::new(MemorySink::default());
    c.configure_live_with("http://127.0.0.1:1", Duration::from_secs(1), sink.clone());
    (c, sink)
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn settings(page: Page) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(1280.0, 1200.0, 1.0),
        page,
        Vec::new(),
        0,
    );
    app.account.session = Some(SessionView {
        method: "local".to_string(),
        npub: "npub1viewer".to_string(),
    });
    frames(&mut app, &[]);
    app
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

#[test]
fn a_picked_accent_colour_is_stored_and_recolours_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let store = Rc::new(RedbStore::open(&dir.path().join("s.redb")).unwrap());
    let mut app = settings(Page::Account);
    app.settings = Some(store.clone());
    tap(&mut app, accent_dot(3));
    assert_eq!(store.get("ui.accent").unwrap().as_deref(), Some("#7406e2"));
    let accent = app.ui.look.theme.accent;
    assert!((accent.b - 226.0 / 255.0).abs() < 0.01, "{accent:?}");
    let primary = app.ui.look.theme.color("primary").unwrap();
    assert!((primary.b - 226.0 / 255.0).abs() < 0.01, "{primary:?}");
}

#[test]
fn every_accent_colour_is_a_valid_setting_and_a_loadable_look() {
    for colour in zap_glass::theme::ACCENTS {
        zap_glass::config::validate("ui.accent", colour).unwrap();
        zap_glass::theme::accented_look(colour).unwrap();
    }
    assert!(zap_glass::config::validate("ui.accent", "#123456").is_err());
}

#[test]
fn the_tabs_switch_between_the_account_and_profile_pages() {
    let mut app = settings(Page::Account);
    tap(&mut app, account_tab(1));
    assert_eq!(app.page(), &Page::AccountProfile);
    assert!(app.ui.tree.find(save_profile()).is_some());
    tap(&mut app, account_tab(0));
    assert_eq!(app.page(), &Page::Account);
    assert!(app.ui.tree.find(copy_public()).is_some());
}

#[test]
fn saving_the_profile_sends_every_field_and_keeps_the_rest() {
    let mut app = settings(Page::Account);
    app.account.set_profile(Profile {
        name: "Ann".into(),
        display_name: "Annie".into(),
        about: "About\nme".into(),
        website: "https://example.invalid".into(),
        picture: "https://example.invalid/a.png".into(),
        nip05: "ann@example.invalid".into(),
        lud16: "ann@wallet.invalid".into(),
    });
    app.open(Page::AccountProfile);
    frames(&mut app, &[]);
    assert_eq!(
        app.ui.field_text(profile_field(2)),
        "https://example.invalid"
    );
    tap(&mut app, save_profile());
    let saved = app.account.intents.iter().find_map(|i| match i {
        Intent::SaveProfile(p) => Some(p.clone()),
        _ => None,
    });
    assert_eq!(saved.as_ref(), Some(&app.account.profile));
}

#[test]
fn a_login_without_a_local_key_shows_no_private_key_row() {
    let mut app = settings(Page::Account);
    assert!(app.ui.tree.find(copy_secret()).is_some());
    app.account.session = Some(SessionView {
        method: "nip46".to_string(),
        npub: "npub1viewer".to_string(),
    });
    frames(&mut app, &[]);
    assert!(app.ui.tree.find(copy_secret()).is_none());
}

#[test]
fn copying_the_private_key_reaches_only_the_clipboard() {
    let keys = Keys::generate();
    let nsec = keys.secret_key().to_bech32().unwrap();
    let cap = Capture::default();
    let writer = cap.clone();
    let sub = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let (c, sink) = controller(Some(&keys));
    let mut app = settings(Page::Account);
    tracing::subscriber::with_default(sub, || {
        app.account.intents.push(Intent::CopySecret);
        c.pump(&mut app.account);
    });
    assert_eq!(sink.last.lock().unwrap().as_deref(), Some(nsec.as_str()));
    assert_eq!(app.account.copied, Some(copy_secret()));
    assert!(!app.account.notice.contains(&nsec));
    let log = String::from_utf8(cap.0.lock().unwrap().clone()).unwrap();
    assert!(!log.contains(&nsec));
}

#[test]
fn copying_a_private_key_that_is_not_here_sets_nothing() {
    let (c, sink) = controller(None);
    let mut app = settings(Page::Account);
    app.account.intents.push(Intent::CopySecret);
    c.pump(&mut app.account);
    assert!(sink.last.lock().unwrap().is_none());
    assert!(app.account.notice.contains("no private key"));
}

#[test]
fn a_wallet_is_connected_and_removed_from_the_wallet_panel() {
    let (c, _) = controller(None);
    let mut app = settings(Page::Account);
    let uri = format!(
        "nostr+walletconnect://{}?relay=ws%3A%2F%2F127.0.0.1%3A1&secret={}",
        Keys::generate().public_key().to_hex(),
        Keys::generate().secret_key().to_secret_hex()
    );
    app.ui.field_mut(wallet_field()).set_text(&uri);
    frames(&mut app, &[]);
    tap(&mut app, wallet_connect());
    c.pump(&mut app.account);
    assert!(c.has_wallet(), "{}", app.account.notice);
    c.pump(&mut app.account);
    assert!(app.account.wallet);
    frames(&mut app, &[]);
    tap(&mut app, wallet_remove());
    c.pump(&mut app.account);
    c.pump(&mut app.account);
    assert!(!c.has_wallet() && !app.account.wallet);
}
