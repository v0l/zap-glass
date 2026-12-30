#[path = "common/scripted.rs"]
mod scripted;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nostr::nips::nip57::ZapRequestData;
use nostr::prelude::*;
use scripted::{Manner, ScriptedRelay};
use zap_glass::account_screen::{AccountScreen, Intent};
use zap_glass::auth::Auth;
use zap_glass::chat::{ChatLog, Scope};
use zap_glass::chat_net::ChatFeed;
use zap_glass::clipboard::MemorySink;
use zap_glass::dashboard_editor::EditorIntent;
use zap_glass::event_cache::EventCache;
use zap_glass::live_screen::{LiveIntent, LiveScreen};
use zap_glass::loader::{Loader, Need, Setup, Snapshot, unix_now};
use zap_glass::relations::MyLists;
use zap_glass::session::Controller;
use zap_glass::upload_page::UploadState;
use zap_glass::vault::MemoryStore;

const WAIT: Duration = Duration::from_secs(10);
const PROMPT: Duration = Duration::from_secs(2);

fn tag(parts: &[&str]) -> Tag {
    Tag::parse(parts.iter().copied()).unwrap()
}

struct World {
    events: Vec<Event>,
    me: Keys,
    host: String,
    fan: String,
    pest: String,
    stream: String,
    video: String,
    note: String,
    short: String,
    scope: Scope,
}

