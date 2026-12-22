use glass_bench::render::TextMeasurer;
use glass_bench::ui::{Badge, BadgeMark, BadgeMetrics, Icon, badge, badge_pair_layout, badge_size};
use glass_bench::{Color, Painter, Rect, Skin, Theme};

pub type Tagged = (BadgeMark, String);

pub const LIVE_NOW_DOT_DP: f32 = 10.0;
pub const LIVE_NOW_TEXT_DP: f32 = 14.0;
pub const LIVE_NOW_GAP_DP: f32 = 8.0;

pub fn zap_mark() -> BadgeMark {
    BadgeMark::Icon(Icon::Zap)
}

fn ink(theme: &Theme, mark: BadgeMark) -> Color {
    if mark == zap_mark() {
        theme.accent
    } else {
        theme.paper
    }
}

fn tile_metrics(theme: &Theme) -> BadgeMetrics {
    let mut m = theme.badge_metrics();
    m.halo = 0.0;
    m
}

fn live_now_metrics(theme: &Theme) -> BadgeMetrics {
    let mut m = theme.badge_metrics().bare();
    m.dot = LIVE_NOW_DOT_DP;
    m.text = LIVE_NOW_TEXT_DP;
    m.gap = LIVE_NOW_GAP_DP;
    m
}

fn tagged<'a>(theme: &Theme, t: Option<&'a Tagged>) -> Option<Badge<'a>> {
    t.map(|(mark, text)| Badge {
        text,
        mark: *mark,
        ink: ink(theme, *mark),
    })
}

pub fn tile_badge_layout(
    r: &mut dyn TextMeasurer,
    theme: &Theme,
    rect: Rect,
    left: Option<&Tagged>,
    right: Option<&Tagged>,
) -> (Option<Rect>, Option<Rect>) {
    let skin = Skin::new(*theme);
    let (l, e) = (tagged(theme, left), tagged(theme, right));
    let m = tile_metrics(theme);
    badge_pair_layout(r, &skin, &m, rect, true, l.as_ref(), e.as_ref())
}

pub fn paint_tile_badges(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    theme: &Theme,
    rect: Rect,
    left: &Option<Tagged>,
    right: &Option<Tagged>,
) {
    let skin = Skin::new(*theme);
    let m = tile_metrics(theme);
    let (l, e) = (tagged(theme, left.as_ref()), tagged(theme, right.as_ref()));
    let (la, ea) = badge_pair_layout(r, &skin, &m, rect, true, l.as_ref(), e.as_ref());
    for (at, b) in [(la, l), (ea, e)] {
        if let (Some(at), Some(b)) = (at, b) {
            badge(r, p, &skin, &m, at, &b);
        }
    }
}

pub fn paint_live_now(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    theme: &Theme,
    x: f32,
    above: f32,
    max_w: f32,
    text: &str,
) {
    let skin = Skin::new(*theme);
    let m = live_now_metrics(theme);
    let b = Badge {
        text,
        mark: BadgeMark::Dot,
        ink: theme.paper,
    };
    let size = badge_size(r, &skin, &m, &b, max_w);
    let at = Rect::new(x, above - m.gap - size.1, size.0, size.1);
    badge(r, p, &skin, &m, at, &b);
}
