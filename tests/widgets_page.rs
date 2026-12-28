use std::sync::Arc;
use std::time::Duration;

use glass_bench::check::tap_target_ok;
use glass_bench::core::input::{Button, Event, Point};
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use zap_glass::app::{App, scale_for};
use zap_glass::auth::Auth;
use zap_glass::clipboard::MemorySink;
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::vault::MemoryStore;
use zap_glass::widgets_page::{
    Overlay, channel_field, connect_account, copy_url, decay_field, show_badges,
};

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn widgets(width: f32, height: f32) -> App {
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(width, height, 1.0),
        Page::Widgets,
        Vec::new(),
        0,
    );
    app.ui.inspect = true;
    frames(&mut app, &[]);
    app
}

fn signed_in(width: f32, height: f32) -> (App, Arc<MemorySink>, String) {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    let keys = Keys::generate();
    auth.login_local(&keys).unwrap();
    let c = Controller::new(
        auth,
        Duration::from_secs(1),
        Duration::from_secs(1),
        vec!["ws://127.0.0.1:1".to_string()],
    )
    .unwrap();
    let sink = Arc::new(MemorySink::default());
    c.configure_live_with("http://127.0.0.1:1", Duration::from_secs(1), sink.clone());
    let mut app = widgets(width, height);
    app.attach(c);
    frames(&mut app, &[]);
    let npub = app.account.session.as_ref().unwrap().npub.clone();
    (app, sink, npub)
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

#[test]
fn a_signed_out_viewer_is_asked_to_log_in_and_sees_no_url() {
    let app = widgets(1280.0, 800.0);
    let title = app
        .ui
        .named_parts()
        .find(|s| s.name == "title")
        .expect("a title");
    assert_eq!(title.node.rect.x, 232.0);
    assert!(app.ui.tree.find(copy_url(0)).is_none());
    assert!(app.ui.tree.find(show_badges()).is_none());
}

#[test]
fn nothing_is_cut_off_at_phone_width() {
    let (app, _, _) = signed_in(390.0, 4000.0);
    let mut ids: Vec<Id> = (0..Overlay::ALL.len()).map(copy_url).collect();
    ids.extend([show_badges(), decay_field(), channel_field()]);
    ids.extend((0..3).map(connect_account));
    for id in ids {
        let i = app.ui.tree.find(id).expect("control shown");
        let n = &app.ui.tree.nodes[i as usize];
        let r = n.rect;
        assert!(
            r.x >= 0.0 && r.x + r.w <= 390.0 && r.w > 0.0,
            "{id:?} {r:?}"
        );
        if n.focusable() {
            let hit = app.ui.hit_rect(i as usize);
            assert!(
                tap_target_ok(hit, app.ui.scale.factor, MIN_TOUCH_DP),
                "{id:?} {hit:?}"
            );
        }
    }
}

#[test]
fn each_copy_button_puts_its_overlay_url_on_the_clipboard() {
    let (mut app, sink, npub) = signed_in(1280.0, 4000.0);
    for (i, overlay) in Overlay::ALL.into_iter().enumerate() {
        tap(&mut app, copy_url(i));
        assert_eq!(
            sink.last.lock().unwrap().as_deref(),
            Some(overlay.url(&npub, true, "").as_str())
        );
    }
}

#[test]
fn hiding_badges_changes_the_copied_chat_url() {
    let (mut app, sink, npub) = signed_in(390.0, 4000.0);
    tap(&mut app, show_badges());
    tap(&mut app, copy_url(3));
    assert_eq!(
        sink.last.lock().unwrap().as_deref(),
        Some(Overlay::Chat.url(&npub, false, "").as_str())
    );
}
