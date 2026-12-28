mod common;

use std::time::{Duration, Instant};

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::auth::Auth;
use zap_glass::login_screen::{self, Step};
use zap_glass::screen::{Page, login_button};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn home(w: f32, h: f32) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        Page::Home,
        Vec::new(),
        0,
    );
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

fn shown(app: &App, id: Id) -> bool {
    app.ui.tree.find(id).is_some()
}

#[test]
fn the_login_button_opens_the_dialog_over_the_page_and_the_steps_go_back_and_close() {
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        let mut app = home(w, h);
        assert!(!shown(&app, login_screen::login_dialog()));
        tap(&mut app, login_button());
        assert!(shown(&app, login_screen::login_dialog()), "{w}");
        assert_eq!(app.page(), &Page::Home);
        for (open, field) in [
            (login_screen::method(1), login_screen::nsec_field()),
            (login_screen::method(2), login_screen::bunker_field()),
            (login_screen::create_account(), login_screen::name_field()),
        ] {
            tap(&mut app, open);
            assert!(shown(&app, field), "{w}");
            tap(&mut app, login_screen::login_back());
            assert!(shown(&app, login_screen::create_account()), "{w}");
        }
        tap(&mut app, login_screen::login_close());
        assert!(!shown(&app, login_screen::login_dialog()), "{w}");
        assert_eq!(app.page(), &Page::Home);
    }
}

#[test]
fn the_desktop_welcome_offers_no_browser_extension_and_puts_the_remote_signer_first() {
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        for android in [false, true] {
            let mut app = home(w, h);
            app.account.login.android_available = android;
            tap(&mut app, login_button());
            let y = |i| {
                app.ui
                    .tree
                    .find(login_screen::method(i))
                    .map(|n| app.ui.tree.nodes[n as usize].rect.y)
            };
            let (signer, key, remote) = (y(0), y(1), y(2));
            assert_eq!(signer.is_some(), android, "{w}");
            let link = login_screen::extension_link(0);
            assert_eq!(
                app.ui.responses.iter().any(|r| r.id == link),
                android,
                "{w}"
            );
            assert_eq!(remote < key, !android, "{w}");
            tap(&mut app, login_screen::method(1));
            assert_eq!(
                app.ui.responses.iter().any(|r| r.id == link),
                android,
                "{w} key step"
            );
        }
    }
}

#[test]
fn only_the_welcome_subtitle_is_centred() {
    use glass_bench::TextAlign;
    use glass_bench::render::Item;
    use zap_glass::app::StillView;
    for (w, h) in [
        (390.0, 844.0),
        (412.0, 900.0),
        (1280.0, 800.0),
        (1920.0, 1080.0),
    ] {
        for (view, starts, want) in [
            (StillView::Login, "Watch, stream", TextAlign::Center),
            (StillView::LoginRemote, "Approve the", TextAlign::Left),
            (StillView::Signup, "This is how", TextAlign::Left),
        ] {
            let mut app = home(w, h);
            app.show(view);
            frames(&mut app, &[]);
            let painted = app.paint(w, h, None);
            let aligns: Vec<_> = painted
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Text(t) if t.text.starts_with(starts) => Some(t.style.align),
                    _ => None,
                })
                .collect();
            assert_eq!(aligns, [want], "{view:?} at {w}");
        }
    }
}

#[test]
fn a_typed_key_is_forgotten_when_the_dialog_closes() {
    let mut app = home(1280.0, 800.0);
    tap(&mut app, login_button());
    tap(&mut app, login_screen::method(1));
    app.ui
        .field_mut(login_screen::nsec_field())
        .set_text("not-a-key");
    frames(&mut app, &[]);
    tap(&mut app, login_screen::login_close());
    assert_eq!(app.ui.field_text(login_screen::nsec_field()), "");
}

fn signed_in_within(app: &mut App, limit: Duration, done: impl Fn(&App) -> bool) -> bool {
    let until = Instant::now() + limit;
    while !done(app) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
        frames(app, &[]);
    }
    done(app)
}

fn with_controller(relay: &str) -> App {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let c = Controller::new(
        auth,
        Duration::from_secs(5),
        Duration::from_secs(5),
        vec![relay.to_string()],
    )
    .unwrap();
    let mut app = home(1280.0, 800.0);
    app.attach(c);
    frames(&mut app, &[]);
    app
}

#[test]
fn a_private_key_signs_in_and_closes_the_dialog() {
    let mut app = with_controller("ws://127.0.0.1:1");
    tap(&mut app, login_button());
    tap(&mut app, login_screen::method(1));
    let secret = {
        use nostr::nips::nip19::ToBech32;
        nostr::key::Keys::generate()
            .secret_key()
            .to_bech32()
            .unwrap()
    };
    app.ui
        .field_mut(login_screen::nsec_field())
        .set_text(&secret);
    frames(&mut app, &[]);
    tap(&mut app, login_screen::sign_in_key());
    assert!(signed_in_within(&mut app, Duration::from_secs(5), |a| {
        a.account.session.is_some()
    }));
    frames(&mut app, &[]);
    assert!(!shown(&app, login_screen::login_dialog()));
}

#[test]
fn creating_an_account_stays_open_until_the_profile_is_published() {
    let relay = common::LocalRelay::start_with(92, None);
    let mut app = with_controller(&relay.url);
    tap(&mut app, login_button());
    tap(&mut app, login_screen::create_account());
    app.ui
        .field_mut(login_screen::name_field())
        .set_text("Satoshi");
    frames(&mut app, &[]);
    tap(&mut app, login_screen::continue_button());
    assert!(signed_in_within(&mut app, Duration::from_secs(20), |a| {
        !a.account.login.open
    }));
    assert!(app.account.session.is_some());
    assert_eq!(app.account.profile.name, "Satoshi");
    assert!(
        app.account.notice.starts_with("Published"),
        "{}",
        app.account.notice
    );
    assert_eq!(app.account.login.step, Step::Signup);
}

#[test]
fn a_profile_that_cannot_be_published_keeps_sign_up_open_with_the_reason() {
    let mut app = with_controller("ws://127.0.0.1:1");
    tap(&mut app, login_button());
    tap(&mut app, login_screen::create_account());
    app.ui
        .field_mut(login_screen::name_field())
        .set_text("Satoshi");
    frames(&mut app, &[]);
    tap(&mut app, login_screen::continue_button());
    assert!(signed_in_within(&mut app, Duration::from_secs(20), |a| {
        !a.account.notice.is_empty()
    }));
    assert!(app.account.login.open);
}
