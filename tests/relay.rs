use std::time::{Duration, Instant};

use nostr::key::{Keys, PublicKey};
use nostr::nips::nip46::{NostrConnectRequest, NostrConnectUri};
use nostr_connect::signer::{
    NostrConnectKeys, NostrConnectRemoteSigner, NostrConnectSignerActions,
};

struct ApproveAll;

impl NostrConnectSignerActions for ApproveAll {
    fn approve(&self, _: &PublicKey, _: &NostrConnectRequest) -> bool {
        true
    }
}
use zap_glass::account::{Profile, follows_of, newest_everywhere, sign_follows, sign_profile};
use zap_glass::account_screen::AccountScreen;
use zap_glass::auth::Auth;
use zap_glass::config::{SETTINGS_LIST, parse_relays, validate};
use zap_glass::session::Controller;
use zap_glass::signer::{FakeSigner, Signer};
use zap_glass::vault::MemoryStore;

mod common;

use common::LocalRelay;
use common::loopback_only;
use common::need;

#[test]
fn two_relays_started_side_by_side_get_their_own_ports() {
    need("nak");
    let a = LocalRelay::start(None);
    let b = LocalRelay::start(None);
    assert_ne!(a.url, b.url);
}

#[test]
fn a_relay_on_a_taken_port_is_not_mistaken_for_the_one_holding_it() {
    need("nak");
    let holder = LocalRelay::start(None);
    let port = url::Url::parse(&holder.url).unwrap().port().unwrap();
    assert!(LocalRelay::try_start(port, None).is_none());
}

#[test]
fn the_default_relays_are_public_so_every_test_must_override_them() {
    let default = SETTINGS_LIST
        .iter()
        .find(|s| s.key == "account.relays")
        .unwrap()
        .default;
    let list = parse_relays(default).unwrap();
    assert_eq!(list.len(), 7);
    let result = std::panic::catch_unwind(|| loopback_only(&list));
    assert!(result.is_err(), "the guard must reject the public defaults");
    loopback_only(&["ws://127.0.0.1:7777".to_string()]);
}

#[test]
fn the_relay_setting_rejects_garbage() {
    assert!(validate("account.relays", "").is_err());
    assert!(validate("account.relays", "not a url").is_err());
    assert!(validate("account.relays", "ws://127.0.0.1:1, wss://nos.lol").is_ok());
    assert!(validate("account.relay_timeout_secs", "0").is_err());
}

#[test]
fn profile_then_edit_then_follows_round_trip_through_a_local_relay() {
    need("nak");
    let relay = LocalRelay::start(None);
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let wait = Duration::from_secs(5);
    rt.block_on(async {
        let signer = FakeSigner::with_keys(Keys::generate());
        let who = signer.public_key().await.unwrap();
        let author = who.to_hex();

        let accepted = async |event: &nostr::event::Event| {
            let sent = zap_glass::chat_net::publish(&urls, event, wait).await;
            sent.unwrap().iter().filter(|p| p.ok).count()
        };
        let newest = async |kind| newest_everywhere(&who, kind, &urls, wait).await.unwrap();
        let first = sign_profile(
            &signer,
            &nostr::nips::nip01::Metadata::new(),
            &Profile {
                display_name: "First".into(),
                ..Profile::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(accepted(&first).await, 1);
        println!("kind 0 first id {}", first.id.to_hex());

        let seen = newest(nostr::event::Kind::Metadata).await.unwrap();
        assert_eq!(seen.id, first.id);
        assert_eq!(Profile::from_event(&seen).unwrap().display_name, "First");

        tokio::time::sleep(Duration::from_millis(1100)).await;
        let base = nostr::nips::nip01::Metadata::from_json(&seen.content).unwrap();
        let second = sign_profile(
            &signer,
            &base,
            &Profile {
                display_name: "Second".into(),
                about: "edited".into(),
                ..Profile::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(accepted(&second).await, 1);
        println!("kind 0 second id {}", second.id.to_hex());
        let reread = newest(nostr::event::Kind::Metadata).await.unwrap();
        assert_eq!(reread.id, second.id);
        let p = Profile::from_event(&reread).unwrap();
        assert_eq!(
            (p.display_name.as_str(), p.about.as_str()),
            ("Second", "edited")
        );

        let friends = [Keys::generate().public_key(), Keys::generate().public_key()];
        let list = sign_follows(&signer, &friends).await.unwrap();
        assert_eq!(accepted(&list).await, 1);
        println!("kind 3 id {}", list.id.to_hex());
        let got = newest(nostr::event::Kind::ContactList).await.unwrap();
        assert_eq!(got.id, list.id);
        assert_eq!(follows_of(&got), friends.to_vec());

        let kind0 = relay.count(0, &author);
        let kind3 = relay.count(3, &author);
        println!("relay count via nak req: kind 0 = {kind0}, kind 3 = {kind3}");
        assert_eq!(kind0, 1, "a replaceable profile leaves one event");
        assert_eq!(kind3, 1);
    });
}

#[test]
fn the_qr_flow_logs_in_when_a_signer_connects_and_is_cancelled_on_leaving() {
    need("nak");
    let relay = LocalRelay::start(None);
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let controller = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(20),
        Duration::from_secs(5),
        urls.clone(),
    )
    .unwrap();

    let cancelled = controller.start_qr().unwrap();
    assert!(cancelled.starts_with("nostrconnect://"));
    assert!(
        controller.cancel_qr(),
        "leaving the screen cancels a live flow"
    );
    assert!(!controller.cancel_qr());

    let uri = controller.start_qr().unwrap();
    let mut screen = AccountScreen::default();
    let parsed = NostrConnectUri::parse(&uri).unwrap();
    let user = Keys::generate();
    let remote =
        NostrConnectRemoteSigner::from_uri(parsed, NostrConnectKeys::new(user.clone(), user), None)
            .unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let serving = rt.spawn(async move { remote.serve(ApproveAll).await });
    let until = Instant::now() + Duration::from_secs(25);
    while screen.session.is_none() && Instant::now() < until {
        controller.pump(&mut screen);
        std::thread::sleep(Duration::from_millis(100));
    }
    serving.abort();
    let session = screen.session.expect("the QR flow should sign in");
    assert_eq!(session.method, "nip46");
    println!("qr login signed in with {}", session.method);
}
