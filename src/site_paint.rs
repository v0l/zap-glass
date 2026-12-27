use std::collections::HashMap;

use glass_bench::{Color, Painter, Rect, Renderer, TextStyle, TextureId};
use glass_bench_svg::{SvgCache, SvgColor, SvgFit, SvgImage, plan, tint_for};

use crate::images::ImageStore;
use crate::site::{El, LAYER_0, Paint};

const ICON_BUDGET_BYTES: usize = 4 << 20;
const FEATHER_DP: f32 = 16.0;

macro_rules! icons {
    ($(($name:literal, $color:ident)),* $(,)?) => {
        [$(($name, SvgColor::$color, include_bytes!(concat!("../assets/icons/", $name, ".svg")) as &[u8])),*]
    };
}

pub const ICONS: [(&str, SvgColor, &[u8]); 11] = icons![
    ("logo", Mono),
    ("flag-us", Own),
    ("signal", Mono),
    ("play-circle", Mono),
    ("film", Mono),
    ("grid", Mono),
    ("search", Mono),
    ("hamburger", Mono),
    ("x", Mono),
    ("zap-filled", Mono),
    ("clapperboard", Mono),
];

pub const COVERS: [(&str, &[u8]); 5] = [
    ("irl", include_bytes!("../assets/covers/irl.jpg")),
    ("gaming", include_bytes!("../assets/covers/gaming.jpg")),
    ("music", include_bytes!("../assets/covers/music.jpg")),
    ("talk", include_bytes!("../assets/covers/talk.jpg")),
    ("art", include_bytes!("../assets/covers/art.jpg")),
];

pub struct Icons {
    images: HashMap<&'static str, SvgImage>,
    cache: SvgCache,
    covers: HashMap<&'static str, (TextureId, (u32, u32))>,
}

impl Icons {
    fn cover(&mut self, r: &mut Renderer, name: &'static str) -> Option<(TextureId, (u32, u32))> {
        if let Some(t) = self.covers.get(name) {
            return Some(*t);
        }
        let bytes = COVERS.iter().find(|c| c.0 == name)?.1;
        let picture = match image::load_from_memory(bytes) {
            Ok(p) => p.into_rgba8(),
            Err(e) => {
                tracing::error!("cover {name}: {e}");
                return None;
            }
        };
        let size = picture.dimensions();
        let tex = r.create_texture(size.0, size.1, &picture);
        self.covers.insert(name, (tex, size));
        Some((tex, size))
    }
}

impl Default for Icons {
    fn default() -> Icons {
        let mut images = HashMap::new();
        for (name, color, bytes) in ICONS {
            match SvgImage::parse(bytes, color) {
                Ok(svg) => {
                    images.insert(name, svg);
                }
                Err(e) => tracing::error!("icon {name}: {e:?}"),
            }
        }
        Icons {
            images,
            cache: SvgCache::new(ICON_BUDGET_BYTES),
            covers: HashMap::new(),
        }
    }
}

fn scaled(r: Rect, k: f32) -> Rect {
    Rect::new(r.x * k, r.y * k, r.w * k, r.h * k)
}

pub struct Canvas<'a> {
    pub icons: &'a mut Icons,
    pub images: Option<&'a mut ImageStore>,
    pub renderer: Option<&'a mut Renderer>,
    pub k: f32,
}

