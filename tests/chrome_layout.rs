use std::sync::Arc;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::Id;
use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::account_screen::account_avatar;
use zap_glass::app::{App, STILL_NPUB, StillView, scale_for, still};
use zap_glass::model::{RawEvent, Status, streams_from};
use zap_glass::screen::{
    Page, account_menu_item, create, go_live, header_profile, login_button, logo,
};
use zap_glass::theme::{app_look, app_theme};

const HEADER_DP: f32 = 56.0;
const BAR_PAD_DP: f32 = 16.0;
const SIGNED_IN_PHONE_SEARCH_DP: f32 = 46.5;

const SIZES: [(u32, u32); 4] = [(390, 844), (412, 900), (1280, 800), (1920, 1080)];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

struct Shot {
    app: App,
    width: u32,
    pixels: Vec<u8>,
}

impl Shot {
    fn rect(&self, id: Id) -> Rect {
        self.app.ui.responses.get(id).rect
    }

    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]]
    }
}

fn shot(
    r: &mut Renderer,
    page: Page,
    view: StillView,
    live_host: Option<&str>,
    size: (u32, u32),
) -> Shot {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut streams = streams_from(&events);
    if let Some(npub) = live_host {
        let key = nostr::key::PublicKey::parse(npub).unwrap().to_hex();
        streams[0].host = key;
        streams[0].status = Status::Live;
    }
    let (w, h) = size;
    let mut app = App::with_view(
        app_look(),
        scale_for(w as f32, h as f32, 1.0),
        page,
        streams,
        now,
    );
    app.show(view);
    let (width, _, pixels) = still(r, &mut app, w, h).unwrap();
    Shot { app, width, pixels }
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 6)
}

fn accent() -> [u8; 3] {
    [255, 176, 0]
}

#[test]
fn the_header_spans_the_window_with_its_rule_and_keeps_its_slots_apart() {
    let mut r = renderer();
    for size in SIZES {
        for view in [StillView::Home, StillView::Account] {
            let s = shot(&mut r, Page::Home, view, None, size);
            let w = size.0 as f32;
            let tree = &s.app.ui.tree;
            let part = |name: &str| {
                let found = tree.nodes.iter().find(|n| tree.part_of(n) == Some(name));
                found.unwrap().rect
            };
            assert_eq!(
                part("app_bar"),
                Rect::new(0.0, 0.0, w, HEADER_DP),
                "{size:?}"
            );
            let target = |id| s.app.ui.hit_rect(tree.find(id).unwrap() as usize);
            let right = if view == StillView::Home {
                vec![login_button()]
            } else {
                vec![go_live(), create(), header_profile()]
            };
            let search = part("search");
            let floor = if view == StillView::Account && w < 768.0 {
                SIGNED_IN_PHONE_SEARCH_DP - 1.0
            } else {
                80.0
            };
            assert!(search.w >= floor && search.w <= 460.0, "{size:?} {search:?}");
            assert!(s.rect(logo()).right() <= search.x, "{size:?}");
            let mut edge = search.right() + MIN_TOUCH_DP;
            let mut drawn = 0.0;
            for id in right {
                let (c, hit) = (s.rect(id), target(id));
                assert!(
                    c.x >= edge && c.right() <= w - BAR_PAD_DP + 0.5,
                    "{size:?} {c:?}"
                );
                assert!(
                    hit.w >= MIN_TOUCH_DP && hit.h >= MIN_TOUCH_DP,
                    "{size:?} {hit:?}"
                );
                edge = c.right();
                drawn = c.right();
            }
            assert!((drawn - (w - BAR_PAD_DP)).abs() < 0.5, "{size:?}");
            let y = HEADER_DP - 1.0;
            let above = s.at(2.0, y - 2.0);
            assert!(!near(s.at(2.0, y), above), "no rule at {size:?}");
            assert!(near(s.at(2.0, y), s.at(w - 2.0, y)), "{size:?}");
        }
    }
}

fn tap(app: &mut App, r: &mut Renderer, x: f32, y: f32) {
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    for e in [
        Event::PointerMoved(Point { x, y }),
        button(true),
        button(false),
    ] {
        app.frame(&[e], 1.0 / 60.0, r);
    }
    app.frame(&[], 1.0 / 60.0, r);
}

#[test]
fn tapping_the_header_changes_page() {
    let mut r = renderer();
    for size in [SIZES[0], SIZES[2]] {
        let mut s = shot(&mut r, Page::Home, StillView::Account, None, size);
        s.app.open(Page::Home);
        s.app.frame(&[], 1.0 / 60.0, &mut r);
        let (x, y) = s.rect(go_live()).center();
        tap(&mut s.app, &mut r, x, y);
        assert_eq!(s.app.page(), &Page::Live, "{size:?}");
        let mut s = shot(&mut r, Page::Home, StillView::Account, None, size);
        s.app.open(Page::Home);
        s.app.frame(&[], 1.0 / 60.0, &mut r);
        let (x, y) = s.rect(header_profile()).center();
        tap(&mut s.app, &mut r, x, y);
        assert_eq!(s.app.page(), &Page::Home, "{size:?}");
        assert!(s.app.shell.account_menu, "{size:?}");
        let (x, y) = s.rect(account_menu_item(0)).center();
        tap(&mut s.app, &mut r, x, y);
        assert_eq!(s.app.page(), &Page::Account, "{size:?}");
        assert!(!s.app.shell.account_menu, "{size:?}");
        s.app.open(Page::Home);
        s.app.frame(&[], 1.0 / 60.0, &mut r);
        let (x, y) = s.rect(header_profile()).center();
        tap(&mut s.app, &mut r, x, y);
        let (x, y) = s.rect(account_menu_item(4)).center();
        tap(&mut s.app, &mut r, x, y);
        assert!(
            s.app
                .account
                .intents
                .iter()
                .any(|i| matches!(i, zap_glass::account_screen::Intent::SignOut)),
            "{size:?}"
        );
    }
}

#[test]
fn a_live_account_wears_the_accent_ring_and_an_offline_one_does_not() {
    let mut r = renderer();
    let side = app_theme().avatar_metrics().large_size;
    let ring = app_theme().avatar_metrics().ring_width;
    for size in SIZES {
        for live in [true, false] {
            let host = live.then_some(STILL_NPUB);
            let s = shot(&mut r, Page::Account, StillView::Account, host, size);
            let a = s.rect(account_avatar());
            assert_eq!((a.w, a.h), (side, side), "{size:?}");
            let edge = s.at(a.x + ring * 0.5, a.y + a.h * 0.5);
            assert_eq!(near(edge, accent()), live, "{size:?} {live} {edge:?}");
            assert!(s.rect(header_profile()).right() <= size.0 as f32);
        }
    }
}
