mod common;

use common::need;

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{LocalRelay, loopback_only};
use glasswork::Renderer;
use glasswork::core::input::{Button, Event as Input, Point};
use nostr::event::{Event, EventBuilder, FinalizeEvent, IntoEventBuilder, Kind, Tag};
use nostr::key::Keys;
use nostr::nips::nip57::ZapRequestData;
use nostr::types::{RelayUrl, Timestamp};
use zap_glass::app::{App, STILL_SETTLE_FRAMES, StillView};
use zap_glass::auth::Auth;
use zap_glass::browse::Social;
use zap_glass::loader::{Need, Setup, unix_now};
use zap_glass::relations;
use zap_glass::screen::{self, PAGE_NAMES, Page, ThumbSource, View};
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;
use zap_glass::window;

const DEADLINE: Duration = Duration::from_secs(30);
const WAIT: Duration = Duration::from_secs(5);
const WIDE: (u32, u32) = (1280, 800);
const NARROW: (u32, u32) = (390, 844);

struct World {
    events: Vec<Event>,
    viewer: Keys,
    host: Keys,
    picture: String,
}

fn tag(parts: &[&str]) -> Tag {
    Tag::parse(parts.iter().copied()).unwrap()
}

fn sign(keys: &Keys, b: EventBuilder, at: u64) -> Event {
    b.custom_created_at(Timestamp::from_secs(at))
        .finalize(keys)
        .unwrap()
}

