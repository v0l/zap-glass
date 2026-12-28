mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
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

fn until(app: &mut App, done: impl Fn(&App) -> bool) {
    let started = Instant::now();
    while !done(app) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "step {:?}, notice {:?}",
            app.account.login.step,
            app.account.notice
        );
        std::thread::sleep(Duration::from_millis(20));
        frames(app, &[]);
    }
}

fn json_server(body: impl Fn(&str) -> String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let body = body(&base);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = [0; 4096];
            let _ = stream.read(&mut buf);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    base
}

fn lnurl_server() -> String {
    let base = json_server(|base| {
        format!(
            r#"{{"tag":"payRequest","callback":"{base}/pay","minSendable":1000,"maxSendable":100000,"metadata":"[[\"text/plain\",\"x\"]]"}}"#
        )
    });
    format!("{base}/.well-known/lnurlp/me")
}

fn at_wallet_step(relay: &str, w: f32, h: f32) -> App {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let c = Controller::new(
        auth,
        Duration::from_secs(5),
        Duration::from_secs(5),
        vec![relay.to_string()],
    )
    .unwrap();
    let api = json_server(|_| {
        r#"{"endpoints":[],"balance":2100,"tos":{"accepted":true,"link":"https://zap.stream/tos"},"forwards":[],"details":null,"has_nwc":false}"#
            .to_string()
    });
    c.configure_live(&api, Duration::from_secs(5));
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        Page::Home,
        Vec::new(),
        0,
    );
    frames(&mut app, &[]);
    app.attach(c);
    tap(&mut app, login_button());
    tap(&mut app, login_screen::create_account());
    app.ui
        .field_mut(login_screen::name_field())
        .set_text("Satoshi");
    frames(&mut app, &[]);
    tap(&mut app, login_screen::continue_button());
    until(&mut app, |a| {
        !a.ui.field_text(login_screen::address_field()).is_empty()
    });
    assert_eq!(app.account.login.step, Step::Wallet);
    until(&mut app, |a| a.account.login.free_sats == 2100);
    frames(&mut app, &[]);
    app
}

#[test]
fn sign_up_offers_an_address_publishes_it_and_finishes_only_once_the_key_is_saved() {
    let relay = common::LocalRelay::start_with(93, None);
    let address = lnurl_server();
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        let mut app = at_wallet_step(&relay.url, w, h);
        let offered = app.ui.field_text(login_screen::address_field()).to_string();
        let (key, host) = offered.split_once('@').unwrap();
        assert_eq!((key.len(), host), (64, "zap.stream"));

        tap(&mut app, login_screen::login_back());
        assert_eq!(app.account.login.step, Step::Signup);
        assert_eq!(app.ui.field_text(login_screen::name_field()), "Satoshi");
        tap(&mut app, login_screen::continue_button());
        assert_eq!(app.ui.field_text(login_screen::address_field()), offered);

        app.ui
            .field_mut(login_screen::address_field())
            .set_text(&address);
        frames(&mut app, &[]);
        tap(&mut app, login_screen::continue_button());
        until(&mut app, |a| a.account.login.step == Step::SaveKey);
        frames(&mut app, &[]);
        assert_eq!(app.account.profile.lud16, address);
        assert_eq!(app.account.profile.name, "Satoshi");
        assert!(app.ui.tree.find(login_screen::login_back()).is_none());
        let hint = app.account.login.key_hint.clone().unwrap();
        assert_eq!(hint.len(), 31);
        assert!(hint.starts_with("nsec1") && hint.contains("..."));

        tap(&mut app, login_screen::finish_button());
        assert!(app.account.login.open);
        tap(&mut app, login_screen::key_saved_box());
        tap(&mut app, login_screen::finish_button());
        assert!(!app.account.login.open, "{w}");
        assert!(app.account.session.is_some());
    }
}

#[test]
fn a_lightning_address_that_does_not_resolve_stays_on_the_wallet_step() {
    let mut app = at_wallet_step("ws://127.0.0.1:1", 1280.0, 800.0);
    app.ui
        .field_mut(login_screen::address_field())
        .set_text("not an address");
    frames(&mut app, &[]);
    tap(&mut app, login_screen::continue_button());
    until(&mut app, |a| !a.account.notice.is_empty());
    assert_eq!(
        app.account.notice,
        "Hmm, your lightning address looks wrong"
    );
    assert_eq!(app.account.login.step, Step::Wallet);
}

#[test]
fn a_profile_that_cannot_be_published_keeps_sign_up_open_with_the_reason() {
    let mut app = at_wallet_step("ws://127.0.0.1:1", 1280.0, 800.0);
    app.ui
        .field_mut(login_screen::address_field())
        .set_text(&lnurl_server());
    frames(&mut app, &[]);
    tap(&mut app, login_screen::continue_button());
    until(&mut app, |a| !a.account.notice.is_empty());
    assert_eq!(app.account.login.step, Step::Wallet);
    assert!(app.account.login.open);
}

#[test]
fn the_remote_signer_link_names_the_app() {
    let (uri, _) = Auth::client_flow(&["ws://127.0.0.1:7777".to_string()]).unwrap();
    let link = Auth::client_link(&uri);
    assert!(link.starts_with("nostrconnect://"), "{link}");
    assert!(link.ends_with("&name=zap.stream"), "{link}");
    assert!(nostr::nips::nip46::NostrConnectUri::parse(&link).is_ok());
}
