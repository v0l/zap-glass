use glass_bench::Theme;
use glass_bench::ui::Icon;
use glass_bench::widgets::Look;

pub const THEME_TOML: &str = include_str!("../assets/theme.toml");

pub const LOGO_NAME: &str = "zap-stream-logo";
pub const LOGO_PATH: &str = "M32.7877 1.72093C32.3558 0.67677 31.3439 0 30.216 0H10.6802C10.6738 0 10.6673 0 10.6609 0C10.6545 0 10.648 0 10.6416 0C6.54235 0 3.21012 3.33229 3.21012 7.42513C3.21012 9.5779 4.13825 11.5824 5.70446 12.9746L0.812466 17.8667C0.0132476 18.666 -0.225229 19.8584 0.206607 20.8961C0.638443 21.9402 1.65036 22.617 2.77829 22.617H22.314C22.3205 22.617 22.3269 22.617 22.3398 22.617C22.3463 22.617 22.3527 22.617 22.3656 22.617C26.4584 22.617 29.7906 19.2847 29.7906 15.1919C29.7906 13.0391 28.8625 11.0346 27.2963 9.64236L32.1882 4.75028C32.981 3.95105 33.2195 2.75864 32.7877 1.72093Z";
pub const LOGO_GRID: (f32, f32) = (33.0, 23.0);

pub fn load_theme(text: &str) -> Result<Theme, String> {
    Theme::from_toml(Theme::cinema(), text)
}

pub fn app_theme() -> Theme {
    load_theme(THEME_TOML).expect("assets/theme.toml is valid")
}

pub fn app_look() -> Look {
    Look::from_theme(app_theme())
}

pub fn logo_icon() -> Icon {
    static LOGO: std::sync::OnceLock<Icon> = std::sync::OnceLock::new();
    *LOGO.get_or_init(|| {
        Icon::custom(LOGO_NAME, LOGO_PATH, LOGO_GRID.0, LOGO_GRID.1).expect("logo path is valid")
    })
}
