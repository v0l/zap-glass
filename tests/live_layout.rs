use std::path::PathBuf;

use glass_bench::Rect;
use glass_bench::check::{Labelled, overlapping_pairs};
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::live_api::{API_PREFIX, ENDPOINTS, HIDDEN, request_url, shown_key, spec};
use zap_glass::live_screen::{
    EndpointView, InfoForm, IntroSelect, LiveIntent, STEPS, Step, SummaryView, accept_tos,
    copy_key, copy_url, duration_text, endpoint_chip, page_scroll, select_option, select_trigger,
};
use zap_glass::model::Status;
use zap_glass::screen::Page;

const SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

fn tap(app: &mut App, id: glass_bench::widgets::Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    app.frame(
        &[Event::PointerMoved(Point { x, y })],
        1.0 / 60.0,
        &mut FixedMeasure::default(),
    );
    app.frame(&[button(true)], 1.0 / 60.0, &mut FixedMeasure::default());
    app.frame(&[button(false)], 1.0 / 60.0, &mut FixedMeasure::default());
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

#[test]
fn each_intro_select_opens_a_menu_and_takes_the_picked_option() {
    let pick = |step: Step, kind: IntroSelect, option: usize| {
        let mut app = app_at(1280.0, 800.0, step);
        assert_eq!(app.live.menu, None);
        tap(&mut app, select_trigger(kind));
        assert_eq!(app.live.menu, Some(kind));
        let rows: Vec<_> = (0..8)
            .filter_map(|j| app.ui.tree.find(select_option(kind, j)))
            .collect();
        assert!(rows.len() > option, "{kind:?} rows {}", rows.len());
        tap(&mut app, select_option(kind, option));
        assert_eq!(app.live.menu, None);
        app
    };
    let a = pick(Step::Category, IntroSelect::Category, 1);
    assert_eq!(a.live.selected_category(), "Gaming");
    let b = pick(Step::Forward, IntroSelect::Platform, 3);
    assert_eq!(b.live.platform, 3);
    let c = pick(Step::Goal, IntroSelect::Currency, 1);
    assert_eq!(c.live.currency, 1);
    let mut g = app_at(1280.0, 800.0, Step::Goal);
    tap(&mut g, select_trigger(IntroSelect::Goal));
    assert_eq!(g.live.menu, Some(IntroSelect::Goal));
    tap(&mut g, select_trigger(IntroSelect::Goal));
    assert_eq!(g.live.menu, None);
}

fn app_at(w: f32, h: f32, step: Step) -> App {
    let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
    app.show(StillView::Live(step));
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

#[test]
fn every_dashboard_step_stays_inside_the_window_and_apart_at_every_size() {
    for step in STEPS {
        for (w, h) in SIZES {
            let app = app_at(w, h, step);
            let scroll = app
                .ui
                .tree
                .find(page_scroll())
                .map(|i| app.ui.tree.nodes[i as usize].rect);
            let mut controls = Vec::new();
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                let clipped = scroll.is_some_and(|s| n.rect.y >= s.bottom() && n.rect.y < h);
                if n.focusable()
                    && n.rect.w > 0.0
                    && n.rect.bottom() > 0.0
                    && n.rect.y < h
                    && !clipped
                {
                    controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
                }
            }
            assert!(!controls.is_empty(), "{step:?} at {w}");
            let window = Rect::new(0.0, 0.0, w, h);
            for c in &controls {
                assert!(
                    c.value.x >= -0.5 && c.value.right() <= window.right() + 0.5,
                    "{} sideways at {w} for {step:?}: {:?}",
                    c.label,
                    c.value
                );
            }
            let pairs = overlapping_pairs(&controls, 0.5);
            assert!(pairs.is_empty(), "overlap at {w} for {step:?}: {pairs:?}");
        }
    }
}

#[test]
fn the_dashboard_is_one_column_when_compact_and_two_columns_when_wide() {
    use zap_glass::live_dashboard::{open_topup, own_host};
    let narrow = offline_at(390.0, 844.0);
    let wide = offline_at(1280.0, 800.0);
    let rect = |a: &App, id| a.ui.responses.get(id).rect;
    let w = |id| rect(&wide, id);
    let n = |id| rect(&narrow, id);
    assert!(
        n(open_topup()).y > n(own_host()).bottom(),
        "stacked when compact"
    );
    assert!(n(copy_key()).x > 0.0 && n(open_topup()).right() <= 390.0);
    assert!(
        w(open_topup()).y > w(own_host()).bottom(),
        "wallet under the key card"
    );
    assert!(w(open_topup()).right() <= 232.0 + 400.0 + 8.0);
}

#[test]
fn the_stream_key_is_hidden_until_asked_for() {
    assert_eq!(shown_key("abc", false), HIDDEN);
    assert_eq!(shown_key("abc", true), "abc");
    assert_eq!(shown_key("", false), "");
}

#[test]
fn the_stream_key_is_never_painted() {
    let app = offline_at(390.0, 844.0);
    let key = app.live.current_key().unwrap().key.clone();
    let texts = texts(&app);
    assert!(texts.iter().any(|t| t.starts_with('\u{2022}')), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains(&key)), "{texts:?}");
}

