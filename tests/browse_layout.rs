mod support;

use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, scale_for};
use zap_glass::browse::Social;
use zap_glass::chat::{ChatLog, sample_events, sample_scope};
use zap_glass::home::has_side;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{PAGE_NAMES, Page, card, featured, sample_arg, tile};

const SIDE_DP: f32 = 208.0;

const SIZES: [(f32, f32, SizeClass); 4] = [
    (390.0, 844.0, SizeClass::Compact),
    (412.0, 900.0, SizeClass::Compact),
    (1280.0, 800.0, SizeClass::Wide),
    (1920.0, 1080.0, SizeClass::Large),
];

fn events() -> Vec<RawEvent> {
    let text = include_str!("fixtures/live_events.json");
    serde_json::from_str(text).unwrap()
}

fn app_at(name: &str, w: f32, h: f32) -> App {
    app_on(Page::parse(name, sample_arg(name)).unwrap(), w, h)
}

fn app_on(page: Page, w: f32, h: f32) -> App {
    let events = events();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        page,
        streams_from(&events),
        now,
    );
    let mut m = FixedMeasure::default();
    app.frame(&[], 1.0 / 60.0, &mut m);
    if matches!(app.page(), Page::Popout(_)) {
        let scope = sample_scope();
        app.chat.log = ChatLog::new(scope.clone());
        app.chat.log.ingest_all(sample_events(&scope).iter());
    }
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn made_up_providers() -> Vec<RawEvent> {
    let trusted = "cf45a6ba1363ad7ed213a078e710d24115ae721c9b47bd1ebf4458eaefb4c2a5";
    let provider = |n: u8, pubkey: String, name: &str, host: &str| {
        serde_json::json!({
            "id": format!("{n:064x}"),
            "pubkey": pubkey,
            "kind": 31990,
            "created_at": 10,
            "tags": [["d", "p"], ["k", "30311"], ["i", "api:zap-stream"]],
            "content": serde_json::json!({
                "name": name,
                "website": format!("https://{host}/api"),
                "about": "A made up streaming server with a description long enough to wrap",
            })
            .to_string(),
        })
    };
    let recommends = serde_json::json!({
        "id": format!("{:064x}", 9),
        "pubkey": format!("{:064x}", 3),
        "kind": 31989,
        "created_at": 11,
        "tags": [["d", "30311"], ["a", format!("31990:{trusted}:p")]],
        "content": "I recommend it",
    });
    let events = serde_json::json!([
        provider(
            1,
            trusted.to_string(),
            "First made up provider",
            "first.example"
        ),
        provider(2, format!("{:064x}", 2), "Second", "second.example"),
        recommends,
    ]);
    serde_json::from_value(events).unwrap()
}

#[test]
fn provider_cards_sit_two_across_and_one_on_a_phone() {
    for (w, h, class) in SIZES {
        let events = made_up_providers();
        let mut app = app_on(Page::Providers, w, h);
        app.set_social(Social::from_events(&events, 20, None));
        app.ui.inspect = true;
        let mut m = FixedMeasure::default();
        for _ in 0..4 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let named: std::collections::BTreeMap<String, Rect> = app
            .ui
            .named_parts()
            .map(|p| (p.name.to_string(), p.node.rect))
            .collect();
        let (first, second) = (named["provider.0"], named["provider.1"]);
        if class == SizeClass::Compact {
            assert_eq!(first.x, second.x, "one column at {w}");
            assert!(second.y >= first.bottom(), "stacked at {w}");
        } else {
            assert_eq!(first.y, second.y, "two columns at {w}");
            assert!(second.x >= first.right(), "side by side at {w}");
        }
        for (name, r) in named.iter().filter(|(n, _)| n.starts_with("provider.")) {
            assert!(
                r.w > 0.0 && r.h > 0.0 && r.x >= 0.0 && r.right() <= w + 0.5,
                "{name} {r:?} at {w}"
            );
        }
        for part in ["picture", "owner", "name", "description", "host", "error"] {
            assert!(
                named
                    .keys()
                    .any(|k| k.starts_with(&format!("provider.0.{part}"))),
                "{part} is missing at {w}: {:?}",
                named.keys().collect::<Vec<_>>()
            );
        }
        assert!(named.contains_key("provider.1.button"));
        assert!(!named.contains_key("provider.0.button"));
    }
}

#[test]
fn every_page_has_a_sample_and_a_narrow_layout() {
    for name in PAGE_NAMES {
        let page = Page::parse(name, sample_arg(name)).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(page.name(), name);
        let app = app_at(name, 390.0, 844.0);
        assert!(app.ui.tree.nodes.len() > 10, "{name} built nothing");
        let mut p = app_at(name, 390.0, 844.0);
        let painter = p.paint(390.0, 844.0, None);
        assert!(!painter.items.is_empty(), "{name} painted nothing");
    }
}

#[test]
fn nothing_sticks_out_sideways_on_any_page_at_any_size() {
    for name in PAGE_NAMES {
        for (w, h, class) in SIZES {
            let app = app_at(name, w, h);
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                if n.rect.w <= 0.0 {
                    continue;
                }
                let Some(seen) = support::shown_rect(&app, i) else {
                    continue;
                };
                assert!(
                    seen.x >= -0.5 && seen.right() <= w + 0.5,
                    "{name} {:?}#{i} {:?} sideways at {w} ({})",
                    n.kind,
                    n.rect,
                    class.name()
                );
            }
        }
    }
}

