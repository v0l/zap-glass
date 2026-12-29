use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glass_bench::Rect;
use glass_bench::check::{Labelled, overlapping_pairs};
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::account_screen::Intent;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::auth::Auth;
use zap_glass::chat_screen::{ZapState, zap_back, zap_copy, zap_pay, zap_preset, zap_qr};
use zap_glass::clipboard::{MemorySink, NoClipboard};
use zap_glass::dashboard_wallet::{
    HistoryRow, RowWhat, withdraw_amount, withdraw_button, withdraw_to,
};
use zap_glass::live_dashboard::{Modal, modal_close, open_topup, see_all};
use zap_glass::live_screen::{LiveIntent, LiveScreen, Step};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;
use zap_stream_api_common::HistoryEntry;

const SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

const TALL_DP: f32 = 2400.0;
const INVOICE: &str = "lnbc210n1testinvoice";

fn entry(entry_type: i32, amount: f64, desc: Option<String>) -> HistoryEntry {
    HistoryEntry {
        created: 1_000,
        entry_type,
        amount,
        desc,
    }
}

#[test]
fn a_history_entry_reads_as_the_site_reads_it() {
    let keys = Keys::generate();
    let zap = EventBuilder::new(Kind::Custom(9734), "nice one")
        .finalize(&keys)
        .unwrap();
    let stream = EventBuilder::new(Kind::Custom(30311), "")
        .tag(Tag::parse(["d", "abc"]).unwrap())
        .finalize(&keys)
        .unwrap();
    let topup = HistoryRow::of(&entry(0, 21_000.0, None));
    assert_eq!(topup.what, RowWhat::Text("Topup".to_string()));
    assert_eq!(topup.signed_amount(), "+21,000");
    let cost = HistoryRow::of(&entry(1, 150.5, Some("Withdrawal".to_string())));
    assert_eq!(cost.what, RowWhat::Text("Withdrawal".to_string()));
    assert_eq!(cost.signed_amount(), "-150.5");
    assert_eq!(
        HistoryRow::of(&entry(0, 1.0, Some(zap.as_json()))).what,
        RowWhat::Zap {
            from: keys.public_key().to_hex(),
            comment: "nice one".to_string()
        }
    );
    let past = HistoryRow::of(&entry(1, 1.0, Some(stream.as_json())));
    assert!(
        matches!(&past.what, RowWhat::PastStream(u) if u.starts_with("https://zap.stream/naddr1")),
        "{:?}",
        past.what
    );
}

type Requests = Arc<Mutex<Vec<String>>>;

fn stub_api() -> (String, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Requests::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = vec![0u8; 16384];
            let n = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..n]);
            let line = request.lines().next().unwrap_or_default().to_string();
            let body = if line.contains("/history") {
                serde_json::json!({
                    "items": [{"created": 1000, "type": 0, "amount": 21.0, "desc": "Topup"}],
                    "page": 0,
                    "page_size": 4
                })
                .to_string()
            } else if line.contains("/topup") {
                serde_json::json!({ "pr": INVOICE }).to_string()
            } else if line.contains("/withdraw") {
                "{\"fee\":0,\"preimage\":\"00\"}".to_string()
            } else if line.contains("/keys") {
                "[]".to_string()
            } else {
                serde_json::json!({
                    "endpoints": [],
                    "balance": 5,
                    "tos": {"accepted": true, "link": "l"},
                    "forwards": [],
                    "details": null,
                    "has_nwc": false
                })
                .to_string()
            };
            log.lock().unwrap().push(line);
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });
    (url, seen)
}

fn signed_in(url: &str) -> (Controller, LiveScreen, Receiver<()>) {
    let c = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(1),
        Duration::from_secs(1),
        vec!["ws://127.0.0.1:1".to_string()],
    )
    .unwrap();
    c.configure_live_with(url, Duration::from_secs(5), Arc::new(NoClipboard));
    let (wake, woken) = channel();
    let wake = Mutex::new(wake);
    c.set_wake(Arc::new(move || {
        let _ = wake.lock().unwrap().send(());
    }));
    c.handle(Intent::Nsec(
        Keys::generate().secret_key().to_bech32().unwrap(),
    ));
    (c, LiveScreen::default(), woken)
}

