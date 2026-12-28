use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glass_bench::Renderer;
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::render::image_out::write_png;
use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use zap_glass::app::{App, STILL_SETTLE_FRAMES, look_named, scale_for, still};
use zap_glass::auth::Auth;
use zap_glass::browse::Social;
use zap_glass::chat::{ChatLog, Item, REACTION_KIND};
use zap_glass::chat_net;
use zap_glass::chat_screen::{
    ZapState, composer, like, pick, send, zap_amount, zap_close, zap_custom, zap_pay,
};
use zap_glass::images;
use zap_glass::model::streams_from;
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::share::{item, send as share_send};
use zap_glass::stream_page::share;
use zap_glass::stream_page::zap;
use zap_glass::vault::MemoryStore;

mod common;

use common::LocalRelay;
use common::{need, need_file};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";
const SIZES: [(u32, u32, u16); 3] = [(1280, 800, 71), (390, 844, 72), (1920, 1080, 73)];
const FRAME_DT: f32 = 1.0 / 60.0;
const STEP_DEADLINE: Duration = Duration::from_secs(20);
const RELAY_WAIT: Duration = Duration::from_secs(3);
const SPEC_INVOICE: &str = "lnbc20m1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqhp58yjmdan79s6qqdhdzgynm4zwqd5d7xmw5fk98klysy043l2ahrqs9qrsgq7ea976txfraylvgzuxs8kgcw23ezlrszfnh8r6qtfpr6cxga50aj6txm9rxrydzd06dfeawfk6swupvz4erwnyutnjq7x39ymw6j38gp7ynn44";
const SPEC_INVOICE_SATS: u64 = 2_000_000;

struct ImageServer {
    child: Child,
    base: String,
}

impl Drop for ImageServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn image_server(dir: &std::path::Path) -> ImageServer {
    let port = free_port();
    let child = Command::new("python3")
        .args([
            "-m",
            "http.server",
            &port.to_string(),
            "--bind",
            "127.0.0.1",
        ])
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + STEP_DEADLINE;
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < until, "image server did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    ImageServer {
        child,
        base: format!("http://127.0.0.1:{port}"),
    }
}

fn paint_png(path: &std::path::Path, rgb: [u8; 3]) {
    let img = image::RgbaImage::from_fn(48, 48, |x, y| {
        let edge = x < 4 || y < 4 || x > 43 || y > 43;
        if edge {
            image::Rgba([255, 255, 255, 255])
        } else {
            image::Rgba([rgb[0], rgb[1], rgb[2], 255])
        }
    });
    img.save(path).unwrap();
}

fn lnurl_stub(base_port: u16) -> std::thread::JoinHandle<Vec<String>> {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind(("127.0.0.1", base_port)).unwrap();
    std::thread::spawn(move || {
        let mut paths = Vec::new();
        for _ in 0..2 {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 16384];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let body = if path.starts_with("/pay") {
                format!(
                    r#"{{"callback":"http://127.0.0.1:{base_port}/cb","maxSendable":10000000000,"minSendable":1000,"tag":"payRequest","metadata":"[[\"text/plain\",\"x\"]]","allowsNostr":true,"nostrPubkey":"79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"}}"#
                )
            } else {
                format!(r#"{{"pr":"{SPEC_INVOICE}","routes":[]}}"#)
            };
            paths.push(path);
            write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
        paths
    })
}

struct Walk {
    app: App,
    r: Renderer,
    w: u32,
    h: u32,
    out: std::path::PathBuf,
}

impl Walk {
    fn frames(&mut self, n: usize, events: &[Event]) {
        for i in 0..n {
            let ev: &[Event] = if i == 0 { events } else { &[] };
            self.app.frame(ev, FRAME_DT, &mut self.r);
        }
    }

    fn until(&mut self, what: &str, cond: impl Fn(&App) -> bool) {
        let end = Instant::now() + STEP_DEADLINE;
        while !cond(&self.app) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            self.frames(2, &[]);
            std::thread::sleep(Duration::from_millis(20));
        }
        self.frames(STILL_SETTLE_FRAMES, &[]);
    }

    fn shot(&mut self, name: &str) {
        let (w, h, rgba) = still(&mut self.r, &mut self.app, self.w, self.h).unwrap();
        write_png(
            &self.out.join(format!("{name}-{}.png", self.w)),
            w,
            h,
            &rgba,
        )
        .unwrap();
    }

    #[track_caller]
    fn click(&mut self, id: glass_bench::widgets::Id) {
        let rect = self.app.ui.responses.get(id).rect;
        assert!(rect.w > 0.0, "{id:?} is not on screen");
        let at = Point {
            x: rect.x + rect.w / 2.0,
            y: rect.y + rect.h / 2.0,
        };
        self.frames(1, &[Event::PointerMoved(at)]);
        self.frames(
            1,
            &[Event::PointerButton {
                button: Button::Left,
                down: true,
            }],
        );
        self.frames(
            2,
            &[Event::PointerButton {
                button: Button::Left,
                down: false,
            }],
        );
    }

    fn type_into(&mut self, id: glass_bench::widgets::Id, text: &str) {
        self.click(id);
        self.frames(1, &[Event::Text(text.to_string())]);
    }

    fn rows(&self) -> Vec<String> {
        self.app
            .chat
            .rows()
            .iter()
            .filter_map(|i| match i {
                Item::Message(m) => Some(m.content.clone()),
                _ => None,
            })
            .collect()
    }
}

