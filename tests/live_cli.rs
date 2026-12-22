use std::io::Write;
use std::process::{Command, Stdio};

const API: &str = "http://127.0.0.1:18080";
const KEY: &str = "0000000000000000000000000000000000000000000000000000000000000009";

fn reachable() -> bool {
    std::net::TcpStream::connect_timeout(
        &"127.0.0.1:18080".parse().unwrap(),
        std::time::Duration::from_millis(300),
    )
    .is_ok()
}

fn live(home: &std::path::Path, args: &[&str]) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home)
        .arg("live")
        .args(args)
        .args(["--api", API, "--nsec-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(KEY.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

#[test]
#[ignore = "needs the local core: docker compose -f scripts/local-core/docker-compose.yaml up -d, then cargo test --test live_cli -- --ignored"]
fn set_then_read_back_against_a_local_core_hides_the_key_unless_shown() {
    assert!(reachable(), "the local core is not up on {API}");
    let home = tempfile::tempdir().unwrap();
    let title = format!("round-trip-{}", std::process::id());
    let (code, out) = live(
        home.path(),
        &["set", "--title", &title, "--tags", "rust,local", "--json"],
    );
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["details"]["title"], title);
    assert_eq!(v["endpoints"][0]["key"], "<hidden>");
    let (_, again) = live(home.path(), &["status", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&again).unwrap();
    assert_eq!(v["details"]["title"], title);
    let (_, shown) = live(home.path(), &["key", "--json", "--show"]);
    let v: serde_json::Value = serde_json::from_str(&shown).unwrap();
    let key = v["key"].as_str().unwrap().to_string();
    assert!(!key.is_empty() && key != "<hidden>");
    let (_, hidden) = live(home.path(), &["key"]);
    assert!(!hidden.contains(&key));
    let logs = home.path().join("data/logs");
    for f in std::fs::read_dir(logs).unwrap().flatten() {
        let text = std::fs::read_to_string(f.path()).unwrap();
        assert!(!text.contains(&key), "stream key in the log");
        assert!(!text.contains(KEY), "signing key in the log");
        assert!(text.contains("/api/v1/event"), "patch not logged");
    }
}

#[test]
fn live_help_lists_status_set_and_key_without_a_window() {
    let o = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .args(["live", "--help"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success());
    for w in ["status", "set", "key"] {
        assert!(out.contains(w), "{out}");
    }
}