fn world() -> World {
    let (me, host, fan) = (Keys::generate(), Keys::generate(), Keys::generate());
    let now = unix_now();
    let mut events = Vec::new();
    let mut add = |keys: &Keys, kind: u16, content: &str, tags: Vec<Tag>| {
        let e = EventBuilder::new(Kind::from(kind), content)
            .tags(tags)
            .custom_created_at(Timestamp::from_secs(now - 60))
            .finalize(keys)
            .unwrap();
        events.push(e.clone());
        e.id.to_hex()
    };
    let hex = |k: &Keys| k.public_key().to_hex();
    let live = |d: &str| {
        vec![
            tag(&["d", d]),
            tag(&["title", "Radio hour"]),
            tag(&["status", "live"]),
            tag(&["t", "music"]),
            tag(&["t", "internal:gaming"]),
            tag(&["streaming", "https://stream.invalid/live.m3u8"]),
        ]
    };
    add(&host, 30311, "", live("radio"));
    add(&me, 30311, "", live("mine"));
    let coordinate = format!("30311:{}:radio", hex(&host));
    for (keys, name) in [(&host, "Hosty"), (&fan, "Fan"), (&me, "Me")] {
        add(keys, 0, &format!(r#"{{"name":"{name}"}}"#), Vec::new());
    }
    let zap = |about: Tag| {
        let request = ZapRequestData::new(
            host.public_key(),
            [RelayUrl::parse("ws://127.0.0.1:1").unwrap()],
        )
        .amount(21_000)
        .into_event_builder()
        .finalize(&fan)
        .unwrap();
        vec![
            tag(&["p", &hex(&host)]),
            about,
            tag(&["description", &request.as_json()]),
        ]
    };
    add(&fan, 9735, "", zap(tag(&["a", &coordinate])));
    let film = |title: &str| {
        vec![
            tag(&["title", title]),
            tag(&["url", "https://127.0.0.1:1/film.mp4"]),
        ]
    };
    let video = add(&host, 21, "", film("A film"));
    add(&fan, 21, "", film("Another film"));
    let short = add(&host, 22, "", film("A short"));
    let note = add(&fan, 1, "nice film", vec![tag(&["e", &video])]);
    add(&me, 1, "I agree", vec![tag(&["e", &note])]);
    add(&fan, 7, "+", vec![tag(&["e", &video])]);
    add(&fan, 7, "+", vec![tag(&["e", &short])]);
    add(
        &fan,
        1313,
        "",
        vec![
            tag(&["p", &hex(&host)]),
            tag(&["r", "https://127.0.0.1:1/clip.mp4"]),
        ],
    );
    add(
        &host,
        31990,
        r#"{"name":"Made up","website":"https://127.0.0.1:1/api/v1"}"#,
        vec![
            tag(&["d", "made-up"]),
            tag(&["k", "30311"]),
            tag(&["i", "api:zap-stream"]),
        ],
    );
    let provider = format!("31990:{}:made-up", hex(&host));
    add(
        &fan,
        31989,
        "good",
        vec![tag(&["d", "30311"]), tag(&["a", &provider])],
    );
    let message = add(&fan, 1311, "hello", vec![tag(&["a", &coordinate])]);
    add(&me, 7, "+", vec![tag(&["e", &message])]);
    add(
        &host,
        30030,
        "",
        vec![
            tag(&["d", "pack"]),
            tag(&["emoji", "wave", "https://127.0.0.1:1/wave.png"]),
        ],
    );
    add(&me, 3, "", vec![tag(&["p", &hex(&host)])]);
    let pest = hex(&Keys::generate());
    add(&me, 10000, "", vec![tag(&["p", &pest])]);
    add(
        &me,
        10063,
        "",
        vec![tag(&["server", "https://media.example"])],
    );
    add(&me, 9041, "New mic", vec![tag(&["amount", "1000"])]);
    let price = add(&host, 1009, "", Vec::new());
    assert!(!price.is_empty());
    World {
        me,
        fan: hex(&fan),
        pest,
        stream: coordinate.clone(),
        video,
        note,
        short,
        scope: Scope::parse(&coordinate, None).unwrap(),
        host: hex(&host),
        events,
    }
}

fn stub_api(from: &Keys) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let request = EventBuilder::new(Kind::ZapRequest, "thanks")
        .finalize(from)
        .unwrap();
    let history = serde_json::json!({
        "items": [{"created": 1, "type": 0, "amount": 5.0, "desc": request.as_json()}],
        "page": 0, "page_size": 1
    });
    let account = serde_json::json!({
        "endpoints": [], "balance": 5, "forwards": [], "details": null, "has_nwc": false,
        "tos": {"accepted": true, "link": "l"}
    });
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = vec![0u8; 16384];
            let n = stream.read(&mut buf).unwrap_or_default();
            let text = String::from_utf8_lossy(&buf[..n]).into_owned();
            let line = text.lines().next().unwrap_or_default();
            let body = if line.contains("/history") {
                &history
            } else {
                &account
            }
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

type Found = Box<dyn FnMut() -> bool>;
type Start<'a> = Box<dyn FnOnce() -> Found + 'a>;

fn loading(
    relays: &[String],
    cache: &EventCache,
    viewer: Option<&str>,
    need: Need,
    shown: impl Fn(&Snapshot) -> bool + 'static,
) -> Found {
    let mut loader = Loader::start(Setup {
        relays: relays.to_vec(),
        search_relays: relays.to_vec(),
        provider_relays: Vec::new(),
        wait: WAIT,
        cache: cache.clone(),
    })
    .unwrap();
    loader.set_viewer(viewer.map(str::to_string));
    loader.need(need);
    Box::new(move || {
        loader.poll();
        shown(loader.latest())
    })
}

fn chatting(
    relays: &[String],
    cache: &EventCache,
    w: &World,
    shown: impl Fn(&ChatLog) -> bool + 'static,
) -> Found {
    let me = w.me.public_key().to_hex();
    let feed = ChatFeed::start(
        relays.to_vec(),
        w.scope.clone(),
        Some(me),
        WAIT,
        cache.clone(),
    )
    .unwrap();
    let mut log = ChatLog::new(w.scope.clone());
    Box::new(move || {
        log.ingest_all(feed.drain().iter());
        shown(&log)
    })
}

fn signed_in(relays: &[String], cache: &EventCache, w: &World) -> Controller {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    auth.login_local(&w.me).unwrap();
    let mut c = Controller::new(auth, WAIT, WAIT, relays.to_vec()).unwrap();
    c.use_cache(cache.clone());
    let fan = w.events.iter().find(|e| e.pubkey.to_hex() == w.fan);
    assert!(fan.is_some());
    c.configure_live_with(&stub_api(&w.me), WAIT, Arc::new(MemorySink::default()));
    c
}

fn dashboard(
    c: Controller,
    intent: Option<LiveIntent>,
    shown: impl Fn(&LiveScreen) -> bool + 'static,
) -> Found {
    let mut screen = LiveScreen::default();
    screen.intents.extend(intent);
    Box::new(move || {
        c.pump_live(&mut screen);
        shown(&screen)
    })
}

struct Probe<'a> {
    screen: &'static str,
    reads: &'static [&'static str],
    start: Start<'a>,
}