#[test]
fn chrome_controls_stay_inside_the_window_and_do_not_overlap() {
    for name in PAGE_NAMES {
        for (w, h, class) in SIZES {
            let app = app_at(name, w, h);
            let window = Rect::new(0.0, 0.0, w, h);
            let cards: Vec<_> = (0..64).map(card).collect();
            let mut controls = Vec::new();
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                let in_view = n.rect.y < h && n.rect.bottom() > 0.0;
                if n.focusable()
                    && n.rect.w > 0.0
                    && in_view
                    && !cards.contains(&n.id)
                    && n.id != featured()
                    && let Some(seen) = support::shown_rect(&app, i)
                {
                    controls.push(Labelled::new(format!("{:?}#{i}", n.kind), seen));
                }
            }
            for c in &controls {
                let clipped = Rect::new(c.value.x, c.value.y.max(0.0), c.value.w, c.value.h);
                assert!(
                    c.value.x >= -0.5 && c.value.right() <= window.right() + 0.5,
                    "{name} {} {:?} outside at {w} ({})",
                    c.label,
                    clipped,
                    class.name()
                );
            }
            let visible: Vec<_> = controls
                .into_iter()
                .filter(|c| c.value.y >= 0.0 && c.value.bottom() <= h)
                .collect();
            assert!(
                overlapping_pairs(&visible, 0.5).is_empty(),
                "{name} overlap at {w}"
            );
            let tree = &app.ui.tree;
            let part = |name: &str| {
                let found = tree.nodes.iter().find(|n| tree.part_of(n) == Some(name));
                found.map(|n| n.rect)
            };
            if name != "popout" && support::headerless(name, w) {
                assert!(part("app_bar").is_none(), "{name} top bar at {w}");
                continue;
            }
            if name == "popout" {
                assert!(part("app_bar").is_none(), "{name} top bar at {w}");
                assert!(part("side").is_none(), "{name} side at {w}");
                let chat = part("chat_popout").unwrap();
                assert!(chat.w >= w - 0.5, "{name} chat {chat:?} at {w}");
                continue;
            }
            let bar = part("app_bar").unwrap();
            assert!(outside(bar, window, 0.5).is_none(), "{name} top bar at {w}");
            let nav =
                part("side").is_some() || app_rect(&app, zap_glass::screen::hamburger()).w > 0.0;
            assert!(nav, "{name} nav at {w}");
        }
    }
}

#[test]
fn category_tiles_stay_portrait_cards_at_every_size() {
    for (w, h, _) in SIZES {
        let app = app_on(Page::CategoryIndex, w, h);
        for i in 0..2 {
            let card = app.ui.tree.find(tile(i)).expect("category card");
            let r = app.ui.tree.nodes[app.ui.tree.nodes[card as usize].first as usize].rect;
            let ratio = r.h / r.w;
            assert!((1.1..=1.6).contains(&ratio), "{w}x{h} tile {i}: {r:?}");
        }
    }
}

fn app_rect(app: &App, id: glass_bench::widgets::Id) -> Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn every_tap_target_is_at_least_the_minimum_touch_size_on_every_page() {
    for name in PAGE_NAMES {
        for (w, h, _) in SIZES {
            let app = app_at(name, w, h);
            let factor = app.ui.scale.factor;
            let mut seen = 0;
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                if n.focusable() && n.rect.w > 0.0 {
                    seen += 1;
                    assert!(
                        tap_target_ok(app.ui.hit_rect(i), factor, MIN_TOUCH_DP),
                        "{name} {:?} {:?} {:?} at {w}",
                        n.kind,
                        app.ui.hit_rect(i),
                        n.rect
                    );
                }
            }
            assert_eq!(seen > 0, name != "popout", "{name} at {w}");
        }
    }
}

#[test]
fn the_stream_grid_uses_the_web_column_count_on_home() {
    for (w, h, _) in SIZES {
        let app = app_at("home", w, h);
        let main = if has_side(w) { w - SIDE_DP } else { w };
        let room = main.min(1560.0) - if w < 640.0 { 32.0 } else { 64.0 };
        let cols = (((room + 20.0) / (268.0f32.min(room) + 20.0)).floor() as usize).max(1);
        let first = app_rect(&app, card(0));
        let mut row = 1;
        while (app_rect(&app, card(row)).y - first.y).abs() < 0.5 {
            row += 1;
        }
        assert_eq!(row, cols, "{w}");
    }
}

#[test]
fn the_fixture_shows_live_streams_and_the_pages_filter_them() {
    let tall = |name: &str| app_at(name, 1280.0, 20_000.0);
    let all = tall("home");
    let tagged = tall("tag");
    let none = tall("search");
    let count = |a: &App| (0..400).filter(|i| app_rect(a, card(*i)).w > 0.0).count();
    assert!(count(&all) >= count(&tagged));
    assert!(count(&all) > 4);
    assert!(count(&tagged) > 0);
    assert!(count(&none) <= count(&all));
}
