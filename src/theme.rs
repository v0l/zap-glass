use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use glass_bench::Theme;
use glass_bench::widgets::Look;

pub const THEME_TOML: &str = include_str!("../assets/theme.toml");

pub fn load_theme(text: &str) -> Result<Theme, String> {
    Theme::from_toml(Theme::cinema(), text)
}

pub fn app_theme() -> Theme {
    static THEME: LazyLock<Theme> =
        LazyLock::new(|| load_theme(THEME_TOML).expect("assets/theme.toml is valid"));
    *THEME
}

pub const ACCENTS: [&str; 9] = [
    "#ffb000", "#7f006a", "#e206bf", "#7406e2", "#3f06e2", "#393939", "#ff563f", "#ff8d2b",
    "#34d2fe",
];

pub fn accented_look(accent: &str) -> Result<Look, String> {
    static READ: LazyLock<Mutex<HashMap<String, Theme>>> = LazyLock::new(Default::default);
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(theme) = read.get(accent) {
        return Ok(Look::from_theme(*theme));
    }
    let theme = accented_theme(accent)?;
    read.insert(accent.to_string(), theme);
    Ok(Look::from_theme(theme))
}

fn accented_theme(accent: &str) -> Result<Theme, String> {
    let mut doc: toml::Table = THEME_TOML.parse().map_err(|e| format!("theme: {e}"))?;
    for (table, keys) in [
        ("colors", &["accent"][..]),
        ("palette", &["primary", "primary_bright"][..]),
    ] {
        let values = doc
            .get_mut(table)
            .and_then(toml::Value::as_table_mut)
            .ok_or_else(|| format!("theme has no [{table}]"))?;
        for key in keys {
            values.insert(key.to_string(), accent.into());
        }
    }
    load_theme(&doc.to_string())
}

pub fn app_look() -> Look {
    Look::from_theme(app_theme())
}
