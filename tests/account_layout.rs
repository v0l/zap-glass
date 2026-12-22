use glass_bench::Rect;
use glass_bench::check::{Labelled, outside, overlapping_pairs};
use glass_bench::widgets::FixedMeasure;
use zap_glass::app::{App, StillView, scale_for};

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
        let scroll = app
            .ui
            .tree
            .find(zap_glass::account_screen::page_scroll())
            .map(|i| app.ui.tree.nodes[i as usize].rect);
        for (i, n) in app.ui.tree.nodes.iter().enumerate() {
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
fn the_login_screen_fits_every_width_without_sideways_overflow() {
    controls_stay_inside_and_apart(StillView::Login);
}

#[test]
fn the_account_screen_fits_every_width_without_sideways_overflow() {
    controls_stay_inside_and_apart(StillView::Account);
}

#[test]
fn the_login_form_is_one_column_when_compact_and_two_up_when_wider() {
    use zap_glass::account_screen::{bunker_field, qr_node};
    let narrow = app_at(390.0, 844.0, StillView::Login);
    let wide = app_at(1280.0, 800.0, StillView::Login);
    let nf = narrow.ui.responses.get(bunker_field()).rect;
    let nq = narrow
        .ui
        .tree
        .find(qr_node())
        .map(|i| narrow.ui.tree.nodes[i as usize].rect)
        .unwrap();
    assert!(nq.y >= nf.bottom(), "qr below the field when compact");
    let wf = wide.ui.responses.get(bunker_field()).rect;
    let wq = wide
        .ui
        .tree
        .find(qr_node())
        .map(|i| wide.ui.tree.nodes[i as usize].rect)
        .unwrap();
    assert!(wq.x >= wf.right() - 0.5, "qr beside the field when wide");
}
