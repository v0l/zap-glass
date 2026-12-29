mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use serde_json::{Value, json};
use zap_glass::app::{App, scale_for};
use zap_glass::auth::Auth;
use zap_glass::dashboard_editor as editor;
use zap_glass::live_dashboard::{edit_info, own_host};
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

type Seen = Arc<Mutex<Vec<(String, String)>>>;

fn answer(mut stream: TcpStream, seen: &Seen) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim().split_once(": ") else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let mut words = first.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    let request = format!("{method} {path}");
    seen.lock()
        .ok()?
        .push((request, String::from_utf8_lossy(&body).into_owned()));
    let reply = if path.starts_with("/api/v1/account") {
        json!({
            "endpoints": [], "balance": 0, "forwards": [], "has_nwc": false,
            "tos": {"accepted": true, "link": ""},
            "details": {"title": "Provider title", "summary": "long ".repeat(100), "tags": ["a", "igdb:7"]}
        })
    } else if path.starts_with("/api/v1/keys") {
        json!([])
    } else if path.starts_with("/api/v1/games/search") {
        json!([{"id": "igdb:7", "name": "Found Game"}])
    } else if path.starts_with("/api/v1/games/") {
        json!({"id": "igdb:7", "name": "Found Game"})
    } else {
        json!({})
    };
    let text = reply.to_string();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
    .ok()
}

fn core() -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let held = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let held = held.clone();
            std::thread::spawn(move || answer(stream.unwrap(), &held));
        }
    });
    (base, seen)
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

#[track_caller]
fn tap(app: &mut App, id: Id) {
    let at = app.ui.tree.find(id).expect("control shown") as usize;
    let (x, y) = app.ui.tree.nodes[at].rect.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let started = Instant::now();
    while !done(app) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{what}: {:?} {}",
            app.live.editor,
            app.live.notice
        );
        std::thread::sleep(Duration::from_millis(20));
        frames(app, &[]);
    }
}

fn typed(app: &mut App, id: Id, text: &str) {
    app.ui.field_mut(id).set_text(text);
    frames(app, &[]);
}

fn shown(app: &App, id: Id) -> bool {
    app.ui.tree.find(id).is_some()
}

struct Walk {
    app: App,
    relay: common::LocalRelay,
    seen: Seen,
    author: String,
}

fn walk() -> Walk {
    common::need("nak");
    let relay = common::LocalRelay::start(None);
    let (api, seen) = core();
    let keys = Keys::generate();
    let auth = Auth::new(Box::new(MemoryStore::default()));
    auth.login_local(&keys).unwrap();
    let c = Controller::new(
        auth,
        Duration::from_secs(10),
        Duration::from_secs(5),
        vec![relay.url.clone()],
    )
    .unwrap();
    c.configure_live(&api, Duration::from_secs(5));
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(1280.0, 2400.0, 1.0),
        Page::Live,
        Vec::new(),
        0,
    );
    app.attach(c);
    until(&mut app, "account", |a| a.live.account.is_some());
    Walk {
        app,
        relay,
        seen,
        author: keys.public_key().to_hex(),
    }
}

