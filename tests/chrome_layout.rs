use std::sync::Arc;

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::Id;
use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::account_screen::account_avatar;
use zap_glass::app::{App, STILL_NPUB, StillView, scale_for, still};
use zap_glass::model::{RawEvent, Status, streams_from};
use zap_glass::screen::{Page, go_live, header_profile, login_button, logo, search_field};
use zap_glass::site::HEADER_DP;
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
fn the_header_keeps_its_controls_apart_inside_the_window_over_its_rule() {
    let mut r = renderer();
    for size in SIZES {
        for view in [StillView::Home, StillView::Account] {
            let s = shot(&mut r, Page::Home, view, None, size);
            let right = if view == StillView::Home {
                vec![s.rect(login_button())]
            } else {
                vec![s.rect(go_live()), s.rect(header_profile())]
            };
            let search = s.rect(search_field());
            assert!(s.rect(logo()).right() <= search.x + 16.0, "{size:?}");
            let mut edge = search.right() - 16.0;
            for c in right {
                assert!(
                    c.x >= edge && c.right() <= size.0 as f32 - 15.5,
                    "{size:?} {c:?}"
                );
                edge = c.right();
            }
            assert!((edge - (size.0 as f32 - 16.0)).abs() < 0.5, "{size:?}");
            let y = HEADER_DP - 1.0;
            assert!(
                !near(s.at(2.0, y), s.at(2.0, y - 2.0)),
                "no rule at {size:?}"
            );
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
        for (id, page) in [(go_live(), Page::Live), (header_profile(), Page::Account)] {
            let mut s = shot(&mut r, Page::Home, StillView::Account, None, size);
            s.app.open(Page::Home);
            s.app.frame(&[], 1.0 / 60.0, &mut r);
            let (x, y) = s.rect(id).center();
            tap(&mut s.app, &mut r, x, y);
            assert_eq!(s.app.page(), &page, "{size:?}");
        }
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