impl Canvas<'_> {
    pub fn paint(&mut self, p: &mut Painter, els: &[El], offset: (f32, f32), clip: Rect) {
        p.push_clip(scaled(clip, self.k));
        for el in els {
            let r = Rect::new(
                el.rect.x - offset.0,
                el.rect.y - offset.1,
                el.rect.w,
                el.rect.h,
            );
            let seen = r.x < clip.right()
                && r.right() > clip.x
                && r.y < clip.bottom()
                && r.bottom() > clip.y;
            if seen {
                self.one(p, &el.paint, r, clip);
            }
        }
        p.pop_clip();
    }

    fn one(&mut self, p: &mut Painter, paint: &Paint, r: Rect, clip: Rect) {
        let k = self.k;
        let area = scaled(r, k);
        match paint {
            Paint::None => {}
            Paint::Fill { color, radius } => p.fill(area, radius * k, *color),
            Paint::Frame { fill, line, radius } => {
                p.fill(area, radius * k, *fill);
                p.ring(area, radius * k, k, *line);
            }
            Paint::Ring {
                color,
                width,
                radius,
            } => p.ring(area, radius * k, width * k, *color),
            Paint::Bar {
                color,
                width,
                radius,
            } => {
                p.push_clip(scaled(Rect::new(r.x, r.y, *width, r.h), k));
                p.fill(area, radius * k, *color);
                p.pop_clip();
            }
            Paint::Cover { name, radius } => {
                let cover = match self.renderer.as_deref_mut() {
                    Some(rend) => self.icons.cover(rend, name),
                    None => None,
                };
                if let Some((tex, size)) = cover {
                    p.image_cover(tex, size, area, radius * k, (0.5, 0.5), Color::WHITE);
                }
            }
            Paint::Gradient { stops, radius } => {
                let [a, b, c] = stops.map(Color::hex);
                let half = r.w * 0.5;
                for (from, to, x, edge) in
                    [(a, b, r.x, r.x), (b, c, r.x + half, r.x + half - radius)]
                {
                    p.push_clip(scaled(Rect::new(x, r.y, half, r.h), k));
                    let run = Rect::new(edge, r.y, half + radius, r.h);
                    p.gradient(scaled(run, k), radius * k, from, to, 90.0);
                    p.pop_clip();
                }
            }
            Paint::Scrim { radius } => scrim(p, r, radius * k, k),
            Paint::Text { text, style } => {
                let style = match style.max_width {
                    Some(_) => *style,
                    None => style.width(r.w + 1.0).lines(1),
                };
                let style = TextStyle {
                    size: style.size * k,
                    letter_spacing: style.letter_spacing * k,
                    max_width: style.max_width.map(|w| w * k),
                    ..style
                };
                p.text(area.x, area.y, text, style);
            }
            Paint::Image { url, radius, back } => {
                let tex = match (
                    url,
                    self.images.as_deref_mut(),
                    self.renderer.as_deref_mut(),
                ) {
                    (Some(u), Some(store), Some(rend)) => store.texture(rend, u),
                    _ => None,
                };
                match tex {
                    Some(t) => {
                        p.image_cover(t.id, t.size, area, radius * k, (0.5, 0.5), Color::WHITE)
                    }
                    None => p.fill(area, radius * k, *back),
                }
            }
            Paint::Icon { name, color } => {
                let Some(rend) = self.renderer.as_deref_mut() else {
                    return;
                };
                let Some(svg) = self.icons.images.get(name) else {
                    return;
                };
                let fit = plan(svg, r, SvgFit::Contain, k);
                let round = if *name == "flag-us" {
                    fit.rect.h * 0.5
                } else {
                    0.0
                };
                match self.icons.cache.texture(rend, svg, fit.px.0, fit.px.1) {
                    Ok(tex) => p.image(
                        tex,
                        scaled(fit.rect, k),
                        round * k,
                        fit.uv,
                        tint_for(svg, *color),
                    ),
                    Err(e) => tracing::error!("icon {name} in {clip:?}: {e:?}"),
                }
            }
        }
    }
}

fn scrim(p: &mut Painter, r: Rect, radius: f32, k: f32) {
    let ink = Color::hex(LAYER_0);
    let half = r.h * 0.5;
    if half <= 0.0 {
        return;
    }
    let feather = FEATHER_DP.min(half);
    let top = Rect::new(r.x, r.y, r.w, half + feather);
    let bottom = Rect::new(r.x, r.y + half - feather, r.w, half + feather);
    p.push_clip(scaled(Rect::new(r.x, r.y, r.w, half), k));
    p.gradient(
        scaled(top, k),
        radius,
        ink.alpha(0.0),
        ink.alpha(0.3 * top.h / half),
        180.0,
    );
    p.pop_clip();
    p.push_clip(scaled(Rect::new(r.x, r.y + half, r.w, half), k));
    p.gradient(
        scaled(bottom, k),
        radius,
        ink.alpha((0.3 - 0.65 * feather / half).max(0.0)),
        ink.alpha(0.95),
        180.0,
    );
    p.pop_clip();
}