fn cli(home: &std::path::Path, relay: &str, args: &[&str]) -> (i32, String) {
    let key = "0000000000000000000000000000000000000000000000000000000000000009";
    let mut child = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home)
        .arg("live")
        .args(args)
        .args(["--relay", relay, "--nsec-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(key.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    let code = o.status.code().unwrap();
    let out = if code == 0 { o.stdout } else { o.stderr };
    (code, String::from_utf8_lossy(&out).into_owned())
}

#[test]
fn the_cli_publishes_edits_and_lists_goals_without_a_window() {
    common::need("nak");
    let relay = common::LocalRelay::start(None);
    let home = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| cli(home.path(), &relay.url, args);
    let base = [
        "publish",
        "--title",
        "From the CLI",
        "--stream",
        "https://x/a.m3u8",
        "--json",
    ];
    let (code, out) = run(&[&base[..], &["--dry-run"]].concat());
    assert_eq!(code, 0, "{out}");
    let dry: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(dry["id"], Value::Null);

    let goal = ["--goal-name", "Mic", "--goal-amount", "21"];
    let (code, out) = run(&[&base[..], &goal].concat());
    assert_eq!(code, 0, "{out}");
    let made: Value = serde_json::from_str(&out).unwrap();
    let tag = |v: &Value, k: &str| {
        v["tags"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t[0] == k)
            .map(|t| t[1].as_str().unwrap().to_string())
    };
    let d = tag(&made, "d").unwrap();
    let (code, out) = run(&["goals", "--json"]);
    assert_eq!(code, 0, "{out}");
    let goals: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(goals[0]["name"], "Mic");
    assert_eq!(tag(&made, "goal").as_deref(), goals[0]["id"].as_str());

    std::thread::sleep(Duration::from_millis(1100));
    let (code, out) = run(&["publish", "--edit", &d, "--status", "ended", "--json"]);
    assert_eq!(code, 0, "{out}");
    let ended: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(tag(&ended, "d"), Some(d));
    assert_eq!(tag(&ended, "title").as_deref(), Some("From the CLI"));
    assert_eq!(tag(&ended, "status").as_deref(), Some("ended"));

    let (code, out) = run(&["publish", "--title", "x", "--dry-run"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("at least 2 characters"), "{out}");
}

#[test]
fn an_own_host_stream_is_published_with_a_new_goal_and_then_edited() {
    let Walk {
        mut app,
        relay,
        author,
        ..
    } = walk();
    tap(&mut app, own_host());
    assert!(!app.live.editor.can_save());
    tap(&mut app, editor::save());
    assert!(!app.live.editor.saving);

    typed(&mut app, editor::title_field(), "My own stream");
    typed(
        &mut app,
        editor::stream_field(),
        "https://example.com/a.m3u8",
    );
    typed(&mut app, editor::tag_field(), "rust,linux,");
    assert_eq!(app.live.editor.draft.tags, ["rust", "linux"]);
    tap(&mut app, editor::tag_remove(1));
    typed(&mut app, editor::category_field(), "music");
    until(&mut app, "categories", |a| {
        shown(a, editor::category_option(1))
    });
    tap(&mut app, editor::category_option(0));
    assert_eq!(
        app.live.editor.draft.game.as_deref(),
        Some("internal:music")
    );
    typed(&mut app, editor::goal_name_field(), "Microphone");
    typed(&mut app, editor::goal_amount_field(), "21000");
    tap(&mut app, editor::warning_check());
    assert!(app.live.editor.can_save(), "{:?}", app.live.editor);
    tap(&mut app, editor::save());
    until(&mut app, "published", |a| {
        matches!(a.page(), Page::Stream(_))
    });
    assert_eq!(app.live.modal, None);
    assert_eq!(relay.count(9041, &author), 1);
    let first = app.live.current.clone().unwrap().event;
    let tag = |e: &zap_glass::model::RawEvent, k: &str| {
        e.tags
            .iter()
            .filter(|t| t[0] == k)
            .map(|t| t[1].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(tag(&first, "status"), ["live"]);
    assert_eq!(tag(&first, "t"), ["rust", "internal:music"]);
    assert_eq!(tag(&first, "streaming"), ["https://example.com/a.m3u8"]);
    assert_eq!(tag(&first, "content-warning"), ["nsfw"]);
    assert_eq!(tag(&first, "goal").len(), 1);

    app.open(Page::Live);
    app.live.current = None;
    app.live.requested = false;
    frames(&mut app, &[]);
    until(&mut app, "own stream read back", |a| {
        a.live.current.as_ref().is_some_and(|c| c.manual)
    });
    tap(&mut app, edit_info());
    until(&mut app, "goals listed", |a| {
        !a.live.editor.goals.is_empty()
    });
    assert_eq!(app.live.editor.draft.title, "My own stream");
    assert!(shown(&app, editor::stream_field()));
    tap(&mut app, editor::goal_select());
    assert!(shown(&app, editor::goal_option(1)));
    tap(&mut app, editor::goal_option(1));
    tap(&mut app, editor::status_pill(editor::StreamStatus::Ended));
    typed(
        &mut app,
        editor::recording_field(),
        "https://example.com/a.mp4",
    );
    std::thread::sleep(Duration::from_millis(1100));
    tap(&mut app, editor::save());
    until(&mut app, "edited", |a| a.live.modal.is_none());
    let second = app.live.current.clone().unwrap().event;
    assert_eq!(tag(&second, "d"), tag(&first, "d"));
    assert_eq!(tag(&second, "status"), ["ended"]);
    assert_eq!(tag(&second, "recording"), ["https://example.com/a.mp4"]);
    assert!(tag(&second, "streaming").is_empty());
    assert_eq!(tag(&second, "goal"), tag(&first, "goal"));
}

#[test]
fn editing_the_provider_stream_patches_the_api_and_keeps_a_long_summary() {
    let Walk { mut app, seen, .. } = walk();
    tap(&mut app, edit_info());
    until(&mut app, "category name", |a| a.live.editor.game.is_some());
    assert!(!shown(&app, editor::stream_field()));
    typed(&mut app, editor::title_field(), "Patched");
    tap(&mut app, editor::save());
    until(&mut app, "saved", |a| a.live.modal.is_none());
    let patch: Value = seen
        .lock()
        .unwrap()
        .iter()
        .find(|(r, _)| r == "PATCH /api/v1/event")
        .map(|(_, body)| serde_json::from_str(body).unwrap())
        .unwrap();
    assert_eq!(patch["title"], "Patched");
    assert_eq!(patch["summary"], "long ".repeat(100).trim_end());
    assert_eq!(patch["tags"], json!(["a", "igdb:7"]));
}
