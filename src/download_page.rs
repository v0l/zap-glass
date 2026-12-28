use glass_bench::widgets::{Align, Id, Tree};

use crate::artwork::BADGE;
use crate::content_pages::page_head;
use crate::screen::{View, list};

pub struct Store {
    pub name: &'static str,
    pub link: &'static str,
    pub badge: &'static str,
    pub badge_size: (f32, f32),
}

pub const STORES: [Store; 3] = [
    Store {
        name: "Google Play",
        link: "https://play.google.com/store/apps/details?id=io.nostrlabs.zap_stream_flutter",
        badge: "google-play",
        badge_size: (270.0, 80.0),
    },
    Store {
        name: "App Store",
        link: "https://testflight.apple.com/join/5Qh7mfvU",
        badge: "app-store",
        badge_size: (119.66407, 40.0),
    },
    Store {
        name: "Obtainium",
        link: "https://github.com/nostrlabs-io/zap-stream-flutter",
        badge: "obtainium",
        badge_size: (564.0, 168.0),
    },
];

const BADGE_W: f32 = 140.0;
const CARD_MIN_DP: f32 = 314.0;
const SVG_BADGE: &str = "app-store";

pub fn store_plate(i: usize) -> Id {
    Id::new("store-plate").index(i as u32)
}

pub fn store_badge(i: usize) -> Id {
    Id::new("store-badge").index(i as u32)
}

pub fn build(t: &mut Tree, view: &View) {
    let small = view.size_dp.0 < crate::home::SM_DP;
    t.scroll(list()).part("page_scroll").expand();
    t.row();
    t.col()
        .part(if small { "app_page_small" } else { "app_page" })
        .flex(1.0);
    page_head(
        t,
        view,
        "Get the zap.stream app",
        "Watch and go live from your phone. Scan a code or tap a badge.",
    );
    t.grid(1)
        .part("stores")
        .auto_fill(CARD_MIN_DP)
        .named("grid");
    for (i, store) in STORES.iter().enumerate() {
        t.col()
            .part("store_card")
            .align(Align::Center)
            .named(&format!("store.{i}"));
        t.col()
            .part("store_plate")
            .id(store_plate(i))
            .focusable()
            .named(&format!("store.{i}.plate"));
        t.qr("store_qr", store.link).named(&format!("store.{i}.qr"));
        t.end();
        let (w, h) = store.badge_size;
        let node = if store.badge == SVG_BADGE {
            t.svg("store_badge", SVG_BADGE)
        } else {
            t.picture("store_badge", Some(&format!("{BADGE}{}", store.badge)))
        };
        node.h(BADGE_W * h / w)
            .id(store_badge(i))
            .focusable()
            .named(&format!("store.{i}.badge"));
        t.end();
    }
    t.end();
    t.end();
    t.end();
    t.end();
}
