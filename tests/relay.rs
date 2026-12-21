use std::process::{Child, Command, Stdio};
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
use zap_glass::account::{Profile, Relays, follows_of, sign_follows, sign_profile};
use zap_glass::account_screen::AccountScreen;
use zap_glass::auth::Auth;
use zap_glass::config::{SETTINGS_LIST, parse_relays, validate};
use zap_glass::session::Controller;
use zap_glass::signer::{FakeSigner, Signer};
use zap_glass::vault::MemoryStore;

fn have(tool: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .stdout(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn loopback_only(urls: &[String]) {
    for u in urls {
        let parsed = url::Url::parse(u).unwrap();
        let host = parsed.host_str().unwrap();
        assert!(
            host == "127.0.0.1" || host == "localhost" || host == "[::1]" || host == "::1",
            "a test config holds a non loopback relay {u}"
        );
    }
}

struct LocalRelay {
    child: Child,
    url: String,
}

impl LocalRelay {
    fn start(offset: u16) -> LocalRelay {
        let port = 20100 + offset + (std::process::id() % 300) as u16;
        let url = format!("ws://127.0.0.1:{port}");
        let child = Command::new("nak")
            .args([
                "serve",
                "--hostname",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "-qq",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(Instant::now() < until, "local relay did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
        LocalRelay { child, url }
    }

    fn count(&self, kind: u16, author: &str) -> usize {
        let out = Command::new("nak")
            .args(["req", "-k", &kind.to_string(), "-a", author, &self.url])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.starts_with('{'))
            .count()
    }
}

impl Drop for LocalRelay {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_default_relays_are_public_so_every_test_must_override_them() {
    let default = SETTINGS_LIST
        .iter()
        .find(|s| s.key == "account.relays")
        .unwrap()
        .default;
    let list = parse_relays(default).unwrap();
    assert_eq!(list.len(), 3);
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
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let relay = LocalRelay::start(0);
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

        let writer = Relays::connect(&urls, wait).await.unwrap();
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
        assert_eq!(writer.publish(&first).await.unwrap(), 1);
        println!("kind 0 first id {}", first.id.to_hex());

        let reader = Relays::connect(&urls, wait).await.unwrap();
        let seen = reader.profile_event(&who).await.unwrap().unwrap();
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
        assert_eq!(writer.publish(&second).await.unwrap(), 1);
        println!("kind 0 second id {}", second.id.to_hex());
        let reread = reader.profile_event(&who).await.unwrap().unwrap();
        assert_eq!(reread.id, second.id);
        let p = Profile::from_event(&reread).unwrap();
        assert_eq!(
            (p.display_name.as_str(), p.about.as_str()),
            ("Second", "edited")
        );

        let friends = [Keys::generate().public_key(), Keys::generate().public_key()];
        let list = sign_follows(&signer, &friends).await.unwrap();
        assert_eq!(writer.publish(&list).await.unwrap(), 1);
        println!("kind 3 id {}", list.id.to_hex());
        let got = reader.follows_event(&who).await.unwrap().unwrap();
        assert_eq!(got.id, list.id);
        assert_eq!(follows_of(&got), friends.to_vec());

        writer.shutdown().await;
        reader.shutdown().await;

        let kind0 = relay.count(0, &author);
        let kind3 = relay.count(3, &author);
        println!("relay count via nak req: kind 0 = {kind0}, kind 3 = {kind3}");
        assert_eq!(kind0, 1, "a replaceable profile leaves one event");
        assert_eq!(kind3, 1);
    });
}

#[test]
fn the_qr_flow_logs_in_when_a_signer_connects_and_is_cancelled_on_leaving() {
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let relay = LocalRelay::start(400);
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
