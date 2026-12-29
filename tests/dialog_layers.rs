mod support;

use glass_bench::SizeClass;
use glass_bench::core::Color;
use glass_bench::render::{Item, Painter};
use glass_bench::ui::effects::Cmd;
use glass_bench::widgets::{DrawOp, FixedMeasure, Id, Kind};
use support::{VIEWER, app_with};
use zap_glass::app::{App, StillView};
use zap_glass::live_dashboard::Modal;
use zap_glass::live_screen::Step;
use zap_glass::screen::{PAGE_NAMES, drawer_panel, nav_dialog};

fn settle(app: &mut App) {
    let mut m = FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn rect_of(app: &App, id: Id) -> Option<[f32; 4]> {
    let i = app.ui.tree.find(id)?;
    let r = app.ui.tree.nodes[i as usize].rect;
    Some([r.x, r.y, r.w, r.h])
}

fn above_scrim(p: &Painter, w: f32, h: f32) -> Vec<[f32; 4]> {
    let quads = p.items.iter().filter_map(|i| match i {
        Item::Quad(q, _) => Some(q),
        _ => None,
    });
    let mut after = quads.skip_while(|q| !(q.rect == [0.0, 0.0, w, h] && q.c0[3] < 0.99));
    assert!(after.next().is_some(), "no scrim");
    after.map(|q| q.rect).collect()
}

fn leaks(app: &mut App, w: f32, h: f32, dialog: Id) -> Vec<[f32; 4]> {
    let painted = app.paint(w, h, None);
    let i = app.ui.tree.find(dialog).expect("dialog open") as usize;
    let end = app.ui.tree.nodes[i].end as usize;
    let panel = app.ui.tree.nodes[i + 1].rect;
    let page: Vec<[f32; 4]> = app
        .thumbs
        .iter()
        .filter(|t| {
            app.ui
                .tree
                .find(t.id)
                .is_some_and(|n| !(i..end).contains(&(n as usize)))
        })
        .filter_map(|t| rect_of(app, t.id))
        .collect();
    above_scrim(&painted, w, h)
        .into_iter()
        .filter(|r| r[0] + r[2] > panel.right() + 1.0 || page.contains(r))
        .collect()
}

#[test]
fn nothing_from_the_page_paints_over_the_open_drawer() {
    for (w, h) in [(390.0, 844.0), (412.0, 900.0)] {
        assert!(!SizeClass::of_width_dp(w).side_nav());
        for name in PAGE_NAMES {
            let mut app = app_with(name, w, h, Some(VIEWER));
            app.shell.flyout = true;
            settle(&mut app);
            if name == "popout" {
                assert!(app.ui.tree.find(nav_dialog()).is_none(), "{name} at {w}");
                continue;
            }
            assert!(app.ui.tree.find(nav_dialog()).is_some(), "{name} at {w}");
            let at = app.ui.tree.find(drawer_panel()).unwrap();
            let panel = app.ui.tree.nodes[at as usize].rect;
            let painted = app.paint(w, h, None);
            let quads: Vec<[f32; 4]> = painted
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Quad(q, _) => Some(q.rect),
                    _ => None,
                })
                .collect();
            let at = quads
                .iter()
                .rposition(|r| *r == [0.0, 0.0, panel.w, panel.h])
                .expect("drawer painted");
            let tree = &app.ui.tree;
            let dialog = tree.find(nav_dialog()).unwrap() as usize;
            let inside = dialog..tree.nodes[dialog].end as usize;
            let page: Vec<[f32; 4]> = tree
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, n)| !inside.contains(i) && n.kind == Kind::Picture)
                .map(|(_, n)| [n.rect.x, n.rect.y, n.rect.w, n.rect.h])
                .chain(app.thumbs.iter().filter_map(|t| {
                    let n = tree.find(t.id)? as usize;
                    let r = tree.nodes[n].rect;
                    (!inside.contains(&n)).then_some([r.x, r.y, r.w, r.h])
                }))
                .collect();
            let over: Vec<_> = quads[at..]
                .iter()
                .filter(|r| r[0] + r[2] > panel.w + 1.0 || page.contains(r))
                .collect();
            assert!(over.is_empty(), "{name} at {w}: {over:?}");
        }
    }
}

#[test]
fn every_dialog_draws_the_sites_black_scrim_over_a_blurred_page() {
    let theme = zap_glass::theme::app_theme();
    assert_eq!(theme.panel.scrim_color, Some(Color::BLACK));
    assert_eq!(theme.panel.scrim_alpha, 0.7);
    type Open = Box<dyn Fn(&mut App)>;
    let show = |view: StillView| -> Open { Box::new(move |app| app.show(view)) };
    let dashboard = |change: fn(&mut zap_glass::live_screen::LiveScreen)| -> Open {
        Box::new(move |app| {
            app.show(StillView::Live(Step::Dashboard));
            change(&mut app.live);
        })
    };
    let dialogs: [(&str, &str, Open); 11] = [
        ("zap", "stream", show(StillView::Zap)),
        ("share", "stream", show(StillView::ShareCompose)),
        ("sign in", "home", show(StillView::Login)),
        ("private key", "home", show(StillView::LoginKey)),
        ("remote signer", "home", show(StillView::LoginRemote)),
        ("create account", "home", show(StillView::Signup)),
        (
            "schedule a show",
            "home",
            dashboard(|l| {
                l.modal = Some(Modal::Settings);
                l.settings.sub = Some(zap_glass::dashboard_settings::Sub::Schedule);
            }),
        ),
        (
            "terms",
            "home",
            dashboard(|l| l.account.as_mut().unwrap().tos_accepted = false),
        ),
        (
            "edit stream",
            "home",
            dashboard(|l| l.modal = Some(Modal::Info)),
        ),
        (
            "settings",
            "home",
            dashboard(|l| l.modal = Some(Modal::Settings)),
        ),
        ("topup", "home", dashboard(|l| l.modal = Some(Modal::Topup))),
    ];
    for (what, page, open) in dialogs {
        for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
            let mut app = app_with(page, w, h, Some(VIEWER));
            open(&mut app);
            settle(&mut app);
            app.paint(w, h, None);
            let at = app
                .ui
                .dialog_op
                .unwrap_or_else(|| panic!("{what} at {w}: no dialog"));
            assert!(
                matches!(
                    app.ui.ops[at..],
                    [
                        DrawOp::Snapshot,
                        DrawOp::Fx(Cmd::Blur { .. }),
                        DrawOp::Rect { color, .. },
                        DrawOp::Snapshot,
                        ..
                    ] if color == Color::BLACK.alpha(0.7)
                ),
                "{what} at {w}: {:?}",
                &app.ui.ops[at..at + 4]
            );
        }
    }
}

#[test]
fn nothing_from_the_page_paints_over_the_settings_dialog() {
    let mut app = app_with("home", 390.0, 844.0, Some(VIEWER));
    app.show(StillView::Live(Step::Dashboard));
    app.live.modal = Some(Modal::Settings);
    settle(&mut app);
    let over = leaks(
        &mut app,
        390.0,
        844.0,
        zap_glass::live_dashboard::modal_dialog(),
    );
    assert!(over.is_empty(), "{over:?}");
}

#[test]
fn nothing_from_the_page_paints_over_the_zap_dialog() {
    let mut app = app_with("stream", 390.0, 844.0, Some(VIEWER));
    app.chat.zap.open = true;
    settle(&mut app);
    let dialog = zap_glass::chat_screen::zap_dialog();
    let over = leaks(&mut app, 390.0, 844.0, dialog);
    assert!(over.is_empty(), "{over:?}");
}