#[test]
fn terms_must_be_ticked_before_accept_sends_them() {
    use zap_glass::live_dashboard::tos_check;
    let mut app = offline_at(390.0, 844.0);
    app.live.account.as_mut().unwrap().tos_accepted = false;
    frames(&mut app);
    tap(&mut app, accept_tos());
    assert!(!app.live.intents.contains(&LiveIntent::AcceptTos));
    tap(&mut app, tos_check());
    tap(&mut app, accept_tos());
    assert!(app.live.intents.contains(&LiveIntent::AcceptTos));
}

#[test]
fn declining_the_terms_leaves_the_dashboard() {
    use zap_glass::live_dashboard::tos_decline;
    let mut app = offline_at(1280.0, 800.0);
    app.open(Page::Live);
    app.live.account.as_mut().unwrap().tos_accepted = false;
    frames(&mut app);
    tap(&mut app, tos_decline());
    assert_eq!(app.page(), &Page::Home);
}

#[test]
fn the_header_buttons_open_their_dialogs_and_the_dialogs_close() {
    use zap_glass::live_dashboard::{Modal, edit_info, modal_close, open_settings, open_topup};
    for (w, h) in SIZES {
        let mut app = offline_at(w, h);
        for (open, modal) in [
            (edit_info(), Modal::Info),
            (open_settings(), Modal::Settings),
            (open_topup(), Modal::Topup),
        ] {
            tap(&mut app, open);
            assert_eq!(app.live.modal, Some(modal), "{w}x{h}");
            tap(&mut app, modal_close());
            assert_eq!(app.live.modal, None, "{w}x{h} {modal:?}");
        }
    }
}

#[test]
fn the_account_is_refreshed_each_minute_but_not_under_an_open_dialog() {
    use zap_glass::live_dashboard::Modal;
    let mut app = offline_at(1280.0, 800.0);
    app.live.intents.clear();
    app.live.modal = Some(Modal::Info);
    app.live.tick(120.0);
    assert!(app.live.intents.is_empty());
    app.live.modal = None;
    app.live.tick(61.0);
    assert_eq!(app.live.intents, vec![LiveIntent::Refresh]);
}

#[test]
fn copying_sends_the_key_and_the_url_of_the_chosen_quality() {
    let mut app = offline_at(1280.0, 800.0);
    tap(&mut app, endpoint_chip(1));
    let e = app.live.current_key().unwrap().clone();
    tap(&mut app, copy_key());
    tap(&mut app, copy_url());
    assert!(app.live.intents.contains(&LiveIntent::Copy(e.key)));
    assert!(app.live.intents.contains(&LiveIntent::Copy(e.url)));
}

#[test]
fn the_quality_cards_read_like_the_site() {
    let e = |name: &str, capability: &str, unit: &str| EndpointView {
        name: name.into(),
        url: String::new(),
        key: String::new(),
        capabilities: vec![capability.into()],
        cost_unit: unit.into(),
        cost_rate: 2.5,
    };
    let good = e("RTMP-Good", "variant:2160:20000000", "min");
    assert_eq!(good.label(), "Good");
    assert_eq!(good.top_quality().as_deref(), Some("2160p"));
    assert_eq!(good.sats_per_hour(), 150.0);
    let raw = e("rtmps-Basic", "variant:source", "hour");
    assert_eq!(raw.label(), "Basic");
    assert_eq!(raw.top_quality().as_deref(), Some("as sent"));
    assert_eq!(raw.sats_per_hour(), 2.5);
    assert_eq!(e("x", "dvr:24", "min").top_quality(), None);
}

