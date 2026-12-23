use glass_bench::Rect;
use glass_bench::render::TextMeasurer;
use glass_bench::ui::{
    ImageCardLayout, ImageCardSpec, Skin, accent_button_width, image_card_layout,
};

use crate::screen::featured_watch_inset;

pub fn watch_button_rect(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    card: Rect,
    label: &str,
    width_dp: f32,
) -> Rect {
    let w = accent_button_width(r, s, label);
    let h = s.theme.spacing.button_height;
    let inset = featured_watch_inset(width_dp);
    Rect::new(
        card.right() - inset.0 - w,
        card.bottom() - inset.1 - h,
        w,
        h,
    )
}

pub fn card_layout(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    card: Rect,
    spec: &ImageCardSpec,
    button: Option<&str>,
    width_dp: f32,
) -> ImageCardLayout {
    let Some(label) = button else {
        return image_card_layout(r, s, card, spec);
    };
    let button = watch_button_rect(r, s, card, label, width_dp);
    let clear = Rect::new(card.x, card.y, button.x - card.x, card.h);
    let layout = image_card_layout(r, s, clear, spec);
    ImageCardLayout {
        card,
        scrim: Rect::new(card.x, layout.scrim.y, card.w, layout.scrim.h),
        ..layout
    }
}
