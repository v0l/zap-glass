use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::account::{Profile, follows_of, sign_follows, sign_profile};
use zap_glass::auth::{Auth, parse_secret_key};
use zap_glass::signer::{FakeSigner, LocalSigner, Signer};
use zap_glass::vault::{MemoryStore, SecretStore};

fn canary() -> (Keys, String, String) {
    let keys = Keys::generate();
    let nsec = keys.secret_key().to_bech32().unwrap();
    let hex = keys.secret_key().to_secret_hex();
    (keys, nsec, hex)
}

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Capture;
    fn make_writer(&'a self) -> Capture {
        self.clone()
    }
}

#[test]
fn the_fake_signer_records_every_call_and_signs_like_a_key() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let fake = FakeSigner::new();
        let me = fake.public_key().await.unwrap();
        let unsigned = EventBuilder::new(Kind::TextNote, "hi").finalize_unsigned(me);
        let event = fake.sign_event(unsigned).await.unwrap();
        event.verify().unwrap();
        assert_eq!(event.pubkey, me);
        let peer = Keys::generate().public_key();
        let sealed = fake.nip44_encrypt(&peer, "secret words").await.unwrap();
        assert_ne!(sealed, "secret words");
        let header = fake
            .nip98_header("https://api.example.com/api/v1/account", "GET")
            .await
            .unwrap();
        assert!(header.starts_with("Nostr "));
        let ops: Vec<_> = fake.calls().iter().map(|c| c.op).collect();
        assert!(ops.contains(&"sign_event") && ops.contains(&"nip44_encrypt"));
    });
}

#[test]
fn nip44_round_trips_between_two_signers() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let a = LocalSigner::new(Keys::generate());
        let b = LocalSigner::new(Keys::generate());
        let sealed = a
            .nip44_encrypt(&b.public_key().await.unwrap(), "hello")
            .await
            .unwrap();
        let opened = b
            .nip44_decrypt(&a.public_key().await.unwrap(), &sealed)
            .await
            .unwrap();
        assert_eq!(opened, "hello");
    });
}

#[test]
fn the_nip98_header_carries_a_signed_event_for_the_url_and_method() {
    use base64::Engine;
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let s = LocalSigner::new(Keys::generate());
        let h = s
            .nip98_header("https://api.example.com/x", "POST")
            .await
            .unwrap();
        let body = h.strip_prefix("Nostr ").unwrap();
        let json = base64::engine::general_purpose::STANDARD
            .decode(body)
            .unwrap();
        let ev = nostr::event::Event::from_json(String::from_utf8(json).unwrap()).unwrap();
        ev.verify().unwrap();
        assert_eq!(ev.kind, Kind::HttpAuth);
        let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.as_slice().to_vec()).collect();
        assert!(
            tags.iter()
                .any(|t| t[0] == "u" && t[1] == "https://api.example.com/x")
        );
        assert!(tags.iter().any(|t| t[0] == "method" && t[1] == "POST"));
    });
}

#[test]
fn profile_and_follows_events_round_trip_through_the_trait() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let fake = FakeSigner::new();
        let base = nostr::nips::nip01::Metadata::new().about("kept");
        let profile = Profile {
            display_name: "Zed".into(),
            ..Profile::default()
        };
        let ev = sign_profile(&fake, &base, &profile).await.unwrap();
        assert_eq!(ev.kind, Kind::Metadata);
        let back = Profile::from_event(&ev).unwrap();
        assert_eq!(back.display_name, "Zed");
        let friend = Keys::generate().public_key();
        let list = sign_follows(&fake, &[friend]).await.unwrap();
        assert_eq!(follows_of(&list), vec![friend]);
    });
}

#[test]
fn the_vault_holds_the_key_and_logout_removes_it() {
    let (keys, nsec, _) = canary();
    let auth = Auth::new(Box::new(MemoryStore::default()));
    assert!(!auth.status().unwrap().signed_in);
    auth.login_local(&parse_secret_key(&nsec).unwrap()).unwrap();
    let s = auth.status().unwrap();
    assert!(s.signed_in);
    assert_eq!(s.method.as_deref(), Some("local"));
    assert!(auth.local_signer().unwrap().is_some());
    assert!(auth.logout().unwrap());
    assert!(!auth.status().unwrap().signed_in);
    assert!(auth.local_signer().unwrap().is_none());
    let _ = keys;
}

fn global_capture() -> Capture {
    static CAPTURE: std::sync::OnceLock<Capture> = std::sync::OnceLock::new();
    CAPTURE
        .get_or_init(|| {
            let capture = Capture::default();
            let subscriber = tracing_subscriber::fmt()
                .with_writer(capture.clone())
                .with_max_level(tracing::Level::TRACE)
                .finish();
            tracing::subscriber::set_global_default(subscriber).unwrap();
            capture
        })
        .clone()
}