fn pump(
    c: &Controller,
    screen: &mut LiveScreen,
    woken: &Receiver<()>,
    done: impl Fn(&LiveScreen) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        c.pump_live(screen);
        if done(screen) {
            return;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(woken.recv_timeout(left).is_ok(), "{}", screen.notice);
    }
}

#[test]
fn the_wallet_loads_history_tops_up_in_sats_and_withdraws() {
    let (url, seen) = stub_api();
    let (c, mut screen, woken) = signed_in(&url);
    pump(&c, &mut screen, &woken, |s| {
        s.wallet.history.is_some() && s.wallet.can_withdraw
    });
    screen.wallet.topup.sats = 21;
    screen.wallet.topup.state = ZapState::Working(String::new());
    screen.intents.push(LiveIntent::Topup(21));
    pump(
        &c,
        &mut screen,
        &woken,
        |s| matches!(&s.wallet.topup.state, ZapState::Invoice { bolt11, sats: 21 } if bolt11 == INVOICE),
    );
    screen.wallet.withdrawing = true;
    screen.intents.push(LiveIntent::Withdraw {
        destination: INVOICE.to_string(),
        sats: 0,
    });
    pump(&c, &mut screen, &woken, |s| !s.wallet.withdrawing);
    assert_eq!(screen.wallet.error, "");
    let seen = seen.lock().unwrap().join("\n");
    assert!(seen.contains("/history?page=0&limit=4 "), "{seen}");
    assert!(seen.contains("GET /api/v1/topup?amount=21 "), "{seen}");
    assert!(
        seen.contains(&format!("POST /api/v1/withdraw?invoice={INVOICE} ")),
        "{seen}"
    );
}

