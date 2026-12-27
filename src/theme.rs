use glass_bench::Theme;
use glass_bench::widgets::Look;

pub const THEME_TOML: &str = include_str!("../assets/theme.toml");

pub fn load_theme(text: &str) -> Result<Theme, String> {
    Theme::from_toml(Theme::cinema(), text)
}

pub fn app_theme() -> Theme {
    load_theme(THEME_TOML).expect("assets/theme.toml is valid")
}

pub fn app_look() -> Look {
    Look::from_theme(app_theme())
}