fn probes<'a>(relays: &'a [String], cache: &'a EventCache, w: &'a World) -> Vec<Probe<'a>> {
    let me = w.me.public_key().to_hex();
    let (host, fan, stream) = (&w.host, &w.fan, &w.stream);
    let (video, note, short) = (&w.video, &w.note, &w.short);
    let mut all: Vec<Probe<'a>> = Vec::new();

    let viewer = me.clone();
    let mut load = |screen, reads, need: Need, shown: Box<dyn Fn(&Snapshot) -> bool>| {
        let viewer = viewer.clone();
        let start: Start<'a> = Box::new(move || loading(relays, cache, Some(&viewer), need, shown));
        all.push(Probe {
            screen,
            reads,
            start,
        });
    };
    let gaming = Need::of(&zap_glass::screen::Page::Category("gaming".into()));
    let about = |id: &String| Need::Video(id.clone());
    load(
        "home streams",
        &["Live"],
        Need::Live,
        Box::new(|s| !s.streams.is_empty()),
    );
    let h = host.clone();
    load(
        "home names",
        &["People"],
        Need::Live,
        Box::new(move |s| s.social.name(&h) == "Hosty"),
    );
    let c = stream.clone();
    load(
        "home zaps",
        &["Zaps"],
        Need::Live,
        Box::new(move |s| s.social.zaps.sats(&c) == 21),
    );
    let h = host.clone();
    load(
        "follows",
        &["Follows"],
        Need::Live,
        Box::new(move |s| s.social.follows.contains(&h)),
    );
    load(
        "browse a tag",
        &["Topic"],
        Need::Topic(vec!["music".into()]),
        Box::new(|s| !s.streams.is_empty()),
    );
    load(
        "category ranking",
        &["Ranking"],
        gaming,
        Box::new(|s| !s.social.zaps.is_empty()),
    );
    load(
        "search",
        &["Search"],
        Need::Search("radio".into()),
        Box::new(|s| !s.streams.is_empty()),
    );
    load(
        "profile",
        &["Profile"],
        Need::Profile(host.clone()),
        Box::new(|s| !s.social.clips.is_empty()),
    );
    load(
        "videos",
        &["Videos"],
        Need::Videos,
        Box::new(|s| !s.social.videos.is_empty()),
    );
    let v = video.clone();
    load(
        "video likes",
        &["Tallies"],
        Need::Videos,
        Box::new(move |s| !s.social.talk.echo(&[&v]).likes.is_empty()),
    );
    load(
        "shorts",
        &["Shorts"],
        Need::Shorts,
        Box::new(|s| s.social.videos.iter().any(|v| v.short)),
    );
    let k = short.clone();
    load(
        "one short",
        &["Watch"],
        Need::Short(short.clone()),
        Box::new(move |s| s.social.videos.iter().any(|v| v.key == k)),
    );
    let v = video.clone();
    load(
        "comments",
        &["Talk"],
        about(video),
        Box::new(move |s| !s.social.talk.comments(&[&v]).is_empty()),
    );
    let n = note.clone();
    load(
        "replies",
        &["Talk"],
        about(video),
        Box::new(move |s| !s.social.talk.comments(&[&n]).is_empty()),
    );
    let f = fan.clone();
    load(
        "more videos",
        &["Related"],
        about(video),
        Box::new(move |s| s.social.videos.iter().any(|v| v.host == f)),
    );
    load(
        "providers",
        &["Providers"],
        Need::Providers,
        Box::new(|s| !s.social.providers.is_empty()),
    );
    load(
        "recommendations",
        &["Recommendations"],
        Need::Providers,
        Box::new(|s| {
            let mut all = s.social.providers.iter();
            all.any(|p| !p.recommendations.is_empty())
        }),
    );

    let mut chat = |screen, shown: Box<dyn Fn(&ChatLog) -> bool>| {
        all.push(Probe {
            screen,
            reads: &["chat_net.rs follow"],
            start: Box::new(move || chatting(relays, cache, w, shown)),
        });
    };
    chat("chat history", Box::new(|l| l.messages().next().is_some()));
    let f = fan.clone();
    chat("chat names", Box::new(move |l| l.display_name(&f) == "Fan"));
    chat(
        "chat reactions",
        Box::new(|l| l.messages().any(|m| !l.reactions_for(&m.id).is_empty())),
    );
    chat("chat zaps", Box::new(|l| l.zaps().next().is_some()));
    chat(
        "chat emoji",
        Box::new(|l| l.emoji_pool().iter().any(|(name, _)| name == "wave")),
    );

    all.push(Probe {
        screen: "own profile",
        reads: &["session.rs load"],
        start: Box::new(move || {
            let c = signed_in(relays, cache, w);
            c.handle(Intent::Reload);
            let mut screen = AccountScreen::default();
            Box::new(move || {
                c.pump(&mut screen);
                screen.profile.name == "Me"
            })
        }),
    });

    let mut lists = |screen, shown: Box<dyn Fn(&MyLists) -> bool>| {
        let me = me.clone();
        all.push(Probe {
            screen,
            reads: &["lists.rs read"],
            start: Box::new(move || {
                let c = signed_in(relays, cache, w);
                let mut mine = MyLists::default();
                mine.adopt(Some(&me));
                c.read_lists(me);
                Box::new(move || {
                    c.list_replies().for_each(|reply| mine.take(reply));
                    shown(&mine)
                })
            }),
        });
    };
    let h = host.clone();
    lists(
        "own follows",
        Box::new(move |l| l.follows.as_ref().is_some_and(|f| f.contains(&h))),
    );
    let f = w.pest.clone();
    lists("own mutes", Box::new(move |l| l.mutes.contains(&f)));

    let mut board = |screen, reads, intent, shown: fn(&LiveScreen) -> bool| {
        all.push(Probe {
            screen,
            reads,
            start: Box::new(move || dashboard(signed_in(relays, cache, w), intent, shown)),
        });
    };
    board(
        "dashboard stream",
        &["live_session.rs follow_own_stream"],
        None,
        |s| s.current.is_some(),
    );
    board("wallet names", &["live_session.rs history"], None, |s| {
        s.wallet.names.values().any(|n| n == "Me")
    });
    board(
        "dashboard goals",
        &["dashboard_editor.rs goals"],
        Some(LiveIntent::Editor(EditorIntent::Goals)),
        |s| !s.editor.goals.is_empty(),
    );
    all.push(Probe {
        screen: "upload servers",
        reads: &["publish.rs read_servers"],
        start: Box::new(move || {
            let c = signed_in(relays, cache, w);
            let mut screen = UploadState::default();
            Box::new(move || {
                c.pump_upload(&mut screen, Some("me"));
                screen.server_urls() == ["https://media.example"]
            })
        }),
    });
    all
}

