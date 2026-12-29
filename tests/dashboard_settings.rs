mod support;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glass_bench::Rect;
use glass_bench::check::{Labelled, overlapping_pairs};
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use support::SIZES;
use zap_glass::account_screen::Intent;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::auth::Auth;
use zap_glass::clipboard::NoClipboard;
use zap_glass::config::{RedbStore, get_effective};
use zap_glass::dashboard_settings::{
    SERVICES, Secret, SettingsIntent, Show, ShowAction, ShowDraft, Sub, TABS, Tab, all_providers,
    forward_intent, nwc_enable, nwc_field, nwc_remove, schedule_button, show_button, show_from,
    show_start_field, show_title_field, sorted_shows, submit_button, tab_button,
};
use zap_glass::live_api::{KeyItem, pick_ingest};
use zap_glass::live_dashboard::{Modal, modal_close, modal_dialog, open_settings};
use zap_glass::live_screen::{LiveIntent, LiveScreen, Step, forward_add, forward_target_field};
use zap_glass::providers_page::{Info, load_button, select_button};
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;

fn key(id: u64, title: &str, status: &str, starts: &str) -> KeyItem {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "key": format!("sample-show-key-{id}"),
        "stream_id": format!("stream-{id}"),
        "stream": {"tags": [
            ["d", format!("stream-{id}")],
            ["title", title],
            ["status", status],
            ["starts", starts],
            ["t", "music"],
            ["t", "internal:irl"],
        ]},
    }))
    .unwrap()
}

