mod support;

use std::time::Instant;

use glass_bench::core::SizeClass;
use glass_bench::core::input::{Event, Point};
use glass_bench::core::input::{KeyName, Mods};
use glass_bench::widgets::tree::BADGE;
use glass_bench::widgets::{FixedMeasure, Id};
use support::SIZES;
use zap_glass::account_screen::{SessionView, follows_list};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::browse::{Social, Video};
use zap_glass::chat::{ChatLog, Scope, WEB_APP_CHAT_LIMIT_ROWS};
use zap_glass::model::{RawEvent, Status, Stream};
use zap_glass::screen::{Page, card, list, video_card};

const NOW: u64 = 1_000_000;

fn stream(i: usize, status: Status) -> Stream {
    Stream {
        id: format!("s{status:?}{i}"),
        d: format!("d{i}"),
        host: format!("{i:064x}"),
        author: format!("{i:064x}"),
        goal: None,
        relays: Vec::new(),
        title: format!("radio music {i}"),
        summary: String::new(),
        image: Some(format!("https://example.invalid/{i}.jpg")),
        status,
        watching: Some(1),
        starts: NOW - 10,
        ends: 0,
        created_at: NOW - 10,
        tags: vec!["music".to_string()],
        playable: true,
        content_warning: false,
        streaming: None,
        recording: None,
    }
}

fn video(i: usize, short: bool) -> Video {
    Video {
        duration: Some(60),
        id: format!("v{i}"),
        host: format!("{i:064x}"),
        title: format!("clip {i}"),
        image: Some(format!("https://example.invalid/v{i}.jpg")),
        short,
        created_at: NOW - i as u64,
        tags: Vec::new(),
    }
}

#[derive(Clone, Copy, Debug)]
enum Member {
    Home,
    Streams,
    Category,
    Tag,
    SearchLive,
    SearchEnded,
    FollowingSection,
    Videos,
    Shorts,
    Follows,
}

const MEMBERS: [Member; 10] = [
    Member::Home,
    Member::Streams,
    Member::Category,
    Member::Tag,
    Member::SearchLive,
    Member::SearchEnded,
    Member::FollowingSection,
    Member::Videos,
    Member::Shorts,
    Member::Follows,
];

fn page(m: Member) -> Page {
    match m {
        Member::Home | Member::FollowingSection => Page::Home,
        Member::Streams => Page::Streams,
        Member::Category => Page::Category("music".into()),
        Member::Tag => Page::Tag("music".into()),
        Member::SearchLive | Member::SearchEnded => Page::Search("radio".into()),
        Member::Videos => Page::Videos,
        Member::Shorts => Page::Shorts,
        Member::Follows => Page::Account,
    }
}

fn fill(app: &mut App, m: Member, n: usize) {
    let mut social = Social::default();
    let mut streams = Vec::new();
    match m {
        Member::Videos | Member::Shorts => {
            let short = matches!(m, Member::Shorts);
            social.videos = (0..n).map(|i| video(i, short)).collect();
        }
        Member::Follows => {
            app.account.session = Some(SessionView {
                method: "a key".into(),
                npub: "npub1viewer".into(),
            });
            app.account.tab = 1;
            app.account.follows = (0..n).map(|i| format!("npub1follow{i}")).collect();
        }
        _ => {
            let status = if matches!(m, Member::SearchEnded) {
                Status::Ended
            } else {
                Status::Live
            };
            streams = (0..n).map(|i| stream(i, status)).collect();
            if matches!(m, Member::FollowingSection) {
                social.signed_in = true;
                social.follows = streams.iter().map(|s| s.host.clone()).collect();
            }
        }
    }
    app.set_streams(streams);
    app.set_social(social);
}

fn app(m: Member, w: f32, h: f32, n: usize) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page(m),
        Vec::new(),
        NOW,
    );
    fill(&mut app, m, n);
    if matches!(m, Member::Videos | Member::Shorts) {
        app.show(StillView::AllVideos);
    }
    settle(&mut app, 4);
    app
}

fn settle(app: &mut App, frames: usize) {
    let mut meas = FixedMeasure::default();
    for _ in 0..frames {
        app.frame(&[], 1.0 / 60.0, &mut meas);
    }
}

fn cost(app: &App) -> (usize, usize) {
    (app.ui.tree.nodes.len(), app.thumbs.len())
}

