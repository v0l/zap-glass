mod support;

use glasswork::core::input::{Button, Event, Mods, Point};
use glasswork::widgets::{FixedMeasure, Id};
use support::{VIEWER, app_with};
use zap_glass::account_screen::SessionView;
use zap_glass::app::App;
use zap_glass::config::{ConfigStore, LANGUAGE_SETTING, RedbStore};
use zap_glass::i18n::{LANGUAGES, Translator};
use zap_glass::screen::{
    Page, create, create_item, language_button, language_item, language_scroll, login_button,
};
use zap_glass::upload_page::{choose_file, generate, video};
use zap_glass::upload_session::UploadIntent;

const SIZES: [(f32, f32); 2] = [(1280.0, 800.0), (390.0, 844.0)];

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn click(app: &mut App, id: Id) {
    let r = app.ui.responses.get(id).rect;
    assert!(r.w > 0.0, "{id:?} is not on screen");
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    frames(app, &[Event::PointerMoved(at)]);
    for down in [true, false] {
        let button = Button::Left;
        frames(app, &[Event::PointerButton { button, down }]);
    }
}

fn reveal(app: &mut App, id: Id) {
    for _ in 0..40 {
        let r = app.ui.responses.get(id).rect;
        let at = Point {
            x: r.x + r.w / 2.0,
            y: r.y + r.h / 2.0,
        };
        frames(app, &[Event::PointerMoved(at)]);
        if app.ui.hovered() == id {
            return;
        }
        let over = app.ui.responses.get(language_scroll()).rect;
        let inside = Point {
            x: over.x + over.w / 2.0,
            y: over.y + over.h / 2.0,
        };
        let wheel = Event::Wheel {
            dx: 0.0,
            dy: -2.0,
            lines: true,
            mods: Mods::default(),
        };
        frames(app, &[Event::PointerMoved(inside), wheel]);
    }
    panic!("{id:?} cannot be scrolled to");
}

fn home(size: (f32, f32), viewer: Option<&str>) -> App {
    let mut app = app_with("home", size.0, size.1, viewer);
    frames(&mut app, &[]);
    app
}

fn shows(app: &App, wanted: &str) -> bool {
    app.ui.tree.nodes.iter().any(|n| {
        let (from, len) = n.text;
        app.ui.tree.text.get(from as usize..(from + len) as usize) == Some(wanted)
    })
}

#[test]
fn the_plus_button_opens_upload_and_widgets() {
    for size in SIZES {
        for (i, page) in [(0, Page::Upload), (1, Page::Widgets)] {
            let mut app = home(size, Some(VIEWER));
            click(&mut app, create());
            click(&mut app, create_item(i));
            assert_eq!(app.page(), &page, "{size:?}");
            assert!(!app.shell.create_menu);
        }
    }
}

#[test]
fn the_language_button_changes_the_language_and_keeps_it() {
    let german = LANGUAGES.iter().position(|l| l.code == "de-DE").unwrap();
    for size in SIZES {
        let dir = tempfile::tempdir().unwrap();
        let store = std::rc::Rc::new(RedbStore::open(&dir.path().join("settings.redb")).unwrap());
        let mut app = home(size, None);
        app.use_settings(store.clone()).unwrap();
        app.set_language("en-US");
        frames(&mut app, &[]);
        click(&mut app, language_button());
        assert!(shows(&app, "Deutsch (Deutschland)"), "{size:?}");
        reveal(&mut app, language_item(german));
        click(&mut app, language_item(german));
        assert_eq!(app.language(), "de-DE");
        assert!(shows(&app, "DE"), "{size:?}");
        assert!(shows(&app, "Anmelden"), "{size:?}");
        assert!(app.ui.responses.get(login_button()).rect.w > 0.0);
        assert_eq!(
            store.get(LANGUAGE_SETTING).unwrap().as_deref(),
            Some("de-DE")
        );
    }
}

#[test]
fn every_language_can_be_reached_in_the_menu() {
    for size in SIZES {
        let mut app = home(size, None);
        click(&mut app, language_button());
        for i in 0..LANGUAGES.len() {
            reveal(&mut app, language_item(i));
        }
    }
}

fn texts(app: &App) -> Vec<String> {
    let nodes = app.ui.tree.nodes.iter();
    nodes
        .map(|n| {
            let (from, len) = n.text;
            let text = app.ui.tree.text.get(from as usize..(from + len) as usize);
            text.unwrap_or_default().to_string()
        })
        .collect()
}

