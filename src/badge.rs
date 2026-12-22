use glass_bench::render::TextMeasurer;
use glass_bench::{Color, Painter, Rect, TextStyle, Theme};

use crate::app::{ICON_DESIGN_BOX, ICON_DESIGN_GLYPH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Zap,
    Dot,
    None,
}

#[derive(Clone, Copy, Debug)]
pub struct BadgeSpec {
    pub inset: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub text: f32,
    pub mark: f32,
    pub gap: f32,
    pub radius: f32,
    pub fill_alpha: Option<f32>,
    pub halo: f32,
}

pub const TILE_BADGE: BadgeSpec = BadgeSpec {
    inset: 10.0,
    pad_x: 8.0,
    pad_y: 2.0,
    text: 13.0,
    mark: 12.0,
    gap: 6.0,
    radius: 6.0,
    fill_alpha: Some(0.8),
    halo: 0.0,
};

pub const TILE_DOT_DP: f32 = 7.0;

pub const LIVE_NOW: BadgeSpec = BadgeSpec {
    inset: 0.0,
    pad_x: 0.0,
    pad_y: 0.0,
    text: 14.0,
    mark: 10.0,
    gap: 8.0,
    radius: 0.0,
    fill_alpha: None,
    halo: 4.0,
};

pub const LIVE_HALO_ALPHA: f32 = 0.22;
pub const LIVE_NOW_GAP_DP: f32 = 8.0;

pub fn mark_dp(spec: &BadgeSpec, mark: Mark) -> f32 {
    match (mark, spec.fill_alpha) {
        (Mark::Dot, Some(_)) => TILE_DOT_DP,
        (Mark::None, _) => 0.0,
        _ => spec.mark,
    }
}

pub fn badge_size(
    m: &mut dyn TextMeasurer,
    theme: &Theme,
    spec: &BadgeSpec,
    mark: Mark,
    text: &str,
    max_w: f32,
) -> (f32, f32) {
    let style = TextStyle::new(spec.text, theme.type_scale.bold, theme.accent)
        .width(max_w)
        .lines(1);
    let t = m.measure_text(text, &style);
    let mark_w = mark_dp(spec, mark);
    let gap = if mark_w > 0.0 { spec.gap } else { 0.0 };
    let w = spec.pad_x * 2.0 + mark_w + gap + t.width.ceil();
    let h = (mark_w.max(t.height) + spec.pad_y * 2.0).ceil();
    (w, h)
}

pub fn badge_rect(rect: Rect, spec: &BadgeSpec, corner: Corner, size: (f32, f32)) -> Rect {
    let x = match corner {
        Corner::TopLeft => rect.x + spec.inset,
        Corner::TopRight => rect.right() - spec.inset - size.0,
    };
    Rect::new(x, rect.y + spec.inset, size.0, size.1)
}

pub fn tile_badge_rect(
    m: &mut dyn TextMeasurer,
    theme: &Theme,
    rect: Rect,
    corner: Corner,
    mark: Mark,
    text: &str,
) -> Rect {
    let size = badge_size(m, theme, &TILE_BADGE, mark, text, rect.w);
    badge_rect(rect, &TILE_BADGE, corner, size)
}

pub type Tagged = (Mark, String);

pub fn tile_badge_layout(
    m: &mut dyn TextMeasurer,
    theme: &Theme,
    rect: Rect,
    left: Option<&Tagged>,
    right: Option<&Tagged>,
) -> (Option<Rect>, Option<Rect>) {
    let right_at = right.map(|(mark, text)| {
        let size = badge_size(m, theme, &TILE_BADGE, *mark, text, rect.w);
        badge_rect(rect, &TILE_BADGE, Corner::TopRight, size)
    });
    let taken = right_at.map(|r| r.w + TILE_BADGE.gap).unwrap_or(0.0);
    let room = (rect.w - TILE_BADGE.inset * 2.0 - taken).max(0.0);
    let left_at = left.map(|(mark, text)| {
        let mut size = badge_size(m, theme, &TILE_BADGE, *mark, text, room);
        size.0 = size.0.min(room);
        badge_rect(rect, &TILE_BADGE, Corner::TopLeft, size)
    });
    (left_at, right_at)
}

pub fn paint_tile_badges(
    m: &mut dyn TextMeasurer,
    p: &mut Painter,
    theme: &Theme,
    rect: Rect,
    left: &Option<Tagged>,
    right: &Option<Tagged>,
) {
    let (l, r) = tile_badge_layout(m, theme, rect, left.as_ref(), right.as_ref());
    if let (Some(at), Some((mark, text))) = (l, left) {
        paint_badge(m, p, theme, &TILE_BADGE, at, *mark, text);
    }
    if let (Some(at), Some((mark, text))) = (r, right) {
        paint_badge(m, p, theme, &TILE_BADGE, at, *mark, text);
    }
}

pub fn paint_badge(
    m: &mut dyn TextMeasurer,
    p: &mut Painter,
    theme: &Theme,
    spec: &BadgeSpec,
    at: Rect,
    mark: Mark,
    text: &str,
) {
    let ink = match spec.fill_alpha {
        Some(_) => theme.accent,
        None => theme.paper,
    };
    let style = TextStyle::new(spec.text, theme.type_scale.bold, ink)
        .width(at.w)
        .lines(1);
    let t = m.measure_text(text, &style);
    if let Some(a) = spec.fill_alpha {
        p.fill(at, spec.radius, theme.ink.alpha(a));
    }
    let mark_w = mark_dp(spec, mark);
    let mark_box = Rect::new(
        at.x + spec.pad_x,
        at.y + (at.h - mark_w) * 0.5,
        mark_w,
        mark_w,
    );
    match mark {
        Mark::Zap => paint_zap(p, mark_box, theme.accent),
        Mark::Dot => paint_dot(p, theme, spec, mark_box),
        Mark::None => {}
    }
    let gap = if mark_w > 0.0 { spec.gap } else { 0.0 };
    p.text(
        mark_box.right() + gap,
        at.y + (at.h - t.height) * 0.5,
        text,
        style,
    );
}

fn paint_zap(p: &mut Painter, area: Rect, color: Color) {
    let (cx, cy) = area.center();
    let design = Rect::new(
        cx - ICON_DESIGN_BOX / 2.0,
        cy - ICON_DESIGN_BOX / 2.0,
        ICON_DESIGN_BOX,
        ICON_DESIGN_BOX,
    );
    p.push_scale_about(cx, cy, area.w / ICON_DESIGN_GLYPH);
    glass_bench::ui::icon(p, design, glass_bench::ui::Icon::Zap, "", 700, color);
    p.pop_transform();
}

fn paint_dot(p: &mut Painter, theme: &Theme, spec: &BadgeSpec, area: Rect) {
    if spec.halo > 0.0 {
        p.fill(
            area.inflate(spec.halo),
            area.w * 0.5 + spec.halo,
            theme.accent.alpha(LIVE_HALO_ALPHA),
        );
    }
    p.fill(area, area.w * 0.5, theme.accent);
}