#[test]
fn the_history_command_prints_rows_in_text_and_json() {
    let (url, seen) = stub_api();
    let home = std::env::temp_dir().join(format!("zg-wallet-{}", std::process::id()));
    let run = |extra: &[&str]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
            .arg("--home")
            .arg(&home)
            .args(["live", "history", "--api", &url, "--nsec-stdin"])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let nsec = Keys::generate().secret_key().to_bech32().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(nsec.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    let text = run(&["--limit", "7"]);
    assert!(text.starts_with("+21\t"), "{text}");
    assert!(text.trim_end().ends_with("Topup"), "{text}");
    let json: serde_json::Value = serde_json::from_str(&run(&["--json"])).unwrap();
    assert_eq!(json[0]["credit"], true);
    assert_eq!(json[0]["text"], "Topup");
    let seen = seen.lock().unwrap().join("\n");
    assert!(
        seen.contains("limit=7 ") && seen.contains("limit=50 "),
        "{seen}"
    );
    let _ = std::fs::remove_dir_all(home);
}

fn frames(app: &mut App, events: &[Event]) {
    app.frame(events, 1.0 / 60.0, &mut FixedMeasure::default());
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

fn dashboard(w: f32, h: f32) -> App {
    let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
    app.show(StillView::Live(Step::Dashboard));
    app.live.wallet.can_withdraw = true;
    frames(&mut app, &[]);
    frames(&mut app, &[]);
    app
}

fn rect(app: &App, id: Id) -> Rect {
    let at = app.ui.tree.find(id).expect("control shown");
    let r = app.ui.tree.nodes[at as usize].rect;
    assert!(r.w > 0.0 && r.h > 0.0, "{id:?} has no box");
    r
}

fn tap(app: &mut App, id: Id) {
    let (x, y) = rect(app, id).center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn texts(app: &App) -> Vec<String> {
    let tree = &app.ui.tree;
    tree.nodes
        .iter()
        .map(|n| tree.node_text(n).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn shows(app: &App, wanted: &str) -> bool {
    texts(app).iter().any(|t| t == wanted)
}

#[test]
fn the_wallet_panel_lists_four_rows_that_do_not_overlap_at_any_width() {
    for (w, h) in SIZES {
        let app = dashboard(w, h);
        for amount in ["+21,000", "-150.5", "+2,100", "-1,000"] {
            assert!(shows(&app, amount), "{w}: {amount} missing");
        }
        let buttons = [withdraw_button(), open_topup(), see_all()]
            .map(|id| Labelled::new(format!("{id:?}"), rect(&app, id)));
        assert!(overlapping_pairs(&buttons, 0.5).is_empty(), "{w}");
        for id in [withdraw_button(), open_topup(), see_all()] {
            assert!(rect(&app, id).right() <= w, "{w}");
        }
    }
}

#[test]
fn without_withdrawals_on_the_server_there_is_no_withdraw_button() {
    let mut app = dashboard(390.0, 844.0);
    app.live.wallet.can_withdraw = false;
    frames(&mut app, &[]);
    assert!(!shows(&app, "Withdraw"));
    assert!(shows(&app, "Topup"));
}

#[test]
fn the_wallet_dialogs_fit_and_do_what_the_site_does() {
    for (w, _) in SIZES {
        let mut app = dashboard(w, TALL_DP);
        tap(&mut app, see_all());
        assert_eq!(app.live.modal, Some(Modal::Transactions), "{w}");
        assert!(shows(&app, "Transactions"), "{w}");
        assert!(app.live.open_link.is_none());
        tap(&mut app, modal_close());

        tap(&mut app, open_topup());
        assert!(shows(&app, "Zap zap.stream"), "{w}");
        tap(&mut app, zap_preset(3));
        assert_eq!(app.live.wallet.topup.sats, 420, "{w}");
        assert!(rect(&app, zap_pay()).right() <= w);
        tap(&mut app, zap_pay());
        assert!(matches!(app.live.wallet.topup.state, ZapState::Working(_)));
        app.live.wallet.topup.state = ZapState::Invoice {
            bolt11: INVOICE.to_string(),
            sats: 420,
        };
        frames(&mut app, &[]);
        for id in [zap_qr(), zap_copy(), zap_back()] {
            let r = rect(&app, id);
            assert!(r.x >= 0.0 && r.right() <= w, "{w}: {r:?}");
        }
        tap(&mut app, modal_close());

        tap(&mut app, withdraw_button());
        assert!(shows(&app, "Withdraw funds"), "{w}");
        assert!(rect(&app, withdraw_amount()).right() <= w);
        app.ui.field_mut(withdraw_to()).set_text(INVOICE);
        frames(&mut app, &[]);
        assert!(!shows(&app, "Amount"), "{w}: an invoice carries its amount");
        tap(&mut app, zap_pay());
        assert!(app.live.wallet.withdrawing, "{w}");
    }
}

#[test]
fn pressing_copy_on_the_topup_invoice_copies_it() {
    let (url, _) = stub_api();
    let (c, mut screen, _woken) = signed_in(&url);
    let sink = Arc::new(MemorySink::default());
    c.configure_live_with(&url, Duration::from_secs(1), sink.clone());
    screen.intents.push(LiveIntent::Copy(INVOICE.to_string()));
    c.pump_live(&mut screen);
    assert_eq!(sink.last.lock().unwrap().as_deref(), Some(INVOICE));
    let mut app = dashboard(390.0, TALL_DP);
    tap(&mut app, open_topup());
    app.live.wallet.topup.state = ZapState::Invoice {
        bolt11: INVOICE.to_string(),
        sats: 21,
    };
    frames(&mut app, &[]);
    tap(&mut app, zap_copy());
    assert_eq!(app.live.copied, Some(zap_copy()));
}
