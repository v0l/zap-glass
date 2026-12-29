use std::collections::HashMap;

use glasswork::render::TextEngine;
use glasswork::widgets::Media;
use glasswork::{Color, Painter, Rect, Renderer, TextureId};
use glasswork_svg::{SvgColor, SvgSet};

use crate::images::{Blur, ImageStore};

const ICON_BUDGET_BYTES: usize = 4 << 20;
pub const PREVIEW: &str = "preview:";
pub const COVER: &str = "cover:";
pub const BLUR: &str = "blur:";
const BLUR_SIGMA_DP: f32 = 8.0;
pub const BADGE: &str = "badge:";
pub const BODY: &str = "Instrument Sans";
pub const DISPLAY: &str = "Bricolage Grotesque";
pub const MONO: &str = "Liberation Mono";

macro_rules! asset {
    ($dir:literal, $name:literal, $ext:literal) => {
        include_bytes!(concat!("../assets/", $dir, "/", $name, ".", $ext)) as &[u8]
    };
}

const BODY_FACES: [&[u8]; 4] = [
    asset!("fonts", "InstrumentSans-400", "ttf"),
    asset!("fonts", "InstrumentSans-500", "ttf"),
    asset!("fonts", "InstrumentSans-600", "ttf"),
    asset!("fonts", "InstrumentSans-700", "ttf"),
];

const DISPLAY_FACES: [(f32, &[u8]); 10] = [
    (16.0, asset!("fonts", "Bricolage-16-500", "ttf")),
    (19.0, asset!("fonts", "Bricolage-19-700", "ttf")),
    (20.0, asset!("fonts", "Bricolage-20-800", "ttf")),
    (22.0, asset!("fonts", "Bricolage-22-700", "ttf")),
    (24.0, asset!("fonts", "Bricolage-24-800", "ttf")),
    (26.0, asset!("fonts", "Bricolage-26-700", "ttf")),
    (26.0, asset!("fonts", "Bricolage-26-800", "ttf")),
    (34.0, asset!("fonts", "Bricolage-34-800", "ttf")),
    (46.0, asset!("fonts", "Bricolage-46-800", "ttf")),
    (52.0, asset!("fonts", "Bricolage-52-800", "ttf")),
];

const BADGES: [(&str, &[u8]); 2] = [
    ("google-play", asset!("badges", "google-play", "png")),
    ("obtainium", asset!("badges", "obtainium", "png")),
];

