use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs};
use glass_bench::core::input::{Event, Point, TouchPhase};
use glass_bench::core::text_focus::{KeyboardHint, KeyboardRequest};
use glass_bench::render::Item;
use glass_bench::widgets::{FixedMeasure, Kind};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::login_screen::{login_dialog, login_scroll};

const SIZES: [(f32, f32); 4] = [
    (390.0, 844.0),
    (412.0, 900.0),
    (1280.0, 800.0),
    (1920.0, 1080.0),
];

fn app_at(w: f32, h: f32, view: StillView) -> App {
    let mut app = App::new(zap_glass::theme::app_look(), scale_for(w, h, 1.0));
    app.show(view);
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    app
}

fn controls_stay_inside_and_apart(view: StillView) {
    for (w, h) in SIZES {
        let app = app_at(w, h, view);
        let window = Rect::new(0.0, 0.0, w, h);
        let mut controls = Vec::new();
        let dialog = app.ui.tree.find(login_dialog()).map(|i| i as usize);
        let inside = dialog.map(|i| i + 1..app.ui.tree.nodes[i].end as usize);
        let scroll = app
            .ui
            .tree
            .find(if dialog.is_some() {
                login_scroll()
            } else {
                zap_glass::account_screen::page_scroll()
            })
            .map(|i| app.ui.tree.nodes[i as usize].rect);
        for (i, n) in app.ui.tree.nodes.iter().enumerate() {
            if inside.as_ref().is_some_and(|r| !r.contains(&i)) {
                continue;
            }
            let clipped = scroll.is_some_and(|s| {
                n.rect.y >= s.bottom()
                    && n.rect.y < h
                    && n.rect.x >= s.x
                    && n.rect.right() <= s.right()
            });
            if n.focusable() && n.rect.w > 0.0 && n.rect.bottom() > 0.0 && n.rect.y < h && !clipped
            {
                controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
            }
        }
        assert!(!controls.is_empty(), "{view:?} at {w}");
        for c in &controls {
            assert!(
                c.value.x >= -0.5 && c.value.right() <= window.right() + 0.5,
                "{} sideways outside at {w} for {view:?}: {:?}",
                c.label,
                c.value
            );
        }
        let _ = outside;
        let pairs = overlapping_pairs(&controls, 0.5);
        assert!(pairs.is_empty(), "overlap at {w} for {view:?}: {pairs:?}");
    }
}

#[test]
fn the_login_qr_is_clipped_to_the_scrolled_dialog() {
    let (w, h) = (390.0, 500.0);
    let mut app = app_at(w, h, StillView::LoginRemote);
    app.show_qr("nostrconnect://example");
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    let painted = app.paint(w, h, None);
    let modules: Vec<_> = painted
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Quad(q, _) if q.c0 == [0.0, 0.0, 0.0, 1.0] && q.rect[2] < 20.0 => Some(q.clip),
            _ => None,
        })
        .collect();
    assert!(!modules.is_empty(), "no modules painted");
    let at = app.ui.tree.find(login_scroll()).unwrap();
    let view = app.ui.tree.nodes[at as usize].rect;
    let out = view.y - modules[0][1];
    let scrolled = [
        view.x - out,
        view.y - out,
        view.w + out * 2.0,
        view.h + out * 2.0,
    ];
    assert!(
        out >= 0.0 && out < view.y && modules.iter().all(|clip| *clip == scrolled),
        "modules not clipped to the scroll {view:?}: {:?}",
        modules[0]
    );
}

fn tap(app: &mut App, m: &mut FixedMeasure, r: Rect) {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        let at = Point {
            x: r.x + r.w / 2.0,
            y: r.y + r.h / 2.0,
        };
        app.frame(&[Event::Touch { id: 1, phase, at }], 1.0 / 60.0, m);
    }
}

#[test]
fn a_tapped_field_asks_for_the_keyboard_takes_text_and_stays_above_it() {
    use zap_glass::login_screen::bunker_field;
    for (w, h) in [(390.0, 844.0), (412.0, 900.0)] {
        let mut app = app_at(w, h, StillView::LoginRemote);
        let mut m = FixedMeasure::default();
        app.keyboard_requests();
        let at = app.ui.responses.get(bunker_field()).rect;
        tap(&mut app, &mut m, at);
        assert_eq!(
            app.keyboard_requests(),
            vec![KeyboardRequest::Show(KeyboardHint::Url)]
        );
        app.frame(&[Event::Text("abc".into())], 1.0 / 60.0, &mut m);
        assert_eq!(app.ui.field_text(bunker_field()), "abc");
        let keyboard = h - at.y - 8.0;
        app.set_safe_area([0.0, 0.0, 0.0, keyboard]);
        for _ in 0..120 {
            app.frame(&[], 1.0 / 60.0, &mut m);
        }
        let r = app.ui.responses.get(bunker_field()).rect;
        assert!(
            r.h > 0.0 && r.y >= 0.0 && r.bottom() <= h - keyboard + 0.5,
            "{r:?} under a keyboard of {keyboard} at {w}x{h}"
        );
    }
}

#[test]
fn the_login_screen_fits_every_width_without_sideways_overflow() {
    controls_stay_inside_and_apart(StillView::Login);
    controls_stay_inside_and_apart(StillView::LoginKey);
    controls_stay_inside_and_apart(StillView::LoginRemote);
    controls_stay_inside_and_apart(StillView::Signup);
    controls_stay_inside_and_apart(StillView::SignupWallet);
    controls_stay_inside_and_apart(StillView::SignupKey);
}

#[test]
fn the_account_screen_fits_every_width_without_sideways_overflow() {
    controls_stay_inside_and_apart(StillView::Account);
}

#[test]
fn the_login_form_is_one_column_at_every_width() {
    use zap_glass::login_screen::bunker_field;
    for (w, h) in SIZES {
        let app = app_at(w, h, StillView::LoginRemote);
        let field = app.ui.responses.get(bunker_field()).rect;
        let painted = app.ui.tree.nodes.iter();
        let qr = painted
            .filter(|n| n.kind == Kind::Qr)
            .map(|n| n.rect)
            .next()
            .unwrap();
        assert!(qr.y >= field.bottom(), "qr below the field at {w}");
    }
}