fn content() -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for e in support::all_events() {
        for tag in e.tags.iter().filter(|t| t.len() > 1) {
            if matches!(tag[0].as_str(), "title" | "summary" | "alt") {
                out.insert(tag[1].clone());
            }
        }
        if let Ok(meta) = serde_json::from_str::<serde_json::Value>(&e.content) {
            for key in ["name", "display_name", "about"] {
                out.extend(meta[key].as_str().map(str::to_string));
            }
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

#[test]
fn what_people_wrote_is_never_translated() {
    let written = content();
    for language in &LANGUAGES {
        for name in zap_glass::screen::PAGE_NAMES {
            let mut app = app_with(name, 1280.0, 800.0, Some(VIEWER));
            frames(&mut app, &[]);
            let english = texts(&app);
            app.set_language(language.code);
            frames(&mut app, &[]);
            for (before, after) in english.iter().zip(texts(&app)) {
                if written.contains(before) && Translator::default().translate(before).is_none() {
                    let fixed = ["Music", "Gaming", "Talk", "Art", "Chat", "Live"];
                    if !fixed.contains(&before.as_str()) {
                        assert_eq!(before, &after, "{name} {}", language.code);
                    }
                }
            }
        }
    }
}

#[test]
fn a_chat_message_that_reads_like_a_label_stays_as_written() {
    let mut app = app_with("stream", 1280.0, 3000.0, Some(VIEWER));
    let stream = app
        .view
        .streams
        .iter()
        .find(|s| s.id == zap_glass::screen::SAMPLE_STREAM_ID)
        .unwrap();
    let scope = zap_glass::chat::Scope::of(stream);
    let mut events = zap_glass::chat::sample_events(&scope);
    let now = app.view.now;
    for (i, e) in events.iter_mut().filter(|e| e.kind == 1311).enumerate() {
        e.content = "Settings".to_string();
        e.created_at = now - i as u64;
    }
    frames(&mut app, &[]);
    app.seed_chat(&events, true);
    app.set_language("de-DE");
    frames(&mut app, &[]);
    assert!(texts(&app).iter().any(|t| t.contains("Settings")));
}

#[test]
fn every_listed_language_is_translated() {
    for language in &LANGUAGES {
        let t = Translator::new(language.code).unwrap();
        let strings = ["Login", "Stream ended", "Live now", "Upload", "Settings"];
        let changed = strings.iter().filter(|s| t.translate(s).is_some()).count();
        if language.code == "en-US" {
            assert_eq!(changed, 0);
        } else {
            assert!(changed > 0, "{}", language.code);
        }
        zap_glass::config::validate(LANGUAGE_SETTING, language.code).unwrap();
    }
    assert!(zap_glass::config::validate(LANGUAGE_SETTING, "tlh").is_err());
}

#[test]
fn a_message_with_a_value_is_translated() {
    let t = Translator::new("de-DE").unwrap();
    assert_eq!(t.translate("Punk Christmas Musics"), None);
    assert_eq!(
        t.translate("Clip from Game Night").as_deref(),
        Some("Clip von Game Night")
    );
}

#[test]
fn signed_in_upload_asks_for_the_file_picker() {
    for size in SIZES {
        let mut app = app_with("upload", size.0, size.1, Some(VIEWER));
        app.account.session = Some(SessionView {
            method: "local".to_string(),
            npub: "npub1test".to_string(),
        });
        frames(&mut app, &[]);
        click(&mut app, video());
        assert_eq!(app.shell.upload.intents, vec![UploadIntent::Video]);
        assert!(!app.account.login.open);
    }
}

#[test]
fn signed_out_upload_asks_to_sign_in() {
    for size in SIZES {
        for id in [video(), choose_file()] {
            let mut app = app_with("upload", size.0, size.1, None);
            frames(&mut app, &[]);
            click(&mut app, id);
            assert!(app.account.login.open, "{size:?} {id:?}");
            assert!(app.shell.upload.intents.is_empty());
        }
    }
}

#[test]
fn generate_without_a_video_says_why() {
    let mut app = app_with("upload", 1280.0, 800.0, Some(VIEWER));
    frames(&mut app, &[]);
    click(&mut app, generate());
    assert!(
        shows(&app, "#3: Please upload at least 1 video") || {
            app.shell.upload.error == "Please upload at least 1 video"
        }
    );
}

#[test]
fn a_link_that_cannot_open_is_shown() {
    let mut app = home((1280.0, 800.0), Some(VIEWER));
    app.open_url = Box::new(|_| anyhow::bail!("no browser here"));
    app.shell.open_link = Some("https://example.invalid".to_string());
    frames(&mut app, &[]);
    assert!(shows(&app, "Could not open the browser: no browser here"));
}