const ICONS: [(&str, SvgColor, &[u8]); 76] = [
    ("copy", SvgColor::Mono, asset!("icons", "copy", "svg")),
    ("check", SvgColor::Mono, asset!("icons", "check", "svg")),
    (
        "app-store",
        SvgColor::Own,
        asset!("badges", "app-store", "svg"),
    ),
    (
        "nostrich",
        SvgColor::Mono,
        asset!("icons", "nostrich", "svg"),
    ),
    ("twitter", SvgColor::Mono, asset!("icons", "twitter", "svg")),
    ("login", SvgColor::Mono, asset!("icons", "login", "svg")),
    (
        "chevron-left",
        SvgColor::Mono,
        asset!("icons", "chevron-left", "svg"),
    ),
    (
        "chevron-right",
        SvgColor::Mono,
        asset!("icons", "chevron-right", "svg"),
    ),
    (
        "chevron-down",
        SvgColor::Mono,
        asset!("icons", "chevron-down", "svg"),
    ),
    (
        "camera-plus",
        SvgColor::Mono,
        asset!("icons", "camera-plus", "svg"),
    ),
    (
        "emoji-people",
        SvgColor::Mono,
        asset!("icons", "emoji-people", "svg"),
    ),
    (
        "emoji-nature",
        SvgColor::Mono,
        asset!("icons", "emoji-nature", "svg"),
    ),
    (
        "emoji-foods",
        SvgColor::Mono,
        asset!("icons", "emoji-foods", "svg"),
    ),
    (
        "emoji-activity",
        SvgColor::Mono,
        asset!("icons", "emoji-activity", "svg"),
    ),
    (
        "emoji-places",
        SvgColor::Mono,
        asset!("icons", "emoji-places", "svg"),
    ),
    (
        "emoji-objects",
        SvgColor::Mono,
        asset!("icons", "emoji-objects", "svg"),
    ),
    (
        "emoji-symbols",
        SvgColor::Mono,
        asset!("icons", "emoji-symbols", "svg"),
    ),
    (
        "emoji-flags",
        SvgColor::Mono,
        asset!("icons", "emoji-flags", "svg"),
    ),
    (
        "settings",
        SvgColor::Mono,
        asset!("icons", "settings", "svg"),
    ),
    ("logout", SvgColor::Mono, asset!("icons", "logout", "svg")),
    (
        "message-circle",
        SvgColor::Mono,
        asset!("icons", "message-circle", "svg"),
    ),
    (
        "plus-circle",
        SvgColor::Mono,
        asset!("icons", "plus-circle", "svg"),
    ),
    ("face", SvgColor::Mono, asset!("icons", "face", "svg")),
    ("send", SvgColor::Mono, asset!("icons", "send", "svg")),
    ("play", SvgColor::Mono, asset!("icons", "play", "svg")),
    ("pause", SvgColor::Mono, asset!("icons", "pause", "svg")),
    (
        "volume-off",
        SvgColor::Mono,
        asset!("icons", "volume-off", "svg"),
    ),
    (
        "volume-high",
        SvgColor::Mono,
        asset!("icons", "volume-high", "svg"),
    ),
    (
        "rendition",
        SvgColor::Mono,
        asset!("icons", "rendition", "svg"),
    ),
    (
        "fullscreen",
        SvgColor::Mono,
        asset!("icons", "fullscreen", "svg"),
    ),
    (
        "fullscreen-exit",
        SvgColor::Mono,
        asset!("icons", "fullscreen-exit", "svg"),
    ),
    ("user", SvgColor::Mono, asset!("icons", "user", "svg")),
    ("share", SvgColor::Mono, asset!("icons", "share", "svg")),
    ("link", SvgColor::Mono, asset!("icons", "link", "svg")),
    ("plus", SvgColor::Mono, asset!("icons", "plus", "svg")),
    ("heart", SvgColor::Mono, asset!("icons", "heart", "svg")),
    (
        "video-size",
        SvgColor::Mono,
        asset!("icons", "video-size", "svg"),
    ),
    (
        "heart-solid",
        SvgColor::Mono,
        asset!("icons", "heart-solid", "svg"),
    ),
    ("zap", SvgColor::Mono, asset!("icons", "zap", "svg")),
    ("repost", SvgColor::Mono, asset!("icons", "repost", "svg")),
    (
        "arrow-up",
        SvgColor::Mono,
        asset!("icons", "arrow-up", "svg"),
    ),
    (
        "arrow-down",
        SvgColor::Mono,
        asset!("icons", "arrow-down", "svg"),
    ),
    ("logo", SvgColor::Mono, asset!("icons", "logo", "svg")),
    ("flag-us", SvgColor::Own, asset!("icons", "flag-us", "svg")),
    ("signal", SvgColor::Mono, asset!("icons", "signal", "svg")),
    (
        "play-circle",
        SvgColor::Mono,
        asset!("icons", "play-circle", "svg"),
    ),
    ("film", SvgColor::Mono, asset!("icons", "film", "svg")),
    ("grid", SvgColor::Mono, asset!("icons", "grid", "svg")),
    ("search", SvgColor::Mono, asset!("icons", "search", "svg")),
    (
        "hamburger",
        SvgColor::Mono,
        asset!("icons", "hamburger", "svg"),
    ),
    ("x", SvgColor::Mono, asset!("icons", "x", "svg")),
    (
        "zap-filled",
        SvgColor::Mono,
        asset!("icons", "zap-filled", "svg"),
    ),
    (
        "clapperboard",
        SvgColor::Mono,
        asset!("icons", "clapperboard", "svg"),
    ),
    ("upload", SvgColor::Mono, asset!("icons", "upload", "svg")),
    ("widget", SvgColor::Mono, asset!("icons", "widget", "svg")),
    ("flag-sa", SvgColor::Own, asset!("icons", "flag-sa", "svg")),
    ("flag-bg", SvgColor::Own, asset!("icons", "flag-bg", "svg")),
    ("flag-bd", SvgColor::Own, asset!("icons", "flag-bd", "svg")),
    ("flag-dk", SvgColor::Own, asset!("icons", "flag-dk", "svg")),
    ("flag-de", SvgColor::Own, asset!("icons", "flag-de", "svg")),
    ("flag-es", SvgColor::Own, asset!("icons", "flag-es", "svg")),
    ("flag-ir", SvgColor::Own, asset!("icons", "flag-ir", "svg")),
    ("flag-fi", SvgColor::Own, asset!("icons", "flag-fi", "svg")),
    ("flag-fr", SvgColor::Own, asset!("icons", "flag-fr", "svg")),
    ("flag-hu", SvgColor::Own, asset!("icons", "flag-hu", "svg")),
    ("flag-it", SvgColor::Own, asset!("icons", "flag-it", "svg")),
    ("flag-jp", SvgColor::Own, asset!("icons", "flag-jp", "svg")),
    ("flag-kr", SvgColor::Own, asset!("icons", "flag-kr", "svg")),
    ("flag-nl", SvgColor::Own, asset!("icons", "flag-nl", "svg")),
    ("flag-br", SvgColor::Own, asset!("icons", "flag-br", "svg")),
    ("flag-ru", SvgColor::Own, asset!("icons", "flag-ru", "svg")),
    ("flag-se", SvgColor::Own, asset!("icons", "flag-se", "svg")),
    ("flag-ke", SvgColor::Own, asset!("icons", "flag-ke", "svg")),
    ("flag-th", SvgColor::Own, asset!("icons", "flag-th", "svg")),
    ("flag-cn", SvgColor::Own, asset!("icons", "flag-cn", "svg")),
    ("flag-tw", SvgColor::Own, asset!("icons", "flag-tw", "svg")),
];

