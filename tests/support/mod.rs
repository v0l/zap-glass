#![allow(dead_code)]

use glass_bench::Theme;
use glass_bench::core::SizeClass;
use glass_bench::widgets::{FixedMeasure, Look};
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, sample_arg};

pub const SIZES: [(f32, f32, SizeClass); 4] = [
    (390.0, 844.0, SizeClass::Compact),
    (412.0, 900.0, SizeClass::Compact),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
];

pub const VIEWER: &str = "1111111111111111111111111111111111111111111111111111111111111111";

pub fn all_events() -> Vec<RawEvent> {
    let mut all: Vec<RawEvent> =
        serde_json::from_str(include_str!("../fixtures/live_events.json")).unwrap();
    for extra in [
        include_str!("../fixtures/zap_receipts.json"),
        include_str!("../fixtures/profiles.json"),
        include_str!("../fixtures/videos.json"),
        include_str!("../fixtures/follows.json"),
    ] {
        all.extend(serde_json::from_str::<Vec<RawEvent>>(extra).unwrap());
    }
    all
}

pub fn now() -> u64 {
    all_events().iter().map(|e| e.created_at).max().unwrap()
}

pub fn feed_now() -> u64 {
    all_events()
        .iter()
        .filter(|e| e.kind == 30311)
        .map(|e| e.created_at)
        .max()
        .unwrap()
}

pub fn app_with(name: &str, w: f32, h: f32, viewer: Option<&str>) -> App {
    let events = all_events();
    let at = feed_now();
    let page = Page::parse(name, sample_arg(name)).unwrap();
    let mut app = App::with_view(
        Look::from_theme(Theme::zap_stream()),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        at,
    );
    app.set_social(Social::from_events(&events, at, viewer));
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}