fn signed(keys: &Keys, b: EventBuilder, at: u64) -> nostr::event::Event {
    b.custom_created_at(nostr::types::Timestamp::from_secs(at))
        .finalize(keys)
        .unwrap()
}

fn walk(w: u32, h: u32, offset: u16, out: &std::path::Path) {
    let relay = LocalRelay::start_with(offset, None);
    let dir = tempfile::tempdir().unwrap();
    let img_dir = dir.path().join("served");
    std::fs::create_dir_all(&img_dir).unwrap();
    paint_png(&img_dir.join("ada.png"), [200, 90, 40]);
    paint_png(&img_dir.join("soon.png"), [40, 160, 220]);
    let server = image_server(&img_dir);
    let cache = dir.path().join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    for f in ["ada.png", "soon.png"] {
        let url = format!("{}/{f}", server.base);
        let bytes = images::download(&url, Duration::from_secs(5), 1 << 20).unwrap();
        std::fs::write(cache.join(images::file_name(&url)), bytes).unwrap();
    }
    let lnurl_port = free_port();
    let stub = lnurl_stub(lnurl_port);

    let rt = tokio::runtime::Runtime::new().unwrap();
    let host = Keys::generate();
    let ada = Keys::generate();
    let me = Keys::generate();
    let ev = |e: &nostr::event::Event| zap_glass::fetch::raw(e);
    let live = signed(
        &host,
        EventBuilder::new(Kind::Custom(30311), "").tags([
            Tag::parse(["d", "walk"]).unwrap(),
            Tag::parse(["title", "Walk stream"]).unwrap(),
            Tag::parse(["status", "live"]).unwrap(),
            Tag::parse(["streaming", "https://example.invalid/x.m3u8"]).unwrap(),
            Tag::parse(["relays", relay.url.as_str()]).unwrap(),
        ]),
        100,
    );
    let coordinate = format!("30311:{}:walk", host.public_key().to_hex());
    let chat = |k: &Keys, text: &str, at: u64, extra: Vec<Tag>| {
        let mut tags = vec![Tag::parse(["a", coordinate.as_str()]).unwrap()];
        tags.extend(extra);
        signed(
            k,
            EventBuilder::new(Kind::Custom(1311), text).tags(tags),
            at,
        )
    };
    let seed = [
        signed(
            &host,
            EventBuilder::new(
                Kind::Metadata,
                format!(
                    r#"{{"display_name":"Streamer","lud16":"http://127.0.0.1:{lnurl_port}/pay"}}"#
                ),
            ),
            101,
        ),
        signed(
            &ada,
            EventBuilder::new(
                Kind::Metadata,
                format!(
                    r#"{{"display_name":"Ada with a rather long display name","picture":"{}/ada.png"}}"#,
                    server.base
                ),
            ),
            101,
        ),
        signed(
            &host,
            EventBuilder::new(Kind::Custom(30030), "").tags([
                Tag::parse(["d", "pack"]).unwrap(),
                Tag::parse(["emoji", "soon", &format!("{}/soon.png", server.base)]).unwrap(),
            ]),
            102,
        ),
        chat(&ada, "hello from the relay", 110, vec![]),
        chat(
            &ada,
            "a long one that wraps across several lines of the chat column to prove nothing runs under the composer https://zap.stream/a/long/link",
            111,
            vec![],
        ),
        chat(
            &host,
            "welcome :soon:",
            112,
            vec![Tag::parse(["emoji", "soon", &format!("{}/soon.png", server.base)]).unwrap()],
        ),
    ];
    let urls = vec![relay.url.clone()];
    for e in std::iter::once(&live).chain(seed.iter()) {
        let r = rt
            .block_on(chat_net::publish(&urls, e, RELAY_WAIT))
            .unwrap();
        assert!(r.iter().any(|p| p.ok), "{r:?}");
    }

    let auth = Auth::new(Box::new(MemoryStore::default()));
    auth.login_local(&me).unwrap();
    let controller = Controller::new(auth, RELAY_WAIT, RELAY_WAIT, urls.clone()).unwrap();

    let streams = streams_from(&[ev(&live)]);
    assert_eq!(streams.len(), 1);
    let sid = streams[0].id.clone();
    let (gpu, _) = zap_glass::gpu::open(true).unwrap();
    let r = Renderer::new(gpu).unwrap();
    let mut app = App::with_view(
        look_named("zap_stream"),
        scale_for(w as f32, h as f32, 1.0),
        Page::Stream(sid),
        streams,
        200,
    );
    app.images = Some(images::ImageStore::new(&cache, &r));
    app.set_social(Social::from_events(
        &std::iter::once(&live)
            .chain(seed.iter())
            .map(ev)
            .collect::<Vec<_>>(),
        200,
        None,
    ));
    app.attach(controller);
    let mut walk = Walk {
        app,
        r,
        w,
        h,
        out: out.to_path_buf(),
    };

    walk.until("the seeded chat", |a| a.chat.rows().len() >= 3);
    walk.until("the avatar and emoji images", |a| {
        a.chat.log.person(&ada.public_key().to_hex()).is_some()
    });
    walk.shot("1-read");

    walk.type_into(composer(), "gm from the walk");
    walk.shot("2-typed");
    walk.click(send());
    walk.until("my message", |a| {
        a.chat
            .rows()
            .iter()
            .any(|i| matches!(i, Item::Message(m) if m.content == "gm from the walk"))
    });
    walk.shot("3-sent");
    assert!(walk.rows().contains(&"gm from the walk".to_string()));

    let last = walk.app.chat.rows().len() - 1;
    walk.click(like(last));
    walk.shot("4-picker");
    walk.click(pick(last, 0));
    walk.until("my reaction", |a| {
        a.chat.rows().last().is_some_and(|i| match i {
            Item::Message(m) => !a.chat.log.reactions_for(&m.id).is_empty(),
            _ => false,
        })
    });
    walk.shot("5-reacted");
    let (events, _) = rt
        .block_on(chat_net::read_for(
            urls.clone(),
            zap_glass::chat::Scope::parse(&coordinate, None).unwrap(),
            None,
            1.0,
            RELAY_WAIT,
        ))
        .unwrap();
    let mut log = ChatLog::new(zap_glass::chat::Scope::parse(&coordinate, None).unwrap());
    log.ingest_all(events.iter());
    assert!(
        log.all()
            .iter()
            .any(|i| matches!(i, Item::Message(m) if m.content == "gm from the walk"))
    );
    let _ = REACTION_KIND;

    walk.click(zap());
    walk.shot("6-zap-sheet");
    walk.click(zap_custom());
    walk.app.ui.field_mut(zap_amount()).clear();
    walk.type_into(zap_amount(), &SPEC_INVOICE_SATS.to_string());
    walk.click(zap_pay());
    walk.until("the invoice", |a| {
        matches!(a.chat.zap.state, ZapState::Invoice { .. })
    });
    walk.shot("7-invoice");
    walk.click(zap_close());
    if walk.app.ui.tree.find(share()).is_some() {
        walk.click(share());
        walk.shot("8-share-menu");
        walk.click(item(0));
        walk.shot("9-share-compose");
        walk.click(share_send());
        walk.until("the shared note", |_| {
            let notes = Command::new("nak")
                .args(["req", "-k", "1", &urls[0]])
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let notes = String::from_utf8_lossy(&notes.stdout).into_owned();
            notes.contains("https://zap.stream/naddr1") && notes.contains(&coordinate)
        });
    }
    let paths = stub.join().unwrap();
    assert!(paths[1].contains("nostr="), "{paths:?}");
    assert!(paths[1].contains(&format!("amount={}", SPEC_INVOICE_SATS * 1000)));
    let _ = Arc::new(0);
}

#[test]
fn walk_send_react_and_zap_against_a_local_relay_and_lnurl_stub() {
    need_file(SOFTWARE_ICD, "a software Vulkan driver");
    need("nak");
    need("python3");
    let out = match std::env::var("ZAP_GLASS_WALK_DIR") {
        Ok(d) => std::path::PathBuf::from(d),
        Err(_) => tempfile::tempdir().unwrap().keep(),
    };
    std::fs::create_dir_all(&out).unwrap();
    for (w, h, offset) in SIZES {
        walk(w, h, offset, &out);
    }
}