const COVERS: [(&str, &[u8]); 5] = [
    ("irl", asset!("covers", "irl", "jpg")),
    ("gaming", asset!("covers", "gaming", "jpg")),
    ("music", asset!("covers", "music", "jpg")),
    ("talk", asset!("covers", "talk", "jpg")),
    ("art", asset!("covers", "art", "jpg")),
];

pub fn has_cover(category: &str) -> bool {
    COVERS.iter().any(|c| c.0 == category)
}

pub fn load_fonts(text: &mut TextEngine) {
    if text.has_family(BODY) {
        return;
    }
    for face in BODY_FACES {
        text.add_family(BODY, face.to_vec());
    }
    text.add_family(MONO, asset!("fonts", "LiberationMono-400", "ttf").to_vec());
    for (size, face) in DISPLAY_FACES {
        text.add_optical(DISPLAY, size, face.to_vec());
    }
    text.add_family(
        "Noto Sans Bengali",
        asset!("fonts", "NotoSansBengali-Regular", "ttf").to_vec(),
    );
    text.set_default_family(BODY);
}

type Picture = (TextureId, (u32, u32));

pub struct Artwork {
    icons: SvgSet,
    covers: HashMap<String, Picture>,
}

impl Default for Artwork {
    fn default() -> Artwork {
        let mut icons = SvgSet::new(ICON_BUDGET_BYTES);
        for (name, color, bytes) in ICONS {
            if let Err(e) = icons.add(name, bytes, color) {
                tracing::error!("icon {name}: {e:?}");
            }
        }
        Artwork {
            icons,
            covers: HashMap::new(),
        }
    }
}

impl Artwork {
    fn cover(&mut self, r: &mut Renderer, name: &str) -> Option<Picture> {
        if let Some(known) = self.covers.get(name) {
            return Some(*known);
        }
        let bytes = COVERS.iter().chain(&BADGES).find(|c| c.0 == name)?.1;
        let picture = image::load_from_memory(bytes)
            .inspect_err(|e| tracing::error!("cover {name}: {e}"))
            .ok()?
            .into_rgba8();
        let (w, h) = picture.dimensions();
        let found = (r.create_texture(w, h, &picture), (w, h));
        self.covers.insert(name.to_string(), found);
        Some(found)
    }
}

pub struct Paints<'a> {
    pub artwork: &'a mut Artwork,
    pub images: Option<&'a mut ImageStore>,
    pub renderer: Option<&'a mut Renderer>,
    pub scale: f32,
    pub page: Color,
}

impl Media for Paints<'_> {
    fn picture(&mut self, p: &mut Painter, source: &str, rect: Rect, radius: f32, back: Color) {
        if source.starts_with(PREVIEW) {
            crate::preview::round_corners(p, rect, radius, self.page);
            return;
        }
        if let Some(url) = source.strip_prefix(BLUR) {
            let look = Blur {
                size: (rect.w.round() as u32, rect.h.round() as u32),
                radius,
                sigma: BLUR_SIGMA_DP * self.scale,
            };
            let found = match (self.images.as_deref_mut(), self.renderer.as_deref_mut()) {
                (Some(store), Some(r)) => store.blurred(r, url, look),
                _ => None,
            };
            match found {
                Some(t) => {
                    let spread = look.spread() as f32;
                    let out = Rect::new(
                        rect.x - spread,
                        rect.y - spread,
                        rect.w + 2.0 * spread,
                        rect.h + 2.0 * spread,
                    );
                    p.image_cover(t.id, t.size, out, 0.0, (0.5, 0.5), Color::WHITE);
                }
                None => p.fill(rect, radius, back),
            }
            return;
        }
        let bundled = source
            .strip_prefix(COVER)
            .or_else(|| source.strip_prefix(BADGE));
        let found = match (bundled, self.renderer.as_deref_mut()) {
            (Some(name), Some(r)) => self.artwork.cover(r, name),
            (None, Some(r)) if !source.is_empty() => self
                .images
                .as_deref_mut()
                .and_then(|store| store.texture(r, source))
                .map(|t| (t.id, t.size)),
            _ => None,
        };
        match found {
            Some((id, size)) => {
                p.image_cover(id, size, rect, radius, (0.5, 0.5), Color::WHITE);
            }
            None => p.fill(rect, radius, back),
        }
    }

    fn svg(&mut self, p: &mut Painter, name: &str, rect: Rect, radius: f32, color: Color) {
        let Some(r) = self.renderer.as_deref_mut() else {
            return;
        };
        let drawn = self
            .artwork
            .icons
            .draw(p, r, name, rect, radius, color, self.scale);
        if let Err(e) = drawn {
            tracing::error!("icon {name}: {e:?}");
        }
    }
}