fn world(images: &str) -> World {
    let now = unix_now() - 60;
    let (viewer, host, other, zapper, maker) = (
        Keys::generate(),
        Keys::generate(),
        Keys::generate(),
        Keys::generate(),
        Keys::generate(),
    );
    let picture = format!("{images}/face.png");
    let profile = |k: &Keys, name: &str| {
        sign(
            k,
            EventBuilder::new(
                Kind::Metadata,
                format!(r#"{{"display_name":"{name}","picture":"{picture}"}}"#),
            ),
            now,
        )
    };
    let stream = |k: &Keys, d: &str, title: &str, topic: &str| {
        sign(
            k,
            EventBuilder::new(Kind::Custom(30311), "").tags([
                tag(&["d", d]),
                tag(&["title", title]),
                tag(&["status", "live"]),
                tag(&["t", topic]),
                tag(&["image", "https://127.0.0.1:1/thumb.png"]),
                tag(&["streaming", "https://stream.invalid/live.m3u8"]),
                tag(&["current_participants", "7"]),
            ]),
            now,
        )
    };
    let video = |kind: u16, title: &str| {
        sign(
            &maker,
            EventBuilder::new(Kind::Custom(kind), "").tags([
                tag(&["title", title]),
                tag(&["image", "https://127.0.0.1:1/video.png"]),
            ]),
            now,
        )
    };
    let coordinate = format!("30311:{}:radio", host.public_key().to_hex());
    let request = ZapRequestData::new(
        host.public_key(),
        [RelayUrl::parse("ws://127.0.0.1:1").unwrap()],
    )
    .message("nice")
    .amount(21_000)
    .into_event_builder()
    .finalize(&zapper)
    .unwrap();
    let receipt = EventBuilder::new(Kind::ZapReceipt, "").tags([
        tag(&["p", &host.public_key().to_hex()]),
        tag(&["a", &coordinate]),
        tag(&["description", &serde_json::to_string(&request).unwrap()]),
    ]);
    let events = vec![
        stream(&host, "radio", "Music radio hour", "music"),
        stream(&other, "art", "Painting live", "art"),
        profile(&host, "Hosty"),
        profile(&other, "Otto"),
        profile(&zapper, "Zed"),
        profile(&maker, "Maker"),
        profile(&viewer, "Me"),
        sign(&zapper, receipt, now),
        sign(
            &viewer,
            EventBuilder::new(Kind::ContactList, "")
                .tags([tag(&["p", &host.public_key().to_hex()])]),
            now,
        ),
        sign(
            &zapper,
            EventBuilder::new(Kind::Custom(1311), "hello").tags([tag(&["a", &coordinate])]),
            now,
        ),
        video(21, "A long video"),
        video(22, "A short one"),
        sign(
            &maker,
            EventBuilder::new(
                Kind::Custom(31990),
                r#"{"name":"Made up","website":"https://127.0.0.1:1/api/v1"}"#,
            )
            .tags([
                tag(&["d", "made-up"]),
                tag(&["k", "30311"]),
                tag(&["i", "api:zap-stream"]),
            ]),
            now,
        ),
        sign(
            &zapper,
            EventBuilder::new(Kind::Custom(31989), "good").tags([
                tag(&["d", "30311"]),
                tag(&[
                    "a",
                    &format!("31990:{}:made-up", maker.public_key().to_hex()),
                ]),
            ]),
            now,
        ),
    ];
    World {
        events,
        viewer,
        host,
        picture,
    }
}

struct Images {
    child: std::process::Child,
    base: String,
}

impl Drop for Images {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn image_server(dir: &Path) -> Images {
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([200, 90, 40, 255]));
    img.save(dir.join("face.png")).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let child = std::process::Command::new("python3")
        .args([
            "-m",
            "http.server",
            &port.to_string(),
            "--bind",
            "127.0.0.1",
        ])
        .arg("--directory")
        .arg(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + DEADLINE;
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < until, "image server did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    Images {
        child,
        base: format!("http://127.0.0.1:{port}"),
    }
}

struct Window {
    app: App,
    r: Renderer,
    size: (u32, u32),
    cache: tempfile::TempDir,
}

impl Window {
    fn open(relays: Vec<String>, viewer: Option<&Keys>, size: (u32, u32)) -> Window {
        loopback_only(&relays);
        let auth = Auth::new(Box::new(MemoryStore::default()));
        if let Some(k) = viewer {
            auth.login_local(k).unwrap();
        }
        let controller = Controller::new(auth, WAIT, WAIT, relays.clone()).unwrap();
        let cache = tempfile::tempdir().unwrap();
        let mut opts = window::Options {
            theme: "zap_stream".to_string(),
            accent: "#ffb000".to_string(),
            settings: None,
            scale_override: Some(1.0),
            software: true,
            size: Some(size),
            frames: None,
            seconds: None,
            controller: Some(controller),
            loader: Some(Setup {
                relays: relays.clone(),
                search_relays: relays,
                provider_relays: Vec::new(),
                wait: WAIT,
                cache: Default::default(),
            }),
            image_cache: cache.path().to_path_buf(),
            page: None,
        };
        let app = window::app(&mut opts).unwrap();
        let (gpu, _) = zap_glass::gpu::open(true).unwrap();
        Window {
            app,
            r: Renderer::new(gpu).unwrap(),
            size,
            cache,
        }
    }

    fn frame(&mut self) {
        self.app.drive(&[], 1.0 / 60.0, &mut self.r);
        let p = self
            .app
            .paint(self.size.0 as f32, self.size.1 as f32, Some(&mut self.r));
        self.r.render(&p).unwrap();
    }

    fn tap(&mut self, id: glasswork::widgets::Id) {
        let ui = &self.app.ui;
        let node = ui.tree.find(id).expect("control shown") as usize;
        let (x, y) = ui.tree.nodes[node].rect.center();
        let button = |down| Input::PointerButton {
            button: Button::Left,
            down,
        };
        for e in [
            Input::PointerMoved(Point { x, y }),
            button(true),
            button(false),
        ] {
            self.app.drive(&[e], 1.0 / 60.0, &mut self.r);
            self.frame();
        }
    }

    fn until(&mut self, what: &str, cond: impl Fn(&App) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.frame();
            if cond(&self.app) {
                break;
            }
            assert!(
                Instant::now() < end,
                "timed out waiting for {what}, on {:?}, failures {:?}",
                self.app.page(),
                self.app.view.failures
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..STILL_SETTLE_FRAMES {
            self.frame();
        }
    }
}

fn shown(app: &App, id: glasswork::widgets::Id) -> bool {
    app.ui.tree.find(id).is_some()
}

fn loaded(app: &App) -> bool {
    let need = Need::of(app.page());
    app.loader
        .as_ref()
        .is_some_and(|l| l.latest().settled(&need))
}

fn thumb_urls(app: &App) -> Vec<String> {
    let tree = &app.ui.tree;
    let pictures = tree
        .nodes
        .iter()
        .filter(|n| n.kind == glasswork::widgets::Kind::Picture)
        .map(|n| tree.node_text(n).to_string());
    app.thumbs
        .iter()
        .filter_map(|t| match &t.source {
            ThumbSource::Stream(url) | ThumbSource::Avatar { url, .. } => url.clone(),
            _ => None,
        })
        .chain(pictures)
        .collect()
}

impl World {
    fn clip(&self, kind: u16) -> String {
        let video = self.events.iter().find(|e| e.kind.as_u16() == kind);
        video.expect("a video").id.to_hex()
    }
}

fn cards(app: &App) -> usize {
    (0..10).filter(|i| shown(app, screen::card(*i))).count()
}

fn titles(app: &App) -> Vec<String> {
    app.view
        .sections()
        .into_iter()
        .flat_map(|(_, s)| s)
        .map(|s| s.title)
        .collect()
}

fn check_page(win: &mut Window, world: &World, name: &str) {
    let host = world.host.public_key().to_hex();
    let stream_id = |app: &App| {
        app.view
            .streams
            .iter()
            .find(|s| s.host == host)
            .map(|s| s.id.clone())
            .unwrap()
    };
    let arg = match name {
        "category" => Some("music".to_string()),
        "tag" => Some("art".to_string()),
        "search" => Some("radio".to_string()),
        "stream" | "summary" | "popout" => Some(stream_id(&win.app)),
        "profile" => Some(host.clone()),
        "video" => Some(world.clip(21)),
        "short" => Some(world.clip(22)),
        _ => None,
    };
    let page = Page::parse(name, arg.as_deref()).unwrap();
    win.app.open(page.clone());
    win.until(name, loaded);
    let app = &win.app;
    assert!(!app.view.loading, "{name}");
    assert!(app.view.failures.is_empty(), "{:?}", app.view.failures);
    assert!(app.view.streams.len() == 2, "{name}");
    match page {
        Page::Home | Page::Streams => {
            assert!(cards(app) >= 1, "{name} shows no stream cards");
            assert!(shown(app, screen::featured()), "{name} has no featured");
            assert!(titles(app).contains(&"Painting live".to_string()));
            assert!(thumb_urls(app).iter().any(|u| u.ends_with("/thumb.png")));
            if zap_glass::home::has_side(app.view.size_dp.0) {
                assert!(thumb_urls(app).contains(&world.picture));
            } else {
                win.app.shell.flyout = true;
                win.until("drawer", |a| shown(a, screen::follow_row(0)));
                assert!(thumb_urls(&win.app).contains(&world.picture));
                win.app.shell.flyout = false;
                win.until("drawer closed", |a| !shown(a, screen::drawer_close()));
            }
        }
        Page::Category(_) | Page::Search(_) => {
            assert_eq!(titles(app), ["Music radio hour"], "{name}");
            assert_eq!(cards(app), 1, "{name}");
        }
        Page::Tag(_) => {
            assert_eq!(titles(app), ["Painting live"], "{name}");
            assert_eq!(cards(app), 1, "{name}");
        }
        Page::CategoryIndex => assert!(shown(app, screen::tile(0))),
        Page::Videos | Page::Shorts => {
            win.app.show(StillView::AllVideos);
            win.until("all videos", |a| shown(a, screen::video_card(0)));
            let app = &win.app;
            assert!(shown(app, screen::video_card(0)), "{name} has no videos");
            assert_eq!(app.view.videos(page == Page::Shorts).len(), 1, "{name}");
            assert!(thumb_urls(app).iter().any(|u| u.ends_with("/video.png")));
            assert!(thumb_urls(app).contains(&world.picture));
        }
        Page::Video(_) | Page::Short(_) => {
            let video = app.clip().expect("the video from the relay");
            assert!(video.title.len() > 1, "{name}");
            let state = |a: &App| a.watch.as_ref().map(|w| w.state.phase.name());
            win.until("a reason not to play", |a| state(a) == Some("failed"));
        }
        Page::Stream(_) => {
            win.until("chat message", |a| !a.chat.log.is_empty());
            let host_row = zap_glass::home::has_side(win.app.view.size_dp.0);
            let zapper_shown = !win.app.chat.top_zappers().is_empty();
            assert_eq!(
                thumb_urls(&win.app).contains(&world.picture),
                host_row || zapper_shown
            );
            assert_eq!(win.app.view.social.name(&host), "Hosty");
        }
        Page::Summary(_) => {
            win.until("summary chat", |a| !a.chat.log.is_empty());
            win.until("summary stats", |a| {
                a.ui.tree.text.contains("Chat messages")
            });
            assert!(win.app.chat.log.messages().count() > 0);
        }
        Page::Popout(_) => {
            win.until("popout chat", |a| !a.chat.log.is_empty());
            assert!(shown(&win.app, zap_glass::stream_page::chat()));
            assert!(!shown(&win.app, zap_glass::screen::logo()));
        }
        Page::Account | Page::AccountProfile => {
            win.until("account", |a| !a.account.profile.picture.is_empty());
            assert_eq!(win.app.account.profile.picture, world.picture);
        }
        Page::Live | Page::LiveIntro(_) => assert!(app.live.signed_in),
        Page::Providers => {
            win.until("recommendation", |a| {
                a.view
                    .social
                    .providers
                    .iter()
                    .any(|p| !p.recommendations.is_empty())
            });
            assert!(shown(&win.app, zap_glass::providers_page::owner_picture(0)));
            assert!(thumb_urls(&win.app).contains(&world.picture));
        }
        Page::Download => assert!(shown(app, zap_glass::download_page::store_plate(0))),
        Page::Doc(_) => assert!(shown(app, screen::list())),
        Page::Widgets => assert!(shown(app, screen::list())),
        Page::Upload => assert!(shown(app, zap_glass::upload_page::manage())),
        Page::NotFound => assert!(shown(app, zap_glass::screen::back_streams())),
        Page::Profile(_) => {
            win.until("profile", |a| {
                shown(a, zap_glass::profile_page::live())
                    && shown(a, zap_glass::profile_page::supporter(0))
                    && a.view.social.picture(&host).is_some()
            });
        }
    }
}

fn check_data(app: &App, world: &World) {
    let host = world.host.public_key().to_hex();
    let View {
        links: _,
        page: _,
        streams,
        now,
        tile_w,
        loading,
        failures,
        unreachable,
        size_dp,
        keyboard_dp: _,
        social,
        theme: _,
        previewing: _,
        settling: _,
        avatar: _,
        signed_in: _,
        grown_up: _,
        hovered: _,
        lists: _,
        clip_playing: _,
        tr: _,
        toasts: _,
    } = app.view.clone();
    assert_eq!(streams.len(), 2);
    assert!(now + 60 > unix_now() && tile_w > 0.0 && size_dp.0 > 0.0);
    assert!(!loading && !unreachable && failures.is_empty());
    let Social {
        zaps,
        people,
        follows,
        signed_in,
        videos,
        clips,
        talk: _,
        viewer: _,
        providers,
    } = social;
    let coordinate = format!("30311:{host}:radio");
    assert_eq!(zaps.sats(&coordinate), 21);
    assert_eq!(zaps.rows(&coordinate).len(), 1);
    let zapper = zaps.rows(&coordinate)[0].sender.clone().unwrap();
    assert_eq!(people[&zapper].name, "Zed");
    assert_eq!(people[&host].name, "Hosty");
    assert_eq!(follows.into_iter().collect::<Vec<_>>(), [host]);
    assert!(signed_in);
    assert!(clips.is_empty());
    assert_eq!(videos.len(), 2);
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0].recommendations.len(), 1);
    assert!(videos.iter().all(|v| people.contains_key(&v.host)));
}

