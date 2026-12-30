use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc::channel};
use std::time::{Duration, Instant};

use zap_glass::account_screen::Intent;
use zap_glass::app::App;
use zap_glass::auth::Auth;
use zap_glass::chat_screen::ChatIntent;
use zap_glass::images::ImageStore;
use zap_glass::loader::{Loader, Setup};
use zap_glass::session::{ChatContext, Controller};
use zap_glass::vault::MemoryStore;
use zap_glass::wake::{Wake, WakeSlot};

const WIRED: &[(&str, &str)] = &[
    ("chat_net.rs", "wake::Outbox::new"),
    ("live_session.rs", "wake::Outbox::new"),
    ("loader.rs", "wake::Outbox::new"),
    ("lumina.rs", "wake.wake()"),
    ("providers_page.rs", "wake::Outbox::new"),
    ("session.rs", "wake::Outbox::new"),
];

const THREADS: &[(&str, &str)] = &[("images.rs", "wake.wake()")];

const AWAITED: &[&str] = &["event_cache.rs", "feed.rs"];

fn channels() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name == "wake.rs" || name == "lib.rs" {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        if text.contains("= channel()")
            || text.contains("channel::<")
            || text.contains("unbounded_channel()")
        {
            found.insert(name);
        }
    }
    found
}

#[test]
fn every_background_channel_is_wired_to_the_shared_wake() {
    let mut found = channels();
    for file in AWAITED {
        assert!(found.remove(*file), "{file} has no channel");
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
        let text = fs::read_to_string(path).unwrap();
        assert!(
            !text.contains("sync::mpsc::{Receiver"),
            "{file} has a channel the window could poll"
        );
    }
    let listed: BTreeSet<String> = WIRED.iter().map(|(f, _)| f.to_string()).collect();
    let missing: Vec<&String> = found.iter().filter(|f| !listed.contains(*f)).collect();
    assert!(
        missing.is_empty(),
        "a channel was added without a wake: {missing:?}; wire it through wake::Outbox and add it to WIRED"
    );
    let gone: Vec<&String> = listed.iter().filter(|f| !found.contains(*f)).collect();
    assert!(
        gone.is_empty(),
        "WIRED names a file with no channel: {gone:?}"
    );
    for (file, wiring) in WIRED.iter().chain(THREADS) {
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file))
            .unwrap();
        assert!(
            text.contains(wiring),
            "{file} has a background result but no {wiring} on its send path"
        );
    }
}

fn counter() -> (Arc<AtomicUsize>, Wake) {
    let n = Arc::new(AtomicUsize::new(0));
    let c = n.clone();
    (
        n,
        Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
        }),
    )
}

fn hit(n: &Arc<AtomicUsize>) -> bool {
    n.load(Ordering::SeqCst) > 0
}

#[test]
fn a_session_result_wakes_the_window() {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let c = Controller::new(
        auth,
        Duration::from_secs(1),
        Duration::from_secs(1),
        Vec::new(),
    )
    .unwrap();
    let (n, wake) = counter();
    c.set_wake(wake);
    c.handle(Intent::Nsec("not a key".to_string()));
    assert!(hit(&n), "an account outcome sits unseen");
    let (n2, wake2) = counter();
    let c2 = Controller::new(
        Auth::new(Box::new(MemoryStore::default())),
        Duration::from_secs(1),
        Duration::from_secs(1),
        Vec::new(),
    )
    .unwrap();
    c2.set_wake(wake2);
    c2.chat_action(
        ChatIntent::SetWallet("not nwc".to_string()),
        ChatContext {
            scope: zap_glass::chat::Scope {
                host: "0".repeat(64),
                coordinate: "30023:0:d".to_string(),
                goal: None,
            },
            relays: Vec::new(),
            lud16: None,
            emoji: Vec::new(),
            about: None,
        },
    );
    assert!(hit(&n2), "a chat action result sits unseen");
}

#[test]
fn a_loader_snapshot_wakes_the_window() {
    let mut loader = Loader::start(Setup {
        relays: vec!["ws://127.0.0.1:1".to_string()],
        search_relays: Vec::new(),
        provider_relays: Vec::new(),
        wait: Duration::from_millis(200),
        cache: Default::default(),
    })
    .unwrap();
    let (n, wake) = counter();
    loader.set_wake(wake);
    let until = Instant::now() + Duration::from_secs(10);
    while !hit(&n) && Instant::now() < until {
        loader.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(hit(&n), "a relay snapshot sits unseen");
}

#[test]
fn a_finished_image_fetch_wakes_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    image::RgbaImage::from_pixel(48, 48, image::Rgba([200, 90, 40, 255]))
        .save(dir.path().join("face.png"))
        .unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut child = std::process::Command::new("python3")
        .args([
            "-m",
            "http.server",
            &port.to_string(),
            "--bind",
            "127.0.0.1",
        ])
        .arg("--directory")
        .arg(dir.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < until, "image server did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let gpu = Arc::new(glasswork::Gpu::software().unwrap());
    let r = glasswork::Renderer::new(gpu).unwrap();
    let mut store = ImageStore::fetching(cache.path(), &r, Duration::from_secs(5));
    let (n, wake) = counter();
    store.wake_slot().unwrap().set(wake);
    let mut r = r;
    let url = format!("http://127.0.0.1:{port}/face.png");
    let _ = store.texture(&mut r, &url);
    let until = Instant::now() + Duration::from_secs(10);
    while !hit(&n) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = child.kill();
    let _ = child.wait();
    assert!(hit(&n), "a fetched image sits unseen");
}

#[test]
fn a_slot_and_an_outbox_are_the_one_wake() {
    let slot = WakeSlot::new();
    let (n, wake) = counter();
    slot.set(wake);
    let other = slot.clone();
    other.wake();
    assert_eq!(n.load(Ordering::SeqCst), 1);
    let (tx, rx) = channel::<u32>();
    let out = zap_glass::wake::Outbox::new(tx, slot.clone());
    out.send(1).unwrap();
    assert_eq!(rx.try_recv().unwrap(), 1);
    assert_eq!(n.load(Ordering::SeqCst), 2);
}

#[test]
fn an_app_hands_the_wake_to_every_producer_it_owns() {
    let mut app = App::new(
        zap_glass::app::look_named("zap_stream"),
        zap_glass::app::scale_for(390.0, 844.0, 1.0),
    );
    let (n, wake) = counter();
    app.set_wake(wake);
    let mut meas = glasswork::widgets::FixedMeasure::default();
    app.frame(&[], 1.0 / 60.0, &mut meas);
    assert_eq!(n.load(Ordering::SeqCst), 0, "a quiet frame must not wake");
}
