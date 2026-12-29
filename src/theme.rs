mod cards;
mod chat;
mod chrome;
mod clips;
mod dash;
mod dialog;
mod editor;
mod emoji;
mod global;
mod home;
mod kit;
mod live;
mod pages;
mod profile;
mod settings;
mod stream;
mod upload;
mod widgets;

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use glass_bench::widgets::Look;
use glass_bench::{Color, Theme};

use kit::{AMBER, AMBER_BRIGHT, Accent, rgb};

pub const ACCENTS: [&str; 9] = [
    "#ffb000", "#7f006a", "#e206bf", "#7406e2", "#3f06e2", "#393939", "#ff563f", "#ff8d2b",
    "#34d2fe",
];

fn build(accent: Color, colours: Accent) -> Theme {
    let mut theme = global::theme(accent, colours);
    for parts in [
        chrome::parts(colours),
        home::parts(colours),
        cards::parts(colours),
        pages::parts(colours),
        stream::parts(colours),
        chat::parts(colours),
        dialog::parts(colours),
        emoji::parts(),
        settings::parts(colours),
        widgets::parts(colours),
        live::parts(colours),
        editor::parts(colours),
        upload::parts(colours),
        profile::parts(colours),
        clips::parts(colours),
        dash::parts(colours),
    ] {
        kit::set_all(&mut theme.parts, &parts);
    }
    for (name, dot) in settings::dots() {
        theme.parts.set(&name, dot);
    }
    theme
}

pub fn app_theme() -> Theme {
    static THEME: LazyLock<Theme> = LazyLock::new(|| {
        build(
            Color::new(1.0, 0.690, 0.0, 1.0),
            Accent {
                primary: AMBER,
                bright: AMBER_BRIGHT,
            },
        )
    });
    *THEME
}

pub fn accented_look(accent: &str) -> Result<Look, String> {
    static BUILT: LazyLock<Mutex<HashMap<String, Theme>>> = LazyLock::new(Default::default);
    let mut built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(theme) = built.get(accent) {
        return Ok(Look::from_theme(*theme));
    }
    let colour = hex(accent)?;
    let theme = build(
        colour,
        Accent {
            primary: colour,
            bright: colour,
        },
    );
    built.insert(accent.to_string(), theme);
    Ok(Look::from_theme(theme))
}

fn hex(text: &str) -> Result<Color, String> {
    text.strip_prefix('#')
        .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map(rgb)
        .ok_or_else(|| format!("{text} is not a #rrggbb colour"))
}

pub fn app_look() -> Look {
    Look::from_theme(app_theme())
}