fn relay_with(events: &[Event]) -> (LocalRelay, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    for e in events {
        writeln!(
            f,
            "{}",
            serde_json::to_string(&zap_glass::fetch::raw(e)).unwrap()
        )
        .unwrap();
    }
    (LocalRelay::start(Some(f.path())), f)
}

#[test]
fn a_click_on_follow_publishes_the_list_and_the_button_turns_to_unfollow() {
    need("nak");
    let other = Keys::generate();
    let me = Keys::generate();
    let (relay, _file) = relay_with(&[]);
    let page = Page::Profile(other.public_key().to_hex());
    let mut win = Window::open(vec![relay.url.clone()], Some(&me), (1280, 800));
    win.app.open(page);
    win.until("follow button", |a| {
        a.view.social.viewer.is_some() && shown(a, relations::follow())
    });
    win.tap(relations::follow());
    win.until("new list prompt", |a| shown(a, relations::list_create()));
    win.tap(relations::list_create());
    let target = other.public_key().to_hex();
    win.until("followed", |a| {
        a.view.lists.following(&target, &a.view.social.follows)
            && a.view.social.follows.contains(&target)
    });
    win.tap(relations::mute());
    win.until("new mute list prompt", |a| {
        shown(a, relations::list_create())
    });
    win.tap(relations::list_create());
    win.until("muted in chat", |a| a.chat.log.is_muted(&target));
}