#[test]
fn a_secret_key_appears_in_no_log_status_debug_or_panic() {
    let (keys, nsec, hex) = canary();
    let capture = global_capture();
    let mut seen = String::new();
    {
        let auth = Auth::new(Box::new(MemoryStore::default()));
        auth.login_local(&parse_secret_key(&nsec).unwrap()).unwrap();
        let s = auth.status().unwrap();
        seen.push_str(&serde_json::to_string(&s).unwrap());
        seen.push_str(&zap_glass::auth::render_status(&s));
        seen.push_str(&format!("{s:?}"));
        seen.push_str(&format!("{:?}", auth.local_signer().unwrap().unwrap()));
        let err = parse_secret_key(&format!("{nsec}x")).unwrap_err();
        seen.push_str(&format!("{err:#}"));
        let result = std::panic::catch_unwind(|| {
            let e = parse_secret_key("nsec1notakey").unwrap_err();
            panic!("{e:#}");
        });
        let payload = result.unwrap_err();
        seen.push_str(
            payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .unwrap_or(""),
        );
        auth.logout().unwrap();
    }
    let logged = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(
        logged.contains("signed in"),
        "the log must show the login ran"
    );
    for bad in [&nsec, &hex] {
        assert!(!logged.contains(bad.as_str()), "secret in log");
        assert!(!seen.contains(bad.as_str()), "secret in output");
    }
    let _ = keys;
}

