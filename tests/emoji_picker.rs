use glass_bench::core::input::{Event, KeyName, Mods, Point, TouchPhase};
use glass_bench::widgets::{FixedMeasure, Id};
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::chat_screen::{
    composer, emoji_button, zap_amount, zap_comment, zap_custom, zap_preset, zap_unit,
};
use zap_glass::emoji_picker::{HEIGHT_DP, cell, search, tab, tone, tones};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};
use zap_glass::share::{close, item, send, text};
use zap_glass::stream_page::share;

const SIZES: [(f32, f32); 4] = [
    (1280.0, 800.0),
    (1920.0, 1080.0),
    (412.0, 900.0),
    (390.0, 844.0),
];

fn view(w: f32, h: f32, view: StillView) -> App {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        Page::Stream(SAMPLE_STREAM_ID.to_string()),
        streams_from(&events),
        now,
    );
    app.show(StillView::Chat);
    app.show(view);
    settle(&mut app);
    app
}

fn open(w: f32, h: f32) -> App {
    view(w, h, StillView::EmojiPicker)
}

fn settle(app: &mut App) {
    let mut m = FixedMeasure::default();
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn rect(app: &App, id: Id) -> glass_bench::Rect {
    app.ui
        .tree
        .find(id)
        .map(|n| app.ui.tree.nodes[n as usize].rect)
        .unwrap_or_default()
}

fn tap(app: &mut App, id: Id) {
    let r = rect(app, id);
    assert!(r.w > 0.0 && r.h > 0.0, "{id:?} is not drawn");
    let at = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    let mut m = FixedMeasure::default();
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        app.frame(&[Event::Touch { id: 1, phase, at }], 1.0 / 60.0, &mut m);
    }
    settle(app);
}

#[test]
fn the_open_picker_shows_emoji_cells_inside_its_panel() {
    for (w, h) in SIZES {
        let app = open(w, h);
        let first = rect(&app, cell(0));
        assert!(first.w >= 30.0 && first.h >= 30.0, "{w}: {first:?}");
        assert!(first.bottom() < h && rect(&app, cell(13)).h > 0.0, "{w}");
        let shown = (0..2000).filter(|i| rect(&app, cell(*i)).h > 0.0).count();
        assert!(
            shown * 36 <= 7 * 2 * HEIGHT_DP as usize,
            "{w}: {shown} built"
        );
    }
}

#[test]
fn a_skin_tone_choice_changes_the_picked_emoji() {
    let mut app = open(390.0, 844.0);
    tap(&mut app, tones());
    tap(&mut app, tone(5));
    tap(&mut app, tab(0));
    let custom = app.chat.log.emoji_pool();
    let waving = app
        .chat
        .emoji
        .choices(&custom)
        .iter()
        .any(|c| c.insert == "\u{1f44b}\u{1f3ff}");
    assert!(waving);
}

#[test]
fn the_custom_pill_swaps_the_presets_for_a_number_field_that_sets_the_amount() {
    for (w, h) in SIZES {
        let mut app = view(w, h, StillView::Zap);
        tap(&mut app, zap_unit(1));
        assert!(app.chat.zap.usd);
        tap(&mut app, zap_custom());
        assert!(rect(&app, zap_preset(0)).h == 0.0, "{w}");
        assert_eq!(app.ui.field_text(zap_amount()), "1000");
        tap(&mut app, zap_amount());
        let mut m = FixedMeasure::default();
        app.frame(&[Event::Text("5".to_string())], 1.0 / 60.0, &mut m);
        settle(&mut app);
        assert_eq!(app.chat.zap.sats, 10005, "{w}");
    }
}

#[test]
fn broadcast_opens_a_filled_dialog_that_closes_again() {
    for (w, h) in SIZES.into_iter().filter(|s| s.0 >= 1280.0) {
        let mut app = view(w, h, StillView::Watch);
        tap(&mut app, share());
        tap(&mut app, item(0));
        let message = app.ui.field_text(text()).to_string();
        assert!(
            message.contains("\n\nhttps://zap.stream/naddr1"),
            "{message}"
        );
        assert!(!message.ends_with('\n'), "{message}");
        assert!(rect(&app, send()).bottom() <= h);
        tap(&mut app, close());
        assert!(!app.share.compose);
    }
}

#[test]
fn text_typed_into_any_stream_page_field_is_drawn_light() {
    use glass_bench::render::Item;
    let fields = [
        (StillView::Chat, composer()),
        (StillView::EmojiPicker, search()),
        (StillView::Zap, zap_comment()),
        (StillView::ZapCustom, zap_amount()),
        (StillView::ShareCompose, text()),
    ];
    let mut dark = Vec::new();
    for (shown, id) in fields {
        let mut app = view(1280.0, 800.0, shown);
        tap(&mut app, id);
        let mut m = FixedMeasure::default();
        app.frame(&[Event::Text("7".to_string())], 1.0 / 60.0, &mut m);
        settle(&mut app);
        let typed = app.ui.field_text(id).to_string();
        let lit = app.paint(1280.0, 800.0, None).items.iter().any(|i| {
            matches!(i, Item::Text(t) if t.text.contains('7')
                && typed.contains(t.text.as_str()) && t.style.color.r > 0.5)
        });
        if !lit {
            dark.push(shown);
        }
    }
    assert!(dark.is_empty(), "dark text in {dark:?}");
}

#[test]
fn opening_the_picker_focuses_its_search_above_a_raised_keyboard() {
    for (w, h) in SIZES {
        let mut app = view(w, h, StillView::Chat);
        tap(&mut app, emoji_button());
        assert!(app.ui.text.is_focused(search().0 as u64), "{w}");
        let keyboard = if w < 640.0 { h * 0.4 } else { 0.0 };
        app.set_safe_area([0.0, 0.0, 0.0, keyboard]);
        settle(&mut app);
        let r = rect(&app, search());
        assert!(r.h > 0.0 && r.y >= 0.0, "{w}: {r:?}");
        assert!(r.bottom() <= h - keyboard, "{w}: {r:?}");
    }
}

#[test]
fn escape_closes_the_menu_and_the_keyboard_then_the_picker() {
    let mut m = FixedMeasure::default();
    let escape = |down| Event::Key {
        key: KeyName::Escape,
        down,
        repeat: false,
        mods: Mods::default(),
    };
    let mut picker = open(1280.0, 800.0);
    picker.frame(&[escape(true)], 1.0 / 60.0, &mut m);
    picker.frame(&[escape(false)], 1.0 / 60.0, &mut m);
    settle(&mut picker);
    assert!(picker.chat.emoji.open);
    let mut shared = view(1280.0, 800.0, StillView::Watch);
    tap(&mut shared, share());
    for app in [&mut picker, &mut shared] {
        app.frame(&[escape(true)], 1.0 / 60.0, &mut m);
        app.frame(&[escape(false)], 1.0 / 60.0, &mut m);
        settle(app);
        assert!(!app.chat.emoji.open && !app.share.menu);
    }
}

#[test]
fn tapping_an_emoji_appends_it_to_the_message_and_closes_the_picker() {
    for (w, h) in SIZES {
        let mut app = open(w, h);
        app.ui.field_mut(composer()).set_text("gm ");
        tap(&mut app, tab(2));
        tap(&mut app, cell(0));
        let text = app.ui.field_text(composer()).to_string();
        let added = text.strip_prefix("gm ").expect("the typed text stays");
        assert!(emojis::get(added).is_some(), "{w}: {text:?}");
        assert!(!app.chat.emoji.open);
        tap(&mut app, emoji_button());
        assert!(app.chat.emoji.open);
    }
}
