mod support;

use std::rc::Rc;

use glasswork::core::input::{Event, Point, TouchPhase};
use glasswork::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::config::{LIST_SETTINGS, RedbStore, get_effective};
use zap_glass::list_controls::{ListMenu, list_option, list_search, list_select, list_toggle};
use zap_glass::listing::Sort;
use zap_glass::model::RawEvent;
use zap_glass::screen::{Page, video_card, video_filter};

const NOW: u64 = 1_700_000_000;

fn hex(n: usize) -> String {
    format!("{n:064x}")
}

fn event(n: usize, kind: u16, content: &str, tags: &[&[&str]]) -> RawEvent {
    RawEvent {
        id: hex(n),
        pubkey: hex(500),
        created_at: NOW - 100 + n as u64,
        kind,
        tags: tags
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect(),
        content: content.to_string(),
        sig: String::new(),
    }
}

fn events(kind: u16) -> Vec<RawEvent> {
    let url = "url https://v.example/a.mp4";
    let mut out: Vec<RawEvent> = (1..=3)
        .map(|n| {
            let title = format!("clip {n}");
            event(n, kind, "", &[&["title", &title], &["imeta", url]])
        })
        .collect();
    out.push(event(10, 7, "+", &[&["e", &hex(2)]]));
    out
}

fn step(app: &mut App, events: &[Event]) {
    app.frame(events, 1.0 / 60.0, &mut FixedMeasure::default());
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        step(app, &[]);
    }
}

fn centre(app: &App, id: Id) -> (f32, f32) {
    let i = app.ui.tree.find(id).unwrap_or_else(|| panic!("no {id:?}"));
    app.ui.tree.nodes[i as usize].rect.center()
}

fn tap(app: &mut App, id: Id) {
    let (x, y) = centre(app, id);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        let at = Point { x, y };
        step(app, &[Event::Touch { id: 1, phase, at }]);
    }
    settle(app);
}

fn open(page: Page, kind: u16, store: &Rc<RedbStore>, (w, h): (f32, f32)) -> App {
    let look = zap_glass::theme::app_look();
    let mut app = App::with_view(look, scale_for(w, h, 1.0), page, Vec::new(), NOW);
    app.use_settings(store.clone()).unwrap();
    app.set_social(Social::from_events(&events(kind), NOW, None));
    settle(&mut app);
    app
}

fn store() -> (tempfile::TempDir, Rc<RedbStore>) {
    let dir = tempfile::tempdir().unwrap();
    let store = RedbStore::open(&dir.path().join("s.redb")).unwrap();
    (dir, Rc::new(store))
}

fn first_card(app: &App) -> bool {
    app.ui.tree.find(video_card(0)).is_some()
}

#[test]
fn the_chosen_sort_and_filter_are_kept_between_visits() {
    for size in [(390.0, 844.0), (1280.0, 800.0)] {
        let (_dir, store) = store();
        let mut app = open(Page::Videos, 21, &store, size);
        tap(&mut app, video_filter(0));
        tap(&mut app, list_toggle());
        tap(&mut app, list_select(ListMenu::Sort));
        tap(&mut app, list_option(2));
        assert_eq!(app.shell.lists.videos.sort, Sort::Liked, "{size:?}");
        assert!(first_card(&app), "{size:?}");
        let kept = get_effective(store.as_ref(), LIST_SETTINGS[0]).unwrap();
        assert!(kept.contains("\"liked\""), "{kept}");

        let again = open(Page::Videos, 21, &store, size);
        assert_eq!(again.shell.lists.videos, app.shell.lists.videos, "{size:?}");
        assert!(again.ui.tree.find(video_card(0)).is_some(), "{size:?}");
    }
}

#[test]
fn typing_in_the_search_box_narrows_the_list() {
    let (_dir, store) = store();
    let mut app = open(Page::Videos, 21, &store, (390.0, 844.0));
    tap(&mut app, video_filter(0));
    tap(&mut app, list_toggle());
    tap(&mut app, list_search(false));
    step(&mut app, &[Event::Text("nothing like it".into())]);
    settle(&mut app);
    assert!(app.ui.tree.find(video_card(0)).is_none());
    let again = open(Page::Videos, 21, &store, (390.0, 844.0));
    assert_eq!(again.shell.lists.videos.search, "nothing like it");
    assert_eq!(again.ui.field_text(list_search(false)), "nothing like it");
}

#[test]
fn every_menu_opens_inside_the_window() {
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        for menu in ListMenu::ALL {
            let (_dir, store) = store();
            let mut app = open(Page::Videos, 21, &store, (w, h));
            tap(&mut app, video_filter(0));
            tap(&mut app, list_toggle());
            tap(&mut app, list_select(menu));
            let i = app.ui.tree.find(list_option(0)).expect("an open menu");
            let r = app.ui.tree.nodes[i as usize].rect;
            assert!(
                r.x >= 0.0 && r.x + r.w <= w && r.y >= 0.0 && r.y + r.h <= h,
                "{menu:?} {r:?} at {w}"
            );
        }
    }
}

#[test]
fn shorts_swipe_in_the_chosen_order() {
    let (_dir, store) = store();
    let mut app = open(Page::Shorts, 22, &store, (390.0, 844.0));
    tap(&mut app, video_filter(0));
    tap(&mut app, list_toggle());
    tap(&mut app, list_select(ListMenu::Sort));
    tap(&mut app, list_option(2));
    tap(&mut app, video_card(0));
    let reel = app.reel.as_ref().expect("a reel");
    let want: Vec<String> = [2, 3, 1].map(hex).to_vec();
    assert_eq!(reel.keys, want);
}
