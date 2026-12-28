#![allow(dead_code)]

use glass_bench::core::SizeClass;
use glass_bench::widgets::FixedMeasure;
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

#[allow(dead_code)]
pub fn headerless(name: &str, w: f32) -> bool {
    match name {
        "popout" => true,
        "stream" => !zap_glass::home::has_side(w),
        "short" => zap_glass::shorts_page::is_phone(w),
        _ => false,
    }
}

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
        zap_glass::theme::app_look(),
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

#[allow(dead_code)]
pub fn shown_rect(app: &App, i: usize) -> Option<glass_bench::Rect> {
    let nodes = &app.ui.tree.nodes;
    let mut seen = nodes[i].rect;
    let mut p = nodes[i].parent as usize;
    while p < nodes.len() {
        let a = &nodes[p];
        if a.kind == glass_bench::widgets::Kind::Scroll && a.count == 1 {
            seen = seen.intersect(&glass_bench::Rect::new(a.rect.x, seen.y, a.rect.w, seen.h))?;
        }
        p = a.parent as usize;
    }
    Some(seen)
}

#[allow(dead_code)]
pub fn icon_painted(app: &mut App, w: f32, h: f32, control: glass_bench::widgets::Id) -> bool {
    app.paint(w, h, None);
    let Some(i) = app.ui.tree.find(control).map(|i| i as usize) else {
        return false;
    };
    let inside = &app.ui.tree.nodes[i..app.ui.tree.nodes[i].end as usize];
    let svg = inside
        .iter()
        .find(|n| n.kind == glass_bench::widgets::Kind::Svg);
    svg.is_some_and(|svg| {
        svg.rect.w > 0.0
            && svg.rect.h > 0.0
            && app.ui.ops.iter().any(|op| {
                matches!(op, glass_bench::widgets::DrawOp::Svg { rect, .. } if *rect == svg.rect)
            })
    })
}
