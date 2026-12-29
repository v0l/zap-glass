use glass_bench::check::tap_target_ok;
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, scale_for};
use zap_glass::screen::Page;
use zap_glass::upload_page::{
    choose_file, clear, generate, manage, publish_button, server_add, server_remove, servers_close,
    servers_dialog, thumbnail, video,
};

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn upload(width: f32, height: f32) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(width, height, 1.0),
        Page::Upload,
        Vec::new(),
        0,
    );
    app.ui.inspect = true;
    frames(&mut app, &[]);
    app
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn texts(app: &App) -> Vec<String> {
    app.ui
        .named_parts()
        .filter(|s| s.name.starts_with("problem."))
        .map(|s| app.ui.tree.node_text(s.node).to_string())
        .collect()
}

#[test]
fn nothing_is_cut_off_at_phone_width_and_publish_waits_for_the_uploads() {
    let mut app = upload(390.0, 4000.0);
    let ids = [
        video(),
        choose_file(),
        thumbnail(),
        generate(),
        publish_button(),
        manage(),
        clear(),
    ];
    for id in ids {
        let i = app.ui.tree.find(id).expect("control shown") as usize;
        let n = &app.ui.tree.nodes[i];
        let r = n.rect;
        assert!(
            r.x >= 0.0 && r.x + r.w <= 390.0 && r.w > 0.0,
            "{id:?} {r:?}"
        );
        assert_eq!(n.disabled(), id == publish_button(), "{id:?}");
        if n.focusable() && !n.disabled() {
            let hit = app.ui.hit_rect(i);
            assert!(
                tap_target_ok(hit, app.ui.scale.factor, MIN_TOUCH_DP),
                "{id:?} {hit:?}"
            );
        }
    }
    tap(&mut app, manage());
    for id in [server_add(), server_remove(0), servers_close()] {
        let i = app.ui.tree.find(id).expect("control shown") as usize;
        let r = app.ui.tree.nodes[i].rect;
        assert!(r.x >= 0.0 && r.x + r.w <= 390.0, "{id:?} {r:?}");
    }
}

#[test]
fn manage_servers_opens_a_dialog_that_closes() {
    let mut app = upload(1280.0, 800.0);
    assert!(app.ui.tree.find(servers_dialog()).is_none());
    tap(&mut app, manage());
    assert!(app.ui.tree.find(servers_dialog()).is_some());
    tap(&mut app, servers_close());
    assert!(app.ui.tree.find(servers_dialog()).is_none());
}

#[test]
fn clearing_the_draft_empties_the_title() {
    let mut app = upload(1280.0, 2000.0);
    assert_eq!(texts(&app)[0], "#1: Your title is too short");
    let title = app.shell.upload.title_field();
    app.ui.set_focus(title);
    frames(&mut app, &[Event::Text("My first video".to_string())]);
    assert_eq!(texts(&app)[0], "#1: Please upload at least 1 video");
    tap(&mut app, clear());
    let fresh = app.shell.upload.title_field();
    assert_eq!(app.ui.field_text(fresh), "");
    assert_eq!(texts(&app)[0], "#1: Your title is too short");
}