fn every_page(size: (u32, u32)) {
    need("nak");
    let dir = tempfile::tempdir().unwrap();
    let server = image_server(dir.path());
    let world = world(&server.base);
    let (relay, _file) = relay_with(&world.events);
    let mut win = Window::open(vec![relay.url.clone()], Some(&world.viewer), size);
    win.until("home", |a| loaded(a) && cards(a) > 0);
    assert!(
        win.app.view.social.videos.is_empty(),
        "videos are only loaded when their page opens"
    );
    let mut names: Vec<&str> = PAGE_NAMES.to_vec();
    names.sort_by_key(|n| *n != "home");
    for name in names {
        check_page(&mut win, &world, name);
    }
    win.app.open(Page::Home);
    win.until("home again", loaded);
    check_data(&win.app, &world);
    if size == WIDE {
        assert!(shown(&win.app, screen::zap_panel()), "no zapped panel");
        assert!(shown(&win.app, screen::follow_row(0)), "no following list");
    }
    let file = win
        .cache
        .path()
        .join(zap_glass::images::file_name(&world.picture));
    win.until("avatar in the cache", |_| file.exists());
    assert!(win.app.images.as_ref().unwrap().bytes() > 0);
}

#[test]
fn the_window_shows_relay_data_on_every_page_at_desktop_width() {
    every_page(WIDE);
}