#[test]
fn the_dearest_quality_comes_first_as_on_the_site() {
    let endpoint = |name: &str, rate: f32| {
        serde_json::json!({
            "name": name, "url": "rtmp://x", "key": "k", "capabilities": [],
            "cost": {"unit": "min", "rate": rate}
        })
    };
    let info: zap_stream_api_common::AccountInfo = serde_json::from_value(serde_json::json!({
        "endpoints": [endpoint("Basic", 0.01), endpoint("Good", 2.5)],
        "balance": 0,
        "tos": {"accepted": true, "link": ""},
        "forwards": [],
        "details": null,
        "has_nwc": false
    }))
    .unwrap();
    let view = zap_glass::live_screen::AccountView::from(&info);
    let names: Vec<_> = view.endpoints.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Good", "Basic"]);
}

fn frames(app: &mut App) {
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
    }
}

fn offline_at(w: f32, h: f32) -> App {
    let mut app = app_at(w, h, Step::Dashboard);
    app.live.status = Status::Unknown;
    frames(&mut app);
    app
}

fn texts(app: &App) -> Vec<String> {
    let tree = &app.ui.tree;
    tree.nodes
        .iter()
        .map(|n| tree.node_text(n).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

#[test]
fn a_patch_from_the_form_carries_every_field_the_api_takes() {
    let f = InfoForm {
        title: " T ".into(),
        summary: "S".into(),
        image: "https://x/i.png".into(),
        tags: vec!["a".into(), "internal:music".into()],
        content_warning: true,
        goal: "g".into(),
    };
    let v = serde_json::to_value(f.to_patch()).unwrap();
    for k in [
        "title",
        "summary",
        "image",
        "tags",
        "content_warning",
        "goal",
    ] {
        assert!(!v[k].is_null(), "{k} missing");
    }
    assert_eq!(v["title"], "T");
    assert_eq!(f.category_tag(), Some("internal:music"));
    assert_eq!(f.plain_tags(), vec!["a".to_string()]);
}

#[test]
fn summary_numbers_read_as_text() {
    assert_eq!(duration_text(5_025), "1h 23m 45s");
    assert_eq!(duration_text(61), "1m 01s");
    let s = SummaryView::default();
    assert_eq!(s.viewers, None);
}

fn core_routes() -> Option<Vec<String>> {
    let home = std::env::var("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap()).join(".cargo"));
    let checkouts = home.join("git/checkouts");
    for dir in std::fs::read_dir(checkouts).ok()?.flatten() {
        if !dir
            .file_name()
            .to_string_lossy()
            .starts_with("zap-stream-core-")
        {
            continue;
        }
        for rev in std::fs::read_dir(dir.path()).ok()?.flatten() {
            let file = rev
                .path()
                .join("crates/zap-stream-api-common/src/api_axum.rs");
            if let Ok(text) = std::fs::read_to_string(file) {
                let mut routes: Vec<String> = text
                    .lines()
                    .filter_map(|l| {
                        let l = l.trim();
                        l.strip_prefix('"')
                            .and_then(|r| r.strip_suffix("\","))
                            .filter(|r| r.starts_with("/api/v1/"))
                            .map(str::to_string)
                    })
                    .collect();
                routes.sort();
                routes.dedup();
                return Some(routes);
            }
        }
    }
    None
}

#[test]
fn every_route_of_the_api_crate_has_a_request_builder_and_back() {
    let Some(routes) = core_routes() else {
        panic!("the zap-stream-api-common checkout is missing, run cargo fetch");
    };
    assert!(routes.len() >= 10, "{routes:?}");
    let mut ours: Vec<String> = ENDPOINTS
        .iter()
        .map(|e| format!("{API_PREFIX}{}", e.path))
        .collect();
    ours.sort();
    ours.dedup();
    for r in &routes {
        assert!(ours.contains(r), "route {r} has no endpoint spec");
    }
    for o in &ours {
        assert!(
            routes.contains(o),
            "endpoint {o} is not a route of the crate"
        );
    }
}

#[test]
fn the_request_builder_fills_ids_queries_and_refuses_bad_ones() {
    for e in &ENDPOINTS {
        let arg = e.path.contains("{id}").then_some("7");
        let url = request_url("http://127.0.0.1:1/", e, arg, &[]).unwrap();
        assert!(url.starts_with("http://127.0.0.1:1/api/v1/"), "{url}");
        assert!(!url.contains('{'), "{url}");
        if arg.is_some() {
            assert!(request_url("http://h", e, None, &[]).is_err());
            assert!(request_url("http://h", e, Some("a/b"), &[]).is_err());
        } else {
            assert!(request_url("http://h", e, Some("7"), &[]).is_err());
        }
    }
    let u = request_url(
        "http://h",
        spec("history"),
        None,
        &[("page", "0".into()), ("limit", "50".into())],
    )
    .unwrap();
    assert_eq!(u, "http://h/api/v1/history?page=0&limit=50");
}