#[test]
fn what_is_built_does_not_depend_on_the_length_of_any_list() {
    let mut wrong = Vec::new();
    for (w, h, _) in SIZES {
        for m in MEMBERS {
            let small = cost(&app(m, w, h, 100));
            let large = cost(&app(m, w, h, 5000));
            let nodes = small.0.abs_diff(large.0);
            if nodes > 2 || small.1 != large.1 {
                wrong.push(format!(
                    "{m:?} at {w}: {small:?} with 100, {large:?} with 5000"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn scroll_id(m: Member) -> Id {
    match m {
        Member::Follows => follows_list(),
        _ => list(),
    }
}

fn wheel(app: &mut App, lines: f32) {
    let (w, h) = (app.ui.scale.width_dp, app.ui.scale.height_dp);
    let events = [
        Event::PointerMoved(Point {
            x: w / 2.0,
            y: h * 0.75,
        }),
        Event::Wheel {
            dx: 0.0,
            dy: -lines,
            lines: true,
            mods: Mods::default(),
        },
    ];
    let mut meas = FixedMeasure::default();
    app.frame(&events, 1.0 / 60.0, &mut meas);
}

fn scroll_to_end(app: &mut App, scroll: Id) {
    let mut last = -1.0;
    for _ in 0..4000 {
        for _ in 0..20 {
            wheel(app, 200.0);
        }
        settle(app, 60);
        let now = app.ui.offset(scroll);
        if (now - last).abs() < 0.5 {
            return;
        }
        last = now;
    }
    panic!("never reached the end");
}

fn built(app: &App, id: Id) -> bool {
    app.ui.tree.find(id).is_some()
}

#[test]
fn scrolling_to_the_end_reaches_the_last_item() {
    for (w, h, _) in [SIZES[0], SIZES[2]] {
        for (m, id) in [
            (Member::Shorts, video_card as fn(usize) -> Id),
            (Member::Videos, video_card),
            (Member::Streams, card),
        ] {
            let mut a = app(m, w, h, 1001);
            scroll_to_end(&mut a, scroll_id(m));
            assert!(built(&a, id(1000)), "{m:?} at {w}");
            let r = a.ui.responses.get(id(1000)).rect;
            assert!(r.h > 0.0 && r.bottom() <= h + 1.0, "{m:?} at {w}: {r:?}");
        }
        let mut a = app(Member::Follows, w, h, 1001);
        scroll_to_end(&mut a, follows_list());
        let drawn = a.ui.tree.text.contains("npub1follow1000");
        assert!(drawn, "the last follow is not drawn at {w}");
    }
}

#[test]
fn follow_rows_stay_one_line_apart() {
    for (w, h, _) in SIZES {
        let a = app(Member::Follows, w, h, 100);
        let tree = &a.ui.tree;
        let rows: Vec<f32> = tree
            .nodes
            .iter()
            .filter(|n| {
                let (from, len) = (n.text.0 as usize, n.text.1 as usize);
                tree.text[from..from + len].starts_with("npub1follow")
            })
            .map(|n| n.rect.y)
            .collect();
        let pitch = rows[1] - rows[0];
        assert!(pitch < 32.0, "{pitch} dp between follows at {w}");
    }
}

#[test]
fn the_scroll_position_stays_when_items_arrive() {
    let (w, h, _) = SIZES[0];
    let mut a = app(Member::Shorts, w, h, 200);
    for _ in 0..30 {
        wheel(&mut a, 3.0);
    }
    settle(&mut a, 90);
    let offset = a.ui.offset(list());
    assert!(offset > 100.0, "{offset}");
    let shown: Vec<Id> = a.thumbs.iter().map(|t| t.id).collect();
    fill(&mut a, Member::Shorts, 5000);
    settle(&mut a, 90);
    assert_eq!(a.ui.offset(list()), offset);
    assert_eq!(a.thumbs.iter().map(|t| t.id).collect::<Vec<_>>(), shown);
}

#[test]
fn the_keyboard_walks_down_a_long_grid() {
    let (w, h, _) = SIZES[2];
    let mut a = app(Member::Shorts, w, h, 5000);
    let mut meas = FixedMeasure::default();
    for _ in 0..20 {
        for down in [true, false] {
            a.frame(
                &[Event::Key {
                    key: KeyName::Down,
                    down,
                    mods: Mods::default(),
                    repeat: false,
                }],
                1.0 / 60.0,
                &mut meas,
            );
        }
        settle(&mut a, 30);
    }
    assert!(a.ui.offset(list()) > h, "{}", a.ui.offset(list()));
}

fn chat_events(n: usize, scope: &Scope) -> Vec<RawEvent> {
    (0..n)
        .map(|i| RawEvent {
            id: format!("{i:064x}"),
            pubkey: format!("{i:064x}"),
            created_at: NOW + i as u64,
            kind: 1311,
            tags: vec![vec!["a".into(), scope.coordinate.clone()]],
            content: format!("message {i}"),
            sig: String::new(),
        })
        .collect()
}

fn reaction_events(target: &str, n: usize) -> Vec<RawEvent> {
    (0..n)
        .map(|i| RawEvent {
            id: format!("r{i:063x}"),
            pubkey: format!("p{i:063x}"),
            created_at: NOW + 10 + i as u64,
            kind: 7,
            tags: vec![vec!["e".into(), target.to_string()]],
            content: format!(":reaction{i}:"),
            sig: String::new(),
        })
        .collect()
}

#[test]
fn chat_builds_no_more_badges_per_message_than_the_web_app_row_limit() {
    let badges = |n: usize| {
        let s = stream(0, Status::Live);
        let scope = Scope::of(&s);
        let id = s.id.clone();
        let mut a = App::with_view(
            zap_glass::theme::app_look(),
            scale_for(1280.0, 800.0, 1.0),
            Page::Stream(id),
            vec![s],
            NOW,
        );
        settle(&mut a, 2);
        a.chat.log = ChatLog::new(Scope::of(&stream(0, Status::Live)));
        let messages = chat_events(1, &scope);
        let target = messages[0].id.clone();
        a.chat.log.ingest_all(messages.iter());
        a.chat.log.ingest_all(reaction_events(&target, n).iter());
        settle(&mut a, 4);
        a.ui.tree
            .nodes
            .iter()
            .filter(|node| node.flags & BADGE != 0)
            .filter(|node| a.ui.tree.node_text(node).starts_with(":reaction"))
            .count()
    };
    let small = badges(WEB_APP_CHAT_LIMIT_ROWS / 2);
    let at_cap = badges(WEB_APP_CHAT_LIMIT_ROWS);
    let over = badges(WEB_APP_CHAT_LIMIT_ROWS * 10);
    assert_eq!(small, WEB_APP_CHAT_LIMIT_ROWS / 2);
    assert_eq!(at_cap, WEB_APP_CHAT_LIMIT_ROWS);
    assert_eq!(over, WEB_APP_CHAT_LIMIT_ROWS);
}

#[test]
fn chat_builds_no_more_than_the_web_app_row_limit() {
    let cost = |n: usize| {
        let s = stream(0, Status::Live);
        let scope = Scope::of(&s);
        let id = s.id.clone();
        let mut a = App::with_view(
            zap_glass::theme::app_look(),
            scale_for(1280.0, 800.0, 1.0),
            Page::Stream(id),
            vec![s],
            NOW,
        );
        settle(&mut a, 2);
        a.chat.log = ChatLog::new(Scope::of(&stream(0, Status::Live)));
        a.chat.log.ingest_all(chat_events(n, &scope).iter());
        settle(&mut a, 4);
        (a.chat.rows().len(), a.ui.tree.nodes.len())
    };
    let (rows, nodes) = cost(WEB_APP_CHAT_LIMIT_ROWS * 2);
    let (rows_big, nodes_big) = cost(5000);
    assert_eq!(rows, WEB_APP_CHAT_LIMIT_ROWS);
    assert_eq!(rows_big, WEB_APP_CHAT_LIMIT_ROWS);
    assert_eq!(nodes, nodes_big);
}

#[test]
#[ignore]
fn timing_of_the_tree_build_with_5000_shorts() {
    for (w, h, class) in SIZES {
        let mut a = app(Member::Shorts, w, h, 5000);
        let mut meas = FixedMeasure::default();
        let frames = 60;
        let start = Instant::now();
        for _ in 0..frames {
            a.frame(&[], 1.0 / 60.0, &mut meas);
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        let (nodes, pictures) = cost(&a);
        println!("{w}x{h} {class:?}: {ms:.3} ms per frame, {nodes} nodes, {pictures} pictures");
        assert!(!matches!(class, SizeClass::Medium));
    }
}
