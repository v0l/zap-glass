mod support;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use glasswork::core::input::{Button, Event, Point};
use glasswork::widgets::tree::FOCUSABLE;
use glasswork::widgets::{FixedMeasure, Id};
use support::{VIEWER, app_with};
use zap_glass::app::App;
use zap_glass::screen::{PAGE_NAMES, Page, sample_arg};

const CURRENT_SELECTION: [(&str, &str); 19] = [
    ("video", "part=stream_speed_preset '1.0'"),
    ("stream", "part=dialog_choice '21'"),
    ("stream", "part=dialog_unit 'SATS'"),
    ("profile", "part=dialog_choice '21'"),
    ("profile", "part=dialog_unit 'SATS'"),
    ("shorts", "'Subscriptions'"),
    ("account", "part=settings_dot"),
    ("home", "part=home_link"),
    ("live", "'Go Live'"),
    ("live", "part=button_outline_small 'clapperboard'"),
    ("streams", "part=nav_item 'Streams'"),
    ("streams", "part=tab 'All live'"),
    ("videos", "part=nav_item 'Videos'"),
    ("videos", "'Subscriptions'"),
    ("shorts", "part=nav_item 'Shorts'"),
    ("categories", "part=nav_item 'Categories'"),
    ("category", "part=tab 'Music'"),
    ("account", "part=settings_tab 'Account'"),
    ("account-profile", "part=settings_tab 'Profile'"),
];

const NEEDS_A_PLAYER_OR_INPUT: [&str; 11] = [
    "part=search_icon",
    "part=stream_seek_track",
    "part=reel_seek",
    "part=stream_volume",
    "part=stream_button 'play'",
    "part=stream_live_edge 'LIVE'",
    "part=none 'Try again'",
    "part=chat_send",
    "part=dialog_primary_off",
    "part=dialog_primary_small_off",
    "part=none",
];

#[derive(Clone, Copy)]
struct Scene {
    page: &'static str,
    size: (f32, f32),
    viewer: Option<&'static str>,
}

struct Probe {
    app: App,
    opened: Rc<RefCell<Vec<String>>>,
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn probe(scene: Scene) -> Probe {
    let mut app = app_with("home", scene.size.0, scene.size.1, scene.viewer);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let log = opened.clone();
    app.open_url = Box::new(move |u| {
        log.borrow_mut().push(u.to_string());
        Ok(())
    });
    app.open(Page::parse(scene.page, sample_arg(scene.page)).unwrap());
    frames(&mut app, &[]);
    Probe { app, opened }
}

fn name_of(app: &App, id: Id) -> String {
    let tree = &app.ui.tree;
    let Some(root) = tree.nodes.iter().position(|n| n.id == id) else {
        return String::new();
    };
    let part = tree.part_names.get(tree.nodes[root].part as usize);
    let mut out = format!("part={}", part.copied().unwrap_or("none"));
    let mut todo = vec![root as u32];
    while let Some(i) = todo.pop() {
        let Some(n) = tree.nodes.get(i as usize) else {
            continue;
        };
        let (from, len) = n.text;
        if len > 0 {
            out = format!(
                "{out} '{}'",
                &tree.text[from as usize..(from + len) as usize]
            );
        }
        let mut child = n.first;
        while let Some(c) = tree.nodes.get(child as usize) {
            todo.push(child);
            child = c.next;
        }
    }
    out
}

fn controls(app: &App) -> Vec<Id> {
    let nodes = app.ui.tree.nodes.iter();
    nodes
        .filter(|n| n.flags & FOCUSABLE != 0)
        .map(|n| n.id)
        .filter(|id| app.ui.responses.get(*id).rect.w > 0.0)
        .collect()
}

fn state(p: &Probe) -> String {
    let app = &p.app;
    let tree: Vec<String> = app
        .ui
        .tree
        .nodes
        .iter()
        .map(|n| {
            let (from, len) = n.text;
            let text = app.ui.tree.text.get(from as usize..(from + len) as usize);
            let part = app.ui.tree.part_names.get(n.part as usize);
            format!("{:?} {part:?} {text:?} {:?} {}", n.id, n.surface, n.flags)
        })
        .collect();
    format!(
        "{:?} {} {} {:?} {} {} {:?} {:?} {} {} {tree:?}",
        app.shell,
        app.account.intents.len(),
        app.account.accent,
        p.opened.borrow(),
        app.live.intents.len(),
        app.text_input().is_some(),
        app.watch,
        app.view.lists,
        app.share.menu,
        app.share.compose,
    ) + &format!(
        " {} {} {}",
        app.chat.zap.sats, app.chat.zap.usd, app.chat.zap.custom
    )
}

fn pointer(p: &mut Probe, at: Point) {
    frames(&mut p.app, &[Event::PointerMoved(at)]);
}

fn click(p: &mut Probe, id: Id) -> Option<bool> {
    let r = p.app.ui.responses.get(id).rect;
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    let away = Point { x: 0.0, y: 0.0 };
    pointer(p, at);
    if p.app.ui.hovered() != id {
        return None;
    }
    pointer(p, away);
    let before = state(p);
    pointer(p, at);
    for down in [true, false] {
        let button = Button::Left;
        frames(&mut p.app, &[Event::PointerButton { button, down }]);
    }
    pointer(p, away);
    Some(before != state(p))
}

fn excused(page: &str, label: &str) -> bool {
    NEEDS_A_PLAYER_OR_INPUT
        .iter()
        .any(|d| label == *d || (*d != "part=none" && label.starts_with(d)))
        || CURRENT_SELECTION
            .iter()
            .any(|(p, l)| *p == page && label.contains(l))
}

fn walk(scene: Scene, seen: &Mutex<BTreeSet<Id>>, dead: &Mutex<BTreeMap<String, String>>) {
    let report = |label: String, id: Id| {
        if !excused(scene.page, &label) {
            let who = if scene.viewer.is_some() { "in" } else { "out" };
            let at = format!("{} {who} {}", scene.page, scene.size.0);
            dead.lock()
                .unwrap()
                .entry(format!("{label} {id:?}"))
                .or_insert(at);
        }
    };
    let first = controls(&probe(scene).app);
    for id in &first {
        let mut p = probe(scene);
        let label = name_of(&p.app, *id);
        let page = p.app.page().clone();
        match click(&mut p, *id) {
            Some(false) => report(label, *id),
            Some(true) if p.app.page() == &page => {
                let revealed: Vec<Id> = controls(&p.app)
                    .into_iter()
                    .filter(|c| !first.contains(c) && seen.lock().unwrap().insert(*c))
                    .collect();
                for inner in revealed {
                    let mut p = probe(scene);
                    click(&mut p, *id);
                    let label = name_of(&p.app, inner);
                    if click(&mut p, inner) == Some(false) {
                        report(label, inner);
                    }
                }
            }
            _ => {}
        }
    }
}

#[test]
fn every_button_and_menu_item_does_something() {
    let dead = Mutex::new(BTreeMap::new());
    for size in [(1280.0, 800.0), (390.0, 844.0)] {
        for viewer in [None, Some(VIEWER)] {
            let seen = Mutex::new(BTreeSet::new());
            let next = AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                    s.spawn(|| {
                        while let Some(page) = PAGE_NAMES.get(next.fetch_add(1, Ordering::Relaxed))
                        {
                            let scene = Scene { page, size, viewer };
                            walk(scene, &seen, &dead);
                        }
                    });
                }
            });
        }
    }
    let dead = dead.into_inner().unwrap();
    assert!(dead.is_empty(), "{dead:#?}");
}
