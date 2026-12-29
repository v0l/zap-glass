mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::{LocalRelay, need};
use nostr::nips::nip19::{Nip19Coordinate, ToBech32};

const KEY: &str = "0000000000000000000000000000000000000000000000000000000000000009";

fn run(home: &std::path::Path, args: &[&str], input: &str) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    let text = [o.stdout, o.stderr].concat();
    (
        o.status.success(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

#[test]
fn a_manual_stream_is_shown_raided_from_and_ended_over_a_relay() {
    need("nak");
    let relay = LocalRelay::start(None);
    let home = tempfile::tempdir().unwrap();
    let (ok, out) = run(
        home.path(),
        &["config", "set", "account.relays", &relay.url],
        "",
    );
    assert!(ok, "{out}");
    let published = Command::new("nak")
        .args(["event", "--sec", KEY, "-k", "30311"])
        .args(["-d", "mine", "-t", "status=live", "-t", "title=By hand"])
        .arg(&relay.url)
        .output()
        .unwrap();
    assert!(published.status.success());
    let live = |args: &[&str]| {
        let all = [&["live"], args, &["--nsec-stdin"]].concat();
        run(home.path(), &all, KEY)
    };

    let (ok, out) = live(&["stream"]);
    assert!(ok && out.contains("status: Live"), "{out}");
    assert!(out.contains("manual: true"), "{out}");

    let me = nostr::key::Keys::parse(KEY).unwrap().public_key();
    let other = nostr::nips::nip01::Coordinate::new(nostr::event::Kind::Custom(30311), me)
        .identifier("theirs");
    let target = Nip19Coordinate::new(other, []).to_bech32().unwrap();
    let (ok, out) = live(&["raid", &target, "--message", "over there"]);
    assert!(ok && out.contains("raid sent"), "{out}");
    assert_eq!(relay.count(1312, &me.to_hex()), 1);

    std::thread::sleep(std::time::Duration::from_secs(1));
    let (ok, out) = live(&["end"]);
    assert!(ok && out.contains("ended 30311:"), "{out}");
    let (_, out) = live(&["stream"]);
    assert!(out.contains("status: Ended"), "{out}");
    let (ok, out) = live(&["end"]);
    assert!(!ok && out.contains("no manual stream"), "{out}");
}
