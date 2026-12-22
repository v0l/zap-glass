use glass_bench::Theme;
use glass_bench::ui::Icon;
use glass_bench::widgets::Look;

pub const THEME_TOML: &str = include_str!("../assets/theme.toml");

pub const LOGO_NAME: &str = "zap-stream-logo";
pub const LOGO_PATH: &str = "M32.7877 1.72093C32.3558 0.67677 31.3439 0 30.216 0H10.6802C10.6738 0 10.6673 0 10.6609 0C10.6545 0 10.648 0 10.6416 0C6.54235 0 3.21012 3.33229 3.21012 7.42513C3.21012 9.5779 4.13825 11.5824 5.70446 12.9746L0.812466 17.8667C0.0132476 18.666 -0.225229 19.8584 0.206607 20.8961C0.638443 21.9402 1.65036 22.617 2.77829 22.617H22.314C22.3205 22.617 22.3269 22.617 22.3398 22.617C22.3463 22.617 22.3527 22.617 22.3656 22.617C26.4584 22.617 29.7906 19.2847 29.7906 15.1919C29.7906 13.0391 28.8625 11.0346 27.2963 9.64236L32.1882 4.75028C32.981 3.95105 33.2195 2.75864 32.7877 1.72093Z";
pub const LOGO_GRID: (f32, f32) = (33.0, 23.0);

pub const SEARCH_NAME: &str = "zap-stream-search";
pub const SEARCH_PATH: &str = "M24.6 16.5C24.6 21.4706 20.5706 25.5 15.6 25.5C10.6294 25.5 6.6 21.4706 6.6 16.5C6.6 11.5294 10.6294 7.5 15.6 7.5C20.5706 7.5 24.6 11.5294 24.6 16.5ZM22.6 16.5C22.6 20.366 19.466 23.5 15.6 23.5C11.734 23.5 8.6 20.366 8.6 16.5C8.6 12.634 11.734 9.5 15.6 9.5C19.466 9.5 22.6 12.634 22.6 16.5ZM22.671 22.157L26.307 25.793L24.893 27.207L21.257 23.571Z";
pub const SEARCH_GRID: (f32, f32) = (33.0, 34.65);

pub const LIVE_NAME: &str = "zap-stream-clapperboard";
pub const LIVE_PATH: &str =
    "M2 2L6 1L5 6L1 6ZM9 1L14 1L13 6L8 6ZM17 1L21 2L20 6L16 6ZM1 8L21 8L21 18L19 20L3 20L1 18Z";
pub const LIVE_GRID: (f32, f32) = (22.0, 21.0);

pub const USER_NAME: &str = "zap-stream-user";
pub const USER_PATH: &str = "M12 2C14.76 2 17 4.24 17 7C17 9.76 14.76 12 12 12C9.24 12 7 9.76 7 7C7 4.24 9.24 2 12 2ZM2 21C4 16.5 8 14 12 14C16 14 20 16.5 22 21L20 22C18 18.5 15 16.2 12 16.2C9 16.2 6 18.5 4 22Z";
pub const USER_GRID: (f32, f32) = (24.0, 24.0);

pub fn live_icon() -> Icon {
    static LIVE: std::sync::OnceLock<Icon> = std::sync::OnceLock::new();
    *LIVE.get_or_init(|| {
        Icon::custom(LIVE_NAME, LIVE_PATH, LIVE_GRID.0, LIVE_GRID.1).expect("live path is valid")
    })
}

pub fn user_icon() -> Icon {
    static USER: std::sync::OnceLock<Icon> = std::sync::OnceLock::new();
    *USER.get_or_init(|| {
        Icon::custom(USER_NAME, USER_PATH, USER_GRID.0, USER_GRID.1).expect("user path is valid")
    })
}

pub fn load_theme(text: &str) -> Result<Theme, String> {
    Theme::from_toml(Theme::cinema(), text)
}

pub fn app_theme() -> Theme {
    load_theme(THEME_TOML).expect("assets/theme.toml is valid")
}

pub fn app_look() -> Look {
    Look::from_theme(app_theme())
}

pub fn search_icon() -> Icon {
    static SEARCH: std::sync::OnceLock<Icon> = std::sync::OnceLock::new();
    *SEARCH.get_or_init(|| {
        Icon::custom(SEARCH_NAME, SEARCH_PATH, SEARCH_GRID.0, SEARCH_GRID.1)
            .expect("search path is valid")
    })
}

pub fn logo_icon() -> Icon {
    static LOGO: std::sync::OnceLock<Icon> = std::sync::OnceLock::new();
    *LOGO.get_or_init(|| {
        Icon::custom(LOGO_NAME, LOGO_PATH, LOGO_GRID.0, LOGO_GRID.1).expect("logo path is valid")
    })
}
