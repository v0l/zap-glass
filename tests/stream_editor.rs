mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use glass_bench::{Gpu, Rect, Renderer};
use zap_glass::app::{App, StillView};
use zap_glass::artwork::load_fonts;
use zap_glass::dashboard_editor::{self as editor, Draft, StreamStatus};
use zap_glass::model::RawEvent;

fn editor_at(w: f32, h: f32) -> App {
    let mut app = support::app_with("live", w, h, Some(support::VIEWER));
    app.ui.inspect = true;
    app.show(StillView::StreamEditor);
    frames(&mut app);
    app
}

fn frames(app: &mut App) {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    load_fonts(&mut r.text);
    for _ in 0..6 {
        app.frame(&[], 1.0 / 60.0, &mut r);
    }
}

fn named(app: &App) -> BTreeMap<String, Rect> {
    let tree = &app.ui.tree;
    tree.names
        .iter()
        .map(|(i, n)| (n.clone(), tree.nodes[*i as usize].rect))
        .filter(|(n, _)| n.starts_with("editor.") || n.starts_with("dialog"))
        .collect()
}

type Site = [(&'static str, [f32; 4])];

const DESKTOP: &Site = &[
    ("editor.title.label", [0.0, 0.0, 550.0, 20.0]),
    ("editor.title", [0.0, 24.0, 550.0, 40.0]),
    ("editor.summary.label", [0.0, 84.0, 550.0, 20.0]),
    ("editor.summary", [0.0, 108.0, 550.0, 136.0]),
    ("editor.image.label", [0.0, 270.0, 550.0, 20.0]),
    ("editor.image", [0.0, 294.0, 442.0, 40.0]),
    ("editor.upload", [450.0, 294.0, 100.0, 40.0]),
    ("editor.stream.label", [0.0, 354.0, 550.0, 20.0]),
    ("editor.stream", [0.0, 378.0, 550.0, 40.0]),
    ("editor.status.label", [0.0, 462.0, 550.0, 20.0]),
    ("editor.status.live", [0.0, 486.0, 47.0, 28.0]),
    ("editor.status.planned", [55.0, 486.0, 84.0, 28.0]),
    ("editor.status.ended", [146.0, 486.0, 65.0, 28.0]),
    ("editor.category.label", [0.0, 534.0, 550.0, 20.0]),
    ("editor.category", [0.0, 558.0, 550.0, 40.0]),
    ("editor.tags.label", [0.0, 618.0, 550.0, 20.0]),
    ("editor.tags", [0.0, 642.0, 550.0, 38.0]),
    ("editor.goal.label", [0.0, 700.0, 550.0, 20.0]),
    ("editor.goal", [0.0, 724.0, 550.0, 38.0]),
    ("editor.goal.name", [0.0, 770.0, 350.0, 40.0]),
    ("editor.warning", [0.0, 830.0, 550.0, 74.0]),
    ("editor.save", [0.0, 924.0, 550.0, 32.0]),
];

#[test]
fn the_new_stream_form_sits_where_the_site_puts_it() {
    let app = editor_at(1280.0, 800.0);
    let shown = named(&app);
    let origin = shown["editor.title.label"];
    let mut wrong = Vec::new();
    let dialog = shown["dialog"];
    for (got, want) in [dialog.x, dialog.y, dialog.w, dialog.h]
        .into_iter()
        .zip([340.0, 24.0, 600.0, 752.0])
    {
        if (got - want).abs() > 2.0 {
            wrong.push(format!("dialog {dialog:?}"));
            break;
        }
    }
    for (name, site) in DESKTOP {
        let Some(r) = shown.get(*name) else {
            wrong.push(format!("{name} is not shown"));
            continue;
        };
        let got = [r.x - origin.x, r.y - origin.y, r.w, r.h];
        let slack = [2.0, 4.0, 4.0, 2.0];
        if (0..4).any(|i| (got[i] - site[i]).abs() > slack[i]) {
            wrong.push(format!("{name} {got:?} site {site:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_form_stays_inside_the_window_at_every_size() {
    for (w, h, _) in support::SIZES {
        let app = editor_at(w, h);
        let shown = named(&app);
        assert!(shown.contains_key("editor.save"), "{w}x{h}");
        for (name, r) in shown {
            assert!(r.x >= -0.5 && r.right() <= w + 0.5, "{w}x{h} {name} {r:?}");
        }
        assert!(app.ui.tree.find(editor::save()).is_some());
    }
}

fn event(tags: &[&[&str]]) -> RawEvent {
    RawEvent {
        id: String::new(),
        pubkey: support::VIEWER.to_string(),
        created_at: 1,
        kind: 30311,
        content: String::new(),
        sig: String::new(),
        tags: tags
            .iter()
            .map(|t| t.iter().map(|s| s.to_string()).collect())
            .collect(),
    }
}

fn values(tags: &[Vec<String>], name: &str) -> Vec<String> {
    tags.iter()
        .filter(|t| t[0] == name)
        .map(|t| t[1].clone())
        .collect()
}

#[test]
fn each_status_writes_the_tags_the_site_writes() {
    let prior = event(&[&["d", "abc"], &["ends", "50"]]);
    let draft = |status| Draft {
        title: "T1".into(),
        stream: "https://x/a.m3u8".into(),
        recording: "https://x/a.mp4".into(),
        status,
        starts: Some(7),
        tags: vec!["a".into()],
        game: Some("igdb:3".into()),
        goal: "g".into(),
        content_warning: true,
        ..Draft::default()
    };
    for status in StreamStatus::ALL {
        let tags = draft(Some(status)).event_tags(Some(&prior), 100);
        let live = status == StreamStatus::Live;
        let ended = status == StreamStatus::Ended;
        assert_eq!(values(&tags, "d"), ["abc"]);
        assert_eq!(values(&tags, "status"), [status.tag()]);
        assert_eq!(values(&tags, "starts"), ["7"]);
        assert_eq!(values(&tags, "streaming").len(), usize::from(live));
        assert_eq!(values(&tags, "ends"), vec!["50"; usize::from(ended)]);
        assert_eq!(values(&tags, "recording").len(), usize::from(ended));
        assert_eq!(values(&tags, "t"), ["a", "igdb:3"]);
        assert_eq!(values(&tags, "content-warning"), ["nsfw"]);
        assert_eq!(values(&tags, "goal"), ["g"]);
    }
    let fresh = draft(None).event_tags(None, 100);
    assert_eq!(values(&fresh, "d"), ["100"]);
    assert_eq!(values(&fresh, "status"), ["live"]);
}

#[test]
fn an_event_fills_the_form_and_splits_the_category_from_the_tags() {
    let draft = Draft::from_event(&event(&[
        &["title", "Show"],
        &["status", "planned"],
        &["starts", "1798000020"],
        &["t", "rust"],
        &["t", "internal:music"],
        &["content-warning", "nsfw"],
    ]));
    assert_eq!(draft.title, "Show");
    assert_eq!(draft.status, Some(StreamStatus::Planned));
    assert_eq!(draft.tags, ["rust"]);
    assert_eq!(draft.game.as_deref(), Some("internal:music"));
    assert!(draft.content_warning);
    let shown = editor::start_text(1_798_000_020);
    assert_eq!(editor::parse_start(&shown), Some(1_798_000_020));
}

#[test]
fn save_is_refused_for_what_the_site_refuses_and_never_for_an_edit() {
    let good = Draft {
        title: "Hi".into(),
        stream: "HTTPS://x/a.M3U8".into(),
        ..Draft::default()
    };
    assert!(good.can_save(false));
    let bad = [
        Draft {
            title: "H".into(),
            ..good.clone()
        },
        Draft {
            stream: "https://x/a.mp4".into(),
            ..good.clone()
        },
        Draft {
            stream: "rtmp://x/a.m3u8".into(),
            ..good.clone()
        },
        Draft {
            image: "cover.png".into(),
            ..good.clone()
        },
    ];
    for d in bad {
        assert!(!d.can_save(false), "{d:?}");
        assert!(d.can_save(true));
    }
}

#[test]
fn a_goal_is_made_only_with_a_name_and_an_amount_and_usd_converts() {
    let mut d = Draft {
        goal_name: "Mic".into(),
        ..Draft::default()
    };
    assert_eq!(d.new_goal(), None);
    d.goal_amount = "21".into();
    assert_eq!(d.new_goal(), Some(("Mic", 21.0)));
    d.goal = "chosen".into();
    assert_eq!(d.new_goal(), None);
    assert_eq!(editor::usd_to_sats(100.0, 100_000.0), 100_000);
    assert_eq!(editor::usd_to_sats(100.0, 0.0), 0);
}