#[test]
fn the_window_shows_relay_data_on_every_page_at_phone_width() {
    every_page(NARROW);
}

#[test]
fn a_stream_update_keeps_the_open_stream_and_changes_its_card() {
    need("nak");
    let world = world("http://127.0.0.1:1");
    let (relay, _file) = relay_with(&world.events);
    let mut win = Window::open(vec![relay.url.clone()], None, WIDE);
    win.until("home", |a| loaded(a) && cards(a) > 0);
    let host = world.host.public_key().to_hex();
    let id = win
        .app
        .view
        .streams
        .iter()
        .find(|s| s.host == host)
        .unwrap()
        .id
        .clone();
    win.app.open(Page::Stream(id.clone()));
    let update = sign(
        &world.host,
        EventBuilder::new(Kind::Custom(30311), "").tags([
            tag(&["d", "radio"]),
            tag(&["title", "Music radio, second hour"]),
            tag(&["status", "live"]),
            tag(&["streaming", "https://stream.invalid/live.m3u8"]),
        ]),
        unix_now(),
    );
    let rt = tokio::runtime::Runtime::new().unwrap();
    let sent = rt
        .block_on(zap_glass::chat_net::publish(
            std::slice::from_ref(&relay.url),
            &update,
            WAIT,
        ))
        .unwrap();
    assert!(sent.iter().all(|p| p.ok), "{sent:?}");
    win.until("the new title", |a| {
        a.view
            .streams
            .iter()
            .any(|s| s.title == "Music radio, second hour")
    });
    let s = win
        .app
        .view
        .streams
        .iter()
        .find(|s| s.host == host)
        .unwrap();
    assert_eq!(s.id, id);
    assert_eq!(win.app.view.streams.len(), 2);
}