fn shows() -> Vec<Show> {
    sorted_shows(&[
        key(1, "Old Show", "ended", "1750000000"),
        key(2, "Friday Show", "planned", "1924992000"),
    ])
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

fn open(w: f32, h: f32, tab: Tab) -> App {
    let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
    app.show(StillView::Live(Step::Dashboard));
    settle(&mut app);
    app.live.open_settings_tab(tab);
    app.live.settings.shows = Some(shows());
    app.live.intents.clear();
    settle(&mut app);
    app
}

fn rect(app: &App, id: Id) -> Rect {
    app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect
}

fn tap(app: &mut App, id: Id) {
    let (x, y) = rect(app, id).center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    let m = &mut FixedMeasure::default();
    app.frame(&[Event::PointerMoved(Point { x, y })], 1.0 / 60.0, m);
    app.frame(&[button(true)], 1.0 / 60.0, m);
    app.frame(&[button(false)], 1.0 / 60.0, m);
    settle(app);
}

fn type_in(app: &mut App, id: Id, text: &str) {
    app.ui.field_mut(id).set_text(text);
    settle(app);
}

fn assert_fits(app: &App, w: f32, what: &str) {
    let dialog = app.ui.tree.find(modal_dialog()).expect("dialog") as usize;
    let end = app.ui.tree.nodes[dialog].end as usize;
    let mut controls = Vec::new();
    for (i, n) in app.ui.tree.nodes[dialog..end].iter().enumerate() {
        let tab_strip = TABS
            .iter()
            .any(|(tab, _)| app.ui.tree.find(tab_button(*tab)) == Some((dialog + i) as u32));
        if !tab_strip && n.focusable() && n.rect.w > 0.0 && n.rect.h > 0.0 {
            assert!(
                n.rect.x >= -0.5 && n.rect.right() <= w + 0.5,
                "{what} at {w}: sideways {:?}",
                n.rect
            );
            controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
        }
    }
    assert!(!controls.is_empty(), "{what} at {w}");
    let pairs = overlapping_pairs(&controls, 0.5);
    assert!(pairs.is_empty(), "{what} at {w}: {pairs:?}");
}

#[test]
fn every_settings_tab_and_sub_dialog_fits_at_every_size() {
    let subs = [
        Sub::Schedule,
        Sub::Scheduled {
            title: "Friday Show".to_string(),
            key: "sample".to_string(),
        },
        Sub::Reschedule(shows()[1].clone()),
        Sub::Edit(shows()[0].clone()),
    ];
    for (w, h, _) in SIZES {
        for (tab, name) in TABS {
            assert_fits(&open(w, h, tab), w, name);
        }
        for (i, sub) in subs.iter().enumerate() {
            let mut app = open(w, h, Tab::Keys);
            app.live.settings.sub = Some(sub.clone());
            settle(&mut app);
            assert_fits(&app, w, &format!("sub {i}"));
        }
    }
}

#[test]
fn the_settings_button_opens_restream_and_the_tabs_switch() {
    let mut app = open(1280.0, 800.0, Tab::Restream);
    app.live.modal = None;
    settle(&mut app);
    tap(&mut app, open_settings());
    assert_eq!(app.live.settings.tab, Tab::Restream);
    tap(&mut app, tab_button(Tab::Keys));
    assert_eq!(app.live.settings.tab, Tab::Keys);
    assert!(
        app.live
            .intents
            .contains(&LiveIntent::Settings(SettingsIntent::LoadKeys))
    );
}

#[test]
fn a_show_is_scheduled_only_with_a_title_and_a_future_start() {
    let mut app = open(390.0, 844.0, Tab::Keys);
    tap(&mut app, schedule_button());
    type_in(&mut app, show_title_field(), "Late night");
    type_in(&mut app, show_start_field(), "2001-01-01 10:00");
    tap(&mut app, submit_button());
    assert!(app.live.intents.len() <= 1, "{:?}", app.live.intents);
    type_in(&mut app, show_start_field(), "2099-01-01 10:00");
    app.live.intents.clear();
    tap(&mut app, submit_button());
    let Some(LiveIntent::Settings(SettingsIntent::Schedule(draft))) = app.live.intents.first()
    else {
        panic!("{:?}", app.live.intents);
    };
    let request = draft.request().unwrap();
    assert_eq!(request.status.as_deref(), Some("planned"));
    assert_eq!(request.event.title.as_deref(), Some("Late night"));
    tap(&mut app, modal_close());
    assert!(app.live.settings.sub.is_none());
    assert_eq!(app.live.modal, Some(Modal::Settings));
}

#[test]
fn ended_shows_reschedule_and_planned_shows_delete() {
    let listed = shows();
    assert_eq!(listed[0].title, "Friday Show");
    assert!(!listed[0].offers(ShowAction::Reschedule));
    assert!(listed[1].offers(ShowAction::Reschedule));
    assert_eq!(show_from(&KeyItem::default()).title, "");
    let mut app = open(1280.0, 800.0, Tab::Keys);
    tap(&mut app, show_button(ShowAction::Delete, 0));
    assert!(
        app.live
            .intents
            .contains(&LiveIntent::Settings(SettingsIntent::Delete(
                "stream-2".to_string()
            )))
    );
    tap(&mut app, show_button(ShowAction::Edit, 0));
    app.live.intents.clear();
    tap(&mut app, submit_button());
    let Some(LiveIntent::Settings(SettingsIntent::Edit { show, draft })) = app.live.intents.first()
    else {
        panic!("{:?}", app.live.intents);
    };
    let patch = draft.edit_patch(show);
    assert_eq!(patch.id.as_deref(), Some("stream-2"));
    assert_eq!(patch.tags.unwrap(), ["music", "internal:irl"]);
}

#[test]
fn each_platform_builds_its_destination_and_checks_the_input() {
    for service in SERVICES {
        assert!(forward_intent(service, "ab", "").is_err(), "{service:?}");
        let input = if service.slug() == "custom" {
            "rtmp://host.example/app/key"
        } else {
            "abc123"
        };
        assert!(forward_intent(service, "a", input).is_err(), "{service:?}");
        match forward_intent(service, "name", input).unwrap() {
            LiveIntent::AddForward { target, .. } => {
                assert!(target.ends_with(input), "{service:?} {target}");
                assert!(target.starts_with("rtmp"), "{service:?} {target}");
            }
            intent => {
                assert_eq!(service.slug(), "twitch");
                assert!(!format!("{intent:?}").contains(input), "{intent:?}");
            }
        }
    }
    assert!(forward_intent(SERVICES[5], "name", "rtmp://host.example").is_err());
    let list = r#"{"ingests":[{"name":"US: a","availability":1.0,"url_template":"no"},
        {"name":"Europe (Ireland)","availability":1.0,"url_template":"rtmp://b/{stream_key}"}]}"#;
    assert_eq!(pick_ingest(list, 5).unwrap(), "rtmp://b/{stream_key}");
    assert!(pick_ingest("{}", 0).is_err());
}

#[test]
fn a_custom_destination_is_added_from_the_form_and_the_key_stays_masked() {
    let mut app = open(1280.0, 800.0, Tab::Restream);
    app.live.platform = 1;
    settle(&mut app);
    type_in(
        &mut app,
        zap_glass::live_screen::forward_name_field(),
        "Tube",
    );
    type_in(&mut app, forward_target_field(), "abc123");
    tap(&mut app, forward_add());
    assert_eq!(
        app.live.intents,
        [LiveIntent::AddForward {
            name: "Tube".to_string(),
            target: "rtmp://a.rtmp.youtube.com:1935/live2/abc123".to_string(),
        }]
    );
    assert!(app.ui.field_mut(forward_target_field()).masked());
}

