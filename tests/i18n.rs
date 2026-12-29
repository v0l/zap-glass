mod support;

use std::collections::{BTreeSet, HashMap};

use glasswork::widgets::{FixedMeasure, Kind};
use support::{VIEWER, app_with};
use zap_glass::app::{App, StillView};
use zap_glass::config::LANGUAGE_SETTING;
use zap_glass::dashboard_settings::TABS;
use zap_glass::i18n::{DEFAULT, LANGUAGES, Translator, find, msg, site_messages};
use zap_glass::live_dashboard::Modal;
use zap_glass::live_screen::STEPS;
use zap_glass::screen::{PAGE_NAMES, Page, sample_arg};

const RECORDED: &str = "tests/fixtures/strings_without_id.txt";
const APP_ONLY: [&str; 7] = [
    "6s9fVA", "mDHxcV", "047+RT", "Qd3nS0", "JxcDY2", "c1kQ7s", "r8Vd2m",
];
const TRANSLATED_PAGES: [&str; 2] = ["home", "streams"];

fn frames(app: &mut App) {
    let mut m = FixedMeasure::default();
    for _ in 0..8 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn texts(app: &App) -> Vec<String> {
    let tree = &app.ui.tree;
    tree.nodes
        .iter()
        .filter(|n| !matches!(n.kind, Kind::Svg | Kind::Picture | Kind::Qr))
        .filter(|n| tree.part_names.get(n.part as usize) != Some(&"language_text"))
        .map(|n| {
            let (from, len) = n.text;
            let text = tree.text.get(from as usize..(from + len) as usize);
            text.unwrap_or_default().to_string()
        })
        .collect()
}

fn marked() -> Translator {
    let messages: HashMap<String, String> = msg::ALL
        .iter()
        .map(|m| (m.id.to_string(), format!("⟦{}⟧", m.default_message)))
        .collect();
    Translator::with_messages(find("de-DE").unwrap(), messages).unwrap()
}

fn written_by_people() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for e in support::all_events() {
        out.extend(e.content.lines().map(str::to_string));
        for tag in e.tags.iter().filter(|t| t.len() > 1) {
            out.insert(tag[1].clone());
            if let Ok(inner) = serde_json::from_str::<serde_json::Value>(&tag[1]) {
                out.extend(inner["content"].as_str().map(str::to_string));
            }
        }
        if let Ok(meta) = serde_json::from_str::<serde_json::Value>(&e.content) {
            for key in ["name", "display_name", "about", "nip05", "website", "lud16"] {
                out.extend(meta[key].as_str().map(str::to_string));
            }
        }
    }
    out
}

fn scenes() -> Vec<(String, Page, Option<StillView>)> {
    let at = |name: &str| {
        Page::parse(name, sample_arg(name)).unwrap_or_else(|| panic!("no sample page {name}"))
    };
    let mut out: Vec<(String, Page, Option<StillView>)> = PAGE_NAMES
        .iter()
        .map(|name| (name.to_string(), at(name), None))
        .collect();
    out.push(("categories".to_string(), Page::CategoryIndex, None));
    out.push(("account-profile".to_string(), Page::AccountProfile, None));
    let mut views = vec![
        ("home", StillView::Menu),
        ("home", StillView::AccountMenu),
        ("home", StillView::CreateMenu),
        ("home", StillView::LanguageMenu),
        ("home", StillView::Login),
        ("home", StillView::LoginKey),
        ("home", StillView::LoginRemote),
        ("home", StillView::Signup),
        ("home", StillView::SignupWallet),
        ("home", StillView::SignupKey),
        ("account", StillView::AccountErrors),
        ("stream", StillView::Chat),
        ("stream", StillView::EmojiPicker),
        ("stream", StillView::Share),
        ("stream", StillView::ShareCompose),
        ("stream", StillView::Zap),
        ("stream", StillView::ZapCustom),
        ("upload", StillView::Servers),
        ("live", StillView::Streaming { manual: false }),
        ("live", StillView::Streaming { manual: true }),
        ("live", StillView::StreamEditor),
        ("live", StillView::LiveEdit),
        ("live", StillView::LiveSchedule),
        ("live", StillView::LiveInvoice),
    ];
    views.extend(STEPS.map(|s| ("live", StillView::Live(s))));
    views.extend(TABS.map(|t| ("live", StillView::LiveSettings(t.0))));
    views.extend(
        [
            Modal::Info,
            Modal::Settings,
            Modal::Topup,
            Modal::Raid,
            Modal::Withdraw,
            Modal::Transactions,
        ]
        .map(|m| ("live", StillView::LiveDialog(m))),
    );
    out.extend(
        views
            .into_iter()
            .map(|(page, view)| (format!("{page} {view:?}"), at(page), Some(view))),
    );
    out
}