fn cli(home: &std::path::Path, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_zap-glass"));
    cmd.arg("--home")
        .arg(home)
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    if let Some(s) = stdin {
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(s.as_bytes())
            .unwrap();
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn have(tool: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .stdout(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn private_keyring_available() -> bool {
    have("dbus-run-session") && have("gnome-keyring-daemon")
}

#[test]
fn the_secret_never_reaches_cli_output_config_or_files() {
    let (_, nsec, hex) = canary();
    let home = tempfile::tempdir().unwrap();
    let mut seen = String::new();
    let (code, out, err) = cli(
        home.path(),
        &["auth", "login", "--nsec-stdin"],
        Some(&format!("{nsec}x\n")),
    );
    assert_ne!(code, 0);
    seen.push_str(&out);
    seen.push_str(&err);
    for args in [
        vec!["auth", "status"],
        vec!["auth", "status", "--json"],
        vec!["config", "export"],
        vec!["config", "list"],
        vec!["log", "-n", "200"],
    ] {
        let (_, o, e) = cli(home.path(), &args, None);
        seen.push_str(&o);
        seen.push_str(&e);
    }
    let (_, o, e) = cli(home.path(), &["auth", "login", "--nsec-stdin"], Some(&nsec));
    seen.push_str(&o);
    seen.push_str(&e);
    for bad in [&nsec, &hex] {
        assert!(!seen.contains(bad.as_str()));
    }
    for entry in walk(home.path()) {
        let bytes = std::fs::read(&entry).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains(&nsec) && !text.contains(&hex),
            "secret in {}",
            entry.display()
        );
    }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn login_status_logout_through_a_private_secret_service() {
    if !private_keyring_available() {
        eprintln!("skipped: dbus-run-session or gnome-keyring-daemon missing");
        return;
    }
    let (_, nsec, hex) = canary();
    let home = tempfile::tempdir().unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/private-keyring.sh");
    let flow = format!(
        "set -e; B={bin}; H={home}; \
         $B --home $H auth status --json; \
         printf %s {nsec} | $B --home $H auth login --nsec-stdin --json; \
         $B --home $H auth status; \
         $B --home $H auth logout --json; \
         $B --home $H auth status --json",
        bin = env!("CARGO_BIN_EXE_zap-glass"),
        home = home.path().display(),
        nsec = nsec,
    );
    let out = Command::new(script)
        .args(["bash", "-c", &flow])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{stdout}\n{stderr}");
    println!("{stdout}");
    assert!(stdout.contains("\"signed_in\": true"));
    assert!(stdout.contains("signed in with local"));
    assert!(stdout.contains("was_signed_in"));
    assert!(stdout.matches("\"signed_in\": false").count() >= 2);
    for bad in [&nsec, &hex] {
        assert!(!stdout.contains(bad.as_str()) && !stderr.contains(bad.as_str()));
    }
}

#[test]
fn nip46_login_against_a_local_nak_bunker_signs_an_event() {
    if !have("nak") {
        eprintln!("skipped: nak is not installed");
        return;
    }
    let port = 19500 + (std::process::id() % 400) as u16;
    let relay_url = format!("ws://127.0.0.1:{port}");
    let mut relay = Command::new("nak")
        .args([
            "serve",
            "--hostname",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let signer_keys = Keys::generate();
    let user_hex = signer_keys.secret_key().to_secret_hex();
    let mut bunker = Command::new("sh")
        .args([
            "-c",
            &format!("exec nak bunker --sec {user_hex} -s zapglasstest {relay_url} 2>&1"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = bunker.stdout.take().unwrap();
    let uri = read_bunker_uri(stdout);
    eprintln!("bunker uri: {uri}");
    std::thread::sleep(Duration::from_secs(2));
    let result = std::panic::catch_unwind(|| {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let auth = Auth::new(Box::new(MemoryStore::default()));
            let public = auth
                .login_bunker(&uri, Duration::from_secs(20))
                .await
                .unwrap();
            assert_eq!(public, signer_keys.public_key());
            assert_eq!(auth.status().unwrap().method.as_deref(), Some("nip46"));
            let remote = auth
                .remote_signer(Duration::from_secs(20))
                .unwrap()
                .unwrap();
            let unsigned =
                EventBuilder::new(Kind::TextNote, "signed by a bunker").finalize_unsigned(public);
            let event = remote.sign_event(unsigned).await.unwrap();
            event.verify().unwrap();
            assert_eq!(event.pubkey, signer_keys.public_key());
            println!("NIP-46 signed event id: {}", event.id.to_hex());
        });
    });
    let _ = bunker.kill();
    let _ = relay.kill();
    let _ = bunker.wait();
    let _ = relay.wait();
    result.unwrap();
}

fn read_bunker_uri(stdout: std::process::ChildStdout) -> String {
    use std::io::{BufRead, BufReader};
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(i) = line.find("bunker://") {
                let _ = tx.send(line[i..].split_whitespace().next().unwrap().to_string());
            }
        }
    });
    rx.recv().expect("nak bunker printed no bunker URI")
}

#[test]
fn auth_sign_signs_with_the_stored_local_key_and_fails_when_signed_out() {
    let (_, nsec, _) = canary();
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let mut out = Vec::new();
    let sign = zap_glass::cli::AuthCommand::Sign {
        kind: 1,
        content: "hello".to_string(),
    };
    let timeout = std::time::Duration::from_secs(1);
    let err = zap_glass::cli::run_auth(&sign, &auth, timeout, &mut std::io::empty(), &mut out);
    assert!(err.is_err());
    auth.login_local(&parse_secret_key(&nsec).unwrap()).unwrap();
    zap_glass::cli::run_auth(&sign, &auth, timeout, &mut std::io::empty(), &mut out).unwrap();
    let event: nostr::event::Event = serde_json::from_slice(&out).unwrap();
    event.verify().unwrap();
    assert_eq!(event.content, "hello");
    assert!(!String::from_utf8(out).unwrap().contains(&nsec));
}

#[test]
fn the_vault_trait_object_is_usable_from_a_boxed_store() {
    let s: Box<dyn SecretStore> = Box::new(MemoryStore::default());
    s.set("a", "b").unwrap();
    assert_eq!(s.get("a").unwrap().as_deref(), Some("b"));
}

struct RecordingBridge {
    keys: Keys,
    seen: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl zap_glass::signer::IntentBridge for RecordingBridge {
    async fn call(
        &self,
        request: zap_glass::signer::Nip55Request,
        payload: &str,
        _peer: Option<&nostr::key::PublicKey>,
        _user: Option<&nostr::key::PublicKey>,
    ) -> anyhow::Result<String> {
        use zap_glass::signer::Nip55Request::*;
        match request {
            GetPublicKey => Ok(self.keys.public_key().to_hex()),
            SignEvent => {
                self.seen.lock().unwrap().push(payload.to_string());
                let unsigned = nostr::event::UnsignedEvent::from_json(payload)?;
                Ok(LocalSigner::new(self.keys.clone())
                    .sign_event(unsigned)
                    .await?
                    .as_json())
            }
            _ => anyhow::bail!("unused"),
        }
    }
}

#[test]
fn the_nip55_sign_request_carries_the_event_id() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let keys = Keys::generate();
        let bridge = RecordingBridge {
            keys: keys.clone(),
            seen: seen.clone(),
        };
        let signer = zap_glass::signer::Nip55Signer::connect(bridge)
            .await
            .unwrap();
        let unsigned = EventBuilder::new(Kind::TextNote, "hi").finalize_unsigned(keys.public_key());
        let event = signer.sign_event(unsigned).await.unwrap();
        event.verify().unwrap();
        let sent: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        assert!(sent["id"].as_str().is_some_and(|i| i.len() == 64));
    });
}