fn first_item(start: Start, limit: Duration) -> Option<Duration> {
    let started = Instant::now();
    let mut found = start();
    while started.elapsed() < limit {
        if found() {
            return Some(started.elapsed());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

fn late(probes: Vec<Probe>) -> Vec<(&'static str, Option<Duration>)> {
    let mut late = Vec::new();
    for p in probes {
        let took = first_item(p.start, WAIT);
        println!("{:<20} {took:?}", p.screen);
        if took.is_none_or(|t| t > PROMPT) {
            late.push((p.screen, took));
        }
    }
    late
}

#[test]
fn every_screen_shows_events_from_a_relay_that_never_ends_while_another_hangs() {
    zap_glass::tls::init_crypto();
    let w = world();
    let relays = [
        ScriptedRelay::start(Vec::new(), Manner::Hangs).url,
        ScriptedRelay::start(w.events.clone(), Manner::NeverEnds).url,
    ];
    let late = late(probes(&relays, &EventCache::none(), &w));
    assert!(late.is_empty(), "waited for a full response: {late:?}");
}

#[test]
fn every_screen_shows_what_it_held_before_when_no_relay_answers() {
    zap_glass::tls::init_crypto();
    let w = world();
    let dir = tempfile::tempdir().unwrap();
    let cache = EventCache::open(&dir.path().join("events.sqlite")).unwrap();
    for e in &w.events {
        cache.save(e);
    }
    let rt = tokio::runtime::Runtime::new().unwrap();
    while rt.block_on(cache.find(vec![Filter::new()])).len() < w.events.len() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let relays = [ScriptedRelay::start(Vec::new(), Manner::Hangs).url];
    let late = late(probes(&relays, &cache, &w));
    assert!(late.is_empty(), "held events were not shown: {late:?}");
}

#[test]
fn a_link_to_the_newest_version_opens_when_an_older_held_version_came_first() {
    let w = world();
    let newest = w.events.iter().find(|e| e.kind.as_u16() == 30311).unwrap();
    let shown = zap_glass::model::streams_from(&[zap_glass::fetch::raw(newest)]);
    let mut older = shown.clone();
    older[0].id = "0".repeat(64);
    let wanted = newest.id.to_hex();
    let mut app = zap_glass::app::App::with_view(
        zap_glass::app::look_named("zap_stream"),
        zap_glass::app::scale_for(1280.0, 800.0, 1.0),
        zap_glass::screen::Page::Stream(wanted.clone()),
        Vec::new(),
        unix_now(),
    );
    app.set_streams(older);
    app.set_streams(shown.clone());
    assert_eq!(app.view.streams[0].id, wanted);
    let mut later = shown;
    later[0].id = "1".repeat(64);
    app.set_streams(later);
    assert_eq!(app.view.streams[0].id, wanted, "an update closed the page");
}

#[test]
fn a_relay_slower_than_the_timeout_still_fills_names_in_when_they_come() {
    zap_glass::tls::init_crypto();
    let w = world();
    let wait = Duration::from_millis(300);
    let relays = [
        ScriptedRelay::start(w.events.clone(), Manner::Late(wait * 2)).url,
        ScriptedRelay::start(Vec::new(), Manner::Ends).url,
    ];
    let none = EventCache::none();
    let feed = ChatFeed::start(relays.to_vec(), w.scope.clone(), None, wait, none).unwrap();
    let mut log = ChatLog::new(w.scope.clone());
    let started = Instant::now();
    while log.display_name(&w.fan) != "Fan" {
        assert!(started.elapsed() < WAIT, "the late name was dropped");
        log.ingest_all(feed.drain().iter());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_relay_that_refuses_connections_and_allows_one_subscription_never_leaves_a_page_loading() {
    zap_glass::tls::init_crypto();
    let w = world();
    let relays = [
        ScriptedRelay::start(Vec::new(), Manner::Refuses).url,
        ScriptedRelay::start(w.events.clone(), Manner::Ends).url,
    ];
    let need = Need::Video(w.video.clone());
    let settled = need.clone();
    let mut done = loading(&relays, &EventCache::none(), None, need, move |s| {
        s.settled(&settled)
    });
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < WAIT * 2, "still loading");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut folders = vec![src.clone()];
    let mut found = Vec::new();
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|x| x == "rs") {
                let name = path.strip_prefix(&src).unwrap().to_string_lossy();
                found.push((name.into_owned(), std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    found
}

fn functions_with(text: &str, needle: &str) -> BTreeSet<String> {
    let mut inside = String::new();
    let mut found = BTreeSet::new();
    for line in text.lines() {
        if let Some((_, rest)) = line.split_once("fn ")
            && let Some((name, _)) = rest.split_once(['(', '<'])
        {
            inside = name.to_string();
        }
        if line.contains(needle) && !line.contains(&format!("fn {needle}")) {
            found.insert(inside.clone());
        }
    }
    found
}

const FIRST_ANSWER_IS_ENOUGH: [&str; 3] = [
    "media.rs upload_picture",
    "publish.rs first_servers",
    "dashboard_editor.rs btc_usd",
];

const NEEDS_THE_NEWEST_BEFORE_IT_WRITES: [&str; 3] = [
    "account.rs newest_everywhere",
    "dashboard_editor.rs newest_everywhere",
    "lists.rs publish",
];

const PRINTS_ONCE_FROM_THE_COMMAND_LINE: [&str; 2] =
    ["fetch.rs fetch_one", "fetch.rs read_filters"];

#[test]
fn every_nostr_read_in_the_source_has_a_screen_that_proves_it_streams() {
    let w = world();
    let probed: BTreeSet<&str> = probes(&[], &EventCache::none(), &w)
        .iter()
        .flat_map(|p| p.reads.iter().copied())
        .collect();
    let mut reads: BTreeSet<String> = BTreeSet::new();
    for (file, text) in sources() {
        for needle in ["feed::read(", "Feed::new("] {
            for function in functions_with(&text, needle) {
                reads.insert(format!("{file} {function}"));
            }
        }
        if file == "loader.rs" {
            let (_, rest) = text.split_once("pub enum Family {").unwrap();
            let (body, _) = rest.split_once('}').unwrap();
            let names = body.split(',').map(str::trim).filter(|n| !n.is_empty());
            reads.extend(names.map(str::to_string));
        }
    }
    reads.remove("hub.rs new");
    reads.remove("feed.rs read");
    let excused: BTreeSet<&str> = FIRST_ANSWER_IS_ENOUGH
        .into_iter()
        .chain(NEEDS_THE_NEWEST_BEFORE_IT_WRITES)
        .chain(PRINTS_ONCE_FROM_THE_COMMAND_LINE)
        .collect();
    let missing: Vec<&String> = reads
        .iter()
        .filter(|r| !probed.contains(r.as_str()) && !excused.contains(r.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "no screen proves these stream: {missing:?}"
    );
    let gone: Vec<&&str> = probed
        .iter()
        .chain(&excused)
        .filter(|r| !reads.contains(**r))
        .collect();
    assert!(gone.is_empty(), "listed but not in the source: {gone:?}");
}

#[test]
fn only_the_feed_reads_from_relays_and_nothing_blocks_on_all_of_them() {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (file, text) in sources() {
        for needle in [
            ".fetch_events(",
            ".stream_events(",
            ".and_wait(",
            ".subscribe(",
            ".count_events(",
            ".until_every_relay_ends(",
        ] {
            for function in functions_with(&text, needle) {
                found
                    .entry(needle.to_string())
                    .or_default()
                    .insert(format!("{file} {function}"));
            }
        }
    }
    let of = |needle: &str| found.get(needle).cloned().unwrap_or_default();
    for needle in [
        ".fetch_events(",
        ".stream_events(",
        ".and_wait(",
        ".count_events(",
    ] {
        assert!(of(needle).is_empty(), "{needle} blocks: {:?}", of(needle));
    }
    let subscribers = of(".subscribe(");
    assert!(
        subscribers.iter().all(|f| f.starts_with("feed.rs ")),
        "a read outside the feed: {subscribers:?}"
    );
    let allowed: BTreeSet<String> = [
        "account.rs newest_everywhere",
        "dashboard_editor.rs newest_everywhere",
        "fetch.rs read_filters",
    ]
    .map(str::to_string)
    .into();
    assert_eq!(of(".until_every_relay_ends("), allowed);
}