#[test]
fn auto_topup_takes_only_a_wallet_connect_string_and_removes_it() {
    let mut app = open(390.0, 844.0, Tab::Topup);
    type_in(&mut app, nwc_field(), "https://nope");
    tap(&mut app, nwc_enable());
    assert!(app.live.intents.is_empty());
    let uri = "nostr+walletconnect://CANARY";
    type_in(&mut app, nwc_field(), uri);
    tap(&mut app, nwc_enable());
    assert!(matches!(
        app.live.intents.first(),
        Some(LiveIntent::Settings(SettingsIntent::SetNwc(Some(s)))) if s.0 == uri
    ));
    assert!(!format!("{:?}", app.live.intents).contains("CANARY"));
    app.live.account.as_mut().unwrap().has_nwc = true;
    app.live.intents.clear();
    settle(&mut app);
    tap(&mut app, nwc_remove());
    assert_eq!(
        app.live.intents,
        [LiveIntent::Settings(SettingsIntent::SetNwc(None))]
    );
}

#[test]
fn the_provider_tab_links_to_all_providers() {
    let mut app = open(1280.0, 800.0, Tab::Provider);
    tap(&mut app, all_providers());
    assert_eq!(app.shell.page, Page::Providers);
    assert_eq!(app.live.modal, None);
}

#[test]
fn the_provider_tab_lists_a_provider_and_fits_at_every_size() {
    let events: Vec<zap_glass::model::RawEvent> = serde_json::from_value(serde_json::json!([{
        "id": "1".repeat(64),
        "pubkey": "2".repeat(64),
        "kind": 31990,
        "created_at": 10,
        "tags": [["d", "p"], ["k", "30311"], ["i", "api:zap-stream"]],
        "content": serde_json::json!({"name": "Made up", "website": "https://stream.example/api/v1"})
            .to_string(),
    }]))
    .unwrap();
    for (w, h, _) in SIZES {
        let mut app = open(w, h, Tab::Provider);
        app.set_social(zap_glass::browse::Social::from_events(&events, 10, None));
        settle(&mut app);
        assert!(app.ui.tree.find(load_button(0)).is_some(), "no card at {w}");
        assert_fits(&app, w, "provider card");
    }
    let home = tempfile::tempdir().unwrap();
    let store = Rc::new(RedbStore::open(&home.path().join("settings.redb")).unwrap());
    let mut app = open(1280.0, 800.0, Tab::Provider);
    app.use_settings(store.clone()).unwrap();
    app.set_social(zap_glass::browse::Social::from_events(&events, 10, None));
    settle(&mut app);
    let coordinate = app.view.social.providers[0].coordinate.clone();
    app.providers.info.insert(
        coordinate,
        Info::Loaded(Box::new(zap_glass::live_screen::stills_account())),
    );
    settle(&mut app);
    tap(&mut app, select_button(0));
    assert_eq!(
        get_effective(store.as_ref(), "live.api_url").unwrap(),
        "https://stream.example"
    );
    assert_eq!(app.live.modal, None);
}