fn stable(text: &str) -> String {
    let clocked = text.ends_with(" AM") || text.ends_with(" PM");
    match text.match_indices(", ").next() {
        Some((comma, _)) if clocked => {
            let words: Vec<&str> = text[..comma].split(' ').collect();
            let lead = words[..words.len().saturating_sub(2)].join(" ");
            format!("{lead} <date>")
        }
        _ => text.replace('\n', " "),
    }
}

fn without_id(page: &Page, view: Option<StillView>, people: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (w, h) in [(1280.0, 3000.0), (390.0, 3000.0)] {
        for viewer in [None, Some(VIEWER)] {
            let mut app = app_with("home", w, h, viewer);
            app.open(page.clone());
            frames(&mut app);
            if let Some(view) = view {
                app.show(view);
            }
            app.set_translator(marked());
            frames(&mut app);
            out.extend(texts(&app).into_iter().filter(|t| {
                t.chars().any(char::is_alphabetic)
                    && !t.contains('⟦')
                    && !t.starts_with("http")
                    && !t.starts_with("npub1")
                    && !t.starts_with("nsec1")
                    && !t.starts_with("nostrconnect://")
                    && !people.contains(t)
                    && LANGUAGES.iter().all(|l| l.name != t)
            }));
        }
    }
    out
}

#[test]
fn every_screen_string_has_a_message_id_or_is_recorded_as_missing_one() {
    let people = written_by_people();
    let found: BTreeSet<String> = scenes()
        .into_iter()
        .flat_map(|(name, page, view)| {
            without_id(&page, view, &people)
                .into_iter()
                .map(move |t| format!("{name}\t{}", stable(&t)))
        })
        .collect();
    if std::env::var_os("RECORD_STRINGS").is_some() {
        let lines: Vec<&str> = found.iter().map(String::as_str).collect();
        std::fs::write(RECORDED, lines.join("\n") + "\n").unwrap();
    }
    let recorded = std::fs::read_to_string(RECORDED).unwrap();
    let recorded: BTreeSet<String> = recorded.lines().map(str::to_string).collect();
    let new: Vec<&String> = found.difference(&recorded).collect();
    assert!(
        new.is_empty(),
        "screen strings with no message id: {new:#?}"
    );
    let gone: Vec<&String> = recorded.difference(&found).collect();
    assert!(gone.is_empty(), "record again, these are fixed: {gone:#?}");
}

#[test]
fn the_main_screens_show_their_own_strings_by_id() {
    for page in TRANSLATED_PAGES {
        let mut app = app_with(page, 1280.0, 800.0, None);
        app.set_translator(marked());
        frames(&mut app);
        let shown = texts(&app);
        for wanted in ["⟦Login⟧", "⟦Search⟧", "⟦Videos⟧"] {
            assert!(shown.iter().any(|t| t == wanted), "{page}: {wanted}");
        }
    }
}

#[test]
fn every_message_id_is_the_sites_id_for_the_same_english() {
    let english = site_messages(include_str!("../assets/translations/en.json")).unwrap();
    let mut seen = BTreeSet::new();
    for m in msg::ALL {
        assert!(seen.insert(m.id), "{} is used twice", m.id);
        match english.get(m.id) {
            Some(text) => assert_eq!(text, m.default_message, "{}", m.id),
            None => assert!(APP_ONLY.contains(&m.id), "{} {}", m.id, m.default_message),
        }
    }
}

#[test]
fn every_listed_language_formats_every_message() {
    for language in &LANGUAGES {
        let t = Translator::new(language.code).unwrap();
        let mut changed = 0;
        for m in msg::ALL {
            let out = t.with(*m, &[("n", "21"), ("game", "Art"), ("e", "why")]);
            assert!(!out.contains('{'), "{} {}: {out}", language.code, m.id);
            changed += usize::from(t.text(*m) != m.default_message);
        }
        assert_eq!(changed == 0, language.code == DEFAULT, "{}", language.code);
        zap_glass::config::validate(LANGUAGE_SETTING, language.code).unwrap();
    }
    assert!(zap_glass::config::validate(LANGUAGE_SETTING, "tlh").is_err());
}
