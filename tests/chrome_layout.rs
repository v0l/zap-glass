use std::sync::Arc;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::Id;
use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::account_screen::account_avatar;
use zap_glass::app::{App, STILL_NPUB, StillView, scale_for, still};
use zap_glass::model::{RawEvent, Status, streams_from};
use zap_glass::screen::{
    Page, go_live, header_avatar, header_profile, login_button, logo, nav, search_field, top_bar,
};
use zap_glass::theme::{app_look, app_theme};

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
    let bar = app_theme().header_bar_metrics();
    for size in SIZES {
        for view in [StillView::Home, StillView::Account] {
            let s = shot(&mut r, Page::Home, view, None, size);
            let (w, head) = (size.0 as f32, s.rect(top_bar()));
            assert_eq!(head, Rect::new(0.0, 0.0, w, bar.height), "{size:?}");
            let right = if view == StillView::Home {
                vec![s.rect(login_button())]
            } else {
                vec![s.rect(go_live()), s.rect(header_profile())]
            };
            let search = s.rect(search_field());
            assert!(
                search.w >= 80.0 && search.w <= bar.centre_max_w,
                "{size:?} {search:?}"
            );
            assert!(s.rect(logo()).right() <= search.x, "{size:?}");
            let mut edge = search.right() + MIN_TOUCH_DP;
            for c in right {
                assert!(
                    c.x >= edge && c.right() <= w - bar.pad + 0.5,
                    "{size:?} {c:?}"
                );
                assert!(c.w >= MIN_TOUCH_DP && c.h >= MIN_TOUCH_DP, "{size:?} {c:?}");
                edge = c.right();
            }
            assert!((edge - (w - bar.pad)).abs() < 0.5, "{size:?}");
            let y = bar.height - bar.rule_width;
            let above = s.at(2.0, y - 2.0);
            assert!(!near(s.at(2.0, y), above), "no rule at {size:?}");
            assert!(near(s.at(2.0, y), s.at(w - 2.0, y)), "{size:?}");
        }
    }
}

#[test]
fn the_phone_tab_bar_floats_with_an_icon_over_each_label() {
    let mut r = renderer();
    let t = app_theme();
    let inset = t.segmented.float_inset;
    for size in &SIZES[..2] {
        let s = shot(&mut r, Page::Home, StillView::Home, None, *size);
        let bar = s.rect(nav());
        let (w, h) = (size.0 as f32, size.1 as f32);
        assert_eq!(
            (bar.x, bar.right(), bar.bottom()),
            (inset, w - inset, h - inset)
        );
        assert!(bar.h >= t.segmented.height + t.segmented.mark_size + t.segmented.mark_gap);
        let cell = bar.w / 4.0;
        for i in 0..4 {
            let cx = bar.x + cell * (i as f32 + 0.5);
            let ground = s.at(bar.x + cell * i as f32 + 14.0, bar.y + bar.h * 0.5);
            let half = t.segmented.mark_size * 0.5;
            let mut inked = 0;
            for dx in 0..t.segmented.mark_size as u32 {
                for dy in 0..(t.segmented.mark_size as u32) {
                    let p = s.at(cx - half + dx as f32, bar.y + bar.h * 0.15 + dy as f32);
                    inked += (!near(p, ground)) as u32;
                }
            }
            assert!(inked > 20, "tab {i} has no icon at {size:?}: {inked}");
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
fn tapping_the_header_and_the_tab_bar_changes_page() {
    let mut r = renderer();
    for size in [SIZES[0], SIZES[2]] {
        for (id, page) in [(go_live(), Page::Live), (header_profile(), Page::Account)] {
            let mut s = shot(&mut r, Page::Home, StillView::Account, None, size);
            s.app.open(Page::Home);
            s.app.frame(&[], 1.0 / 60.0, &mut r);
            let (x, y) = s.rect(id).center();
            tap(&mut s.app, &mut r, x, y);
            assert_eq!(s.app.page(), &page, "{size:?}");
        }
    }
    let mut s = shot(&mut r, Page::Home, StillView::Home, None, SIZES[0]);
    let bar = s.rect(nav());
    let pages = [
        Page::CategoryIndex,
        Page::Live,
        Page::Account,
        Page::Streams,
    ];
    for (cell, page) in [1.0, 2.0, 3.0, 0.0].into_iter().zip(pages) {
        let x = bar.x + bar.w * (cell + 0.5) / 4.0;
        tap(&mut s.app, &mut r, x, bar.y + bar.h * 0.3);
        assert_eq!(s.app.page(), &page);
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
            assert!(s.rect(header_avatar()).right() <= size.0 as f32);
        }
    }
}