fn stub_api(seen: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            let request = loop {
                let n = stream.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head
                    .lines()
                    .filter_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .next()
                    .unwrap_or(0);
                if body.len() >= length || n == 0 {
                    break text;
                }
            };
            let line = request.lines().next().unwrap_or_default().to_string();
            let body = request.split_once("\r\n\r\n").map_or("", |p| p.1);
            let (status, reply) = if body.contains("REFUSE") {
                (400, serde_json::json!({ "error": body }).to_string())
            } else if line.starts_with("GET /api/v1/account") {
                let account = serde_json::json!({
                    "endpoints": [],
                    "balance": 5,
                    "tos": {"accepted": true, "link": "l"},
                    "forwards": [],
                    "details": null,
                    "has_nwc": false,
                });
                (200, account.to_string())
            } else if line.starts_with("GET /api/v1/keys") {
                (
                    200,
                    r#"[{"id":1,"key":"CANARY-SHOW","stream_id":"s1"}]"#.to_string(),
                )
            } else if line.starts_with("POST /api/v1/keys") {
                (200, r#"{"key":"CANARY-MADE"}"#.to_string())
            } else {
                (200, r#"{"id":3}"#.to_string())
            };
            seen.lock().unwrap().push(format!("{line} {body}"));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    url
}

#[test]
fn settings_actions_reach_the_api_and_come_back_to_the_dialog() {
    let c = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(1),
        Duration::from_secs(1),
        vec!["ws://127.0.0.1:1".to_string()],
    )
    .unwrap();
    let api = stub_api(Arc::default());
    c.configure_live_with(&api, Duration::from_secs(5), Arc::new(NoClipboard));
    c.handle(Intent::Nsec(
        Keys::generate().secret_key().to_bech32().unwrap(),
    ));
    let mut screen = LiveScreen::default();
    let mut run = |intent, done: fn(&LiveScreen) -> bool| {
        let name = format!("{intent:?}");
        screen.settings = Default::default();
        screen.intents.push(LiveIntent::Settings(intent));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&screen) {
            assert!(Instant::now() < deadline, "{name}: {:?}", screen.notice);
            std::thread::sleep(Duration::from_millis(10));
            c.pump_live(&mut screen);
        }
    };
    run(SettingsIntent::LoadKeys, |s| s.settings.shows.is_some());
    let draft = ShowDraft {
        title: "Show".to_string(),
        start: "2099-01-01 10:00".to_string(),
        ..ShowDraft::default()
    };
    run(SettingsIntent::Schedule(draft), |s| {
        matches!(s.settings.sub, Some(Sub::Scheduled { .. })) && s.settings.shows.is_some()
    });
    run(SettingsIntent::Delete("s1".to_string()), |s| {
        s.settings.shows.is_some()
    });
    run(
        SettingsIntent::SetNwc(Some(Secret("nostr+walletconnect://x".to_string()))),
        |s| s.settings.nwc_done.is_some() && s.account.is_some(),
    );
}

#[test]
fn the_cli_drives_each_command_without_printing_or_logging_a_secret() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let api = stub_api(seen.clone());
    let home = tempfile::tempdir().unwrap();
    let signing = "0000000000000000000000000000000000000000000000000000000000000009";
    let run = |args: &[&str], secret: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
            .arg("--home")
            .arg(home.path())
            .arg("live")
            .args(args)
            .args(["--api", &api, "--nsec-stdin"])
            .env("RUST_LOG", "trace")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        write!(child.stdin.take().unwrap(), "{signing}\n{secret}").unwrap();
        let o = child.wait_with_output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(!text.contains("CANARY"), "{args:?}: {text}");
        (o.status.success(), text)
    };
    let ok = |args: &[&str], secret: &str| {
        let (good, text) = run(args, secret);
        assert!(good, "{args:?}: {text}");
    };
    ok(&["shows"], "");
    ok(
        &["schedule", "--title", "Show", "--start", "2099-01-01 10:00"],
        "",
    );
    ok(
        &["reschedule", "--id", "s1", "--start", "2099-01-02 10:00"],
        "",
    );
    ok(&["delete-show", "--id", "s1"], "");
    ok(
        &["forward-add", "--name", "Tube", "--service", "youtube"],
        "CANARY-KEY",
    );
    ok(&["forward-remove", "--id", "3"], "");
    ok(&["nwc-set"], "nostr+walletconnect://CANARY-NWC");
    ok(&["nwc-remove"], "");
    assert!(!run(&["nwc-set"], "nostr+walletconnect://CANARY-REFUSE").0);
    assert!(
        !run(
            &["forward-add", "--name", "Tube", "--service", "youtube"],
            "CANARY-REFUSE"
        )
        .0
    );
    let seen = seen.lock().unwrap().join("\n");
    for want in [
        "GET /api/v1/keys",
        "POST /api/v1/keys",
        "PATCH /api/v1/event",
        "DELETE /api/v1/stream/s1",
        "live2/CANARY-KEY",
        "DELETE /api/v1/account/forward/3",
        "walletconnect://CANARY-NWC",
        "\"remove_nwc\":true",
    ] {
        assert!(seen.contains(want), "{want} not sent: {seen}");
    }
    let logs: String = std::fs::read_dir(home.path().join("data/logs"))
        .unwrap()
        .flatten()
        .map(|f| std::fs::read_to_string(f.path()).unwrap())
        .collect();
    assert!(logs.contains("/api/v1/account"), "nothing logged");
    assert!(!logs.contains("CANARY"), "secret in the log");
}