#[test]
fn an_empty_relay_ends_in_the_empty_state() {
    need("nak");
    let relay = LocalRelay::start(None);
    let mut win = Window::open(vec![relay.url.clone()], None, NARROW);
    assert!(win.app.view.loading);
    win.until("empty home", loaded);
    assert!(!win.app.view.loading && !win.app.view.unreachable);
    assert!(win.app.view.failures.is_empty() && win.app.view.streams.is_empty());
}

fn lines(app: &App) -> Vec<String> {
    let tree = &app.ui.tree;
    tree.nodes
        .iter()
        .map(|n| tree.node_text(n).to_string())
        .collect()
}

#[test]
fn a_partly_failed_load_shows_no_relay_error() {
    need("nak");
    let relay = LocalRelay::start(None);
    let dead = "ws://127.0.0.1:1".to_string();
    let mut win = Window::open(vec![relay.url.clone(), dead.clone()], None, NARROW);
    let id = Keys::generate().public_key().to_hex();
    for name in PAGE_NAMES {
        let arg = match name {
            "category" => Some("music"),
            "tag" => Some("art"),
            "search" => Some("radio"),
            "stream" | "summary" | "popout" | "profile" | "video" | "short" => Some(id.as_str()),
            "doc" => Some("tos"),
            _ => None,
        };
        let page = Page::parse(name, arg).unwrap();
        win.app.open(page);
        win.until(name, loaded);
        assert!(!win.app.view.unreachable, "{name}");
        let raw: Vec<String> = lines(&win.app)
            .into_iter()
            .filter(|t| t.contains("Could not load") || t.contains(&dead))
            .filter(|_| !matches!(name, "account" | "widgets"))
            .collect();
        assert!(raw.is_empty(), "{name}: {raw:?}");
    }
}

#[test]
fn a_load_every_relay_failed_says_so_once() {
    let dead = "ws://127.0.0.1:1".to_string();
    let mut win = Window::open(vec![dead.clone()], None, NARROW);
    for page in [
        Page::Home,
        Page::Streams,
        Page::Videos,
        Page::Shorts,
        Page::CategoryIndex,
        Page::Category("music".to_string()),
        Page::Tag("art".to_string()),
        Page::Search("x".to_string()),
    ] {
        win.app.open(page.clone());
        win.until("error state", loaded);
        assert!(win.app.view.unreachable && !win.app.view.loading);
        assert_eq!(win.app.view.failures.len(), 1);
        assert_eq!(win.app.view.failures[0].0, dead);
        assert!(!win.app.view.failures[0].1.is_empty());
        let said: Vec<String> = lines(&win.app)
            .into_iter()
            .filter(|t| t.contains("Could not load") || t.contains(&dead))
            .collect();
        assert_eq!(said, ["Could not load from any relay"], "{page:?}");
    }
}
