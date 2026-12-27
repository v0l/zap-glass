use glass_bench::render::TextStyle;
use glass_bench::widgets::{Id, Measurer};
use glass_bench::{Color, Rect};

use crate::browse::compact_sats;
use crate::model::{CATEGORIES, FEED_WINDOW_SECS, Stream, coordinate};
use crate::screen::{self, NAV_ENTRIES, View, grouped};
use crate::site_paint::COVERS;

pub const LAYER_0: u32 = 0x0d0c0f;
pub const LAYER_1: u32 = 0x16141b;
pub const LAYER_2: u32 = 0x201d26;
pub const LAYER_3: u32 = 0x2c2933;
pub const LAYER_4: u32 = 0x9a95a3;
pub const LAYER_5: u32 = 0xc9c4cc;
pub const TEXT: u32 = 0xf2eee8;
pub const PRIMARY: u32 = 0xffb000;
pub const ON_PRIMARY: u32 = 0x1a1100;
pub const SIGNAL: u32 = 0x4d7cff;

pub const HEADER_DP: f32 = 56.0;
pub const SIDE_DP: f32 = 208.0;
pub const SIDE_MIN_DP: f32 = 1280.0;
const WORDMARK_MIN_DP: f32 = 768.0;
const SM_DP: f32 = 640.0;
const ZAPS_BESIDE_MIN_DP: f32 = 1100.0;
const ZAPS_DP: f32 = 340.0;
const CONTENT_MAX_DP: f32 = 1560.0;
const CARD_MIN_DP: f32 = 268.0;
const ZAP_ROWS: usize = 12;

pub const BODY: &str = "Instrument Sans";
const DISPLAY: [(f32, &str); 8] = [
    (16.0, "Bricolage 16"),
    (19.0, "Bricolage 19"),
    (20.0, "Bricolage 20"),
    (22.0, "Bricolage 22"),
    (26.0, "Bricolage 26"),
    (34.0, "Bricolage 34"),
    (46.0, "Bricolage 46"),
    (52.0, "Bricolage 52"),
];

macro_rules! font {
    ($name:literal) => {
        include_bytes!(concat!("../assets/fonts/", $name, ".ttf")) as &[u8]
    };
}

pub const FACES: [(&str, &[u8]); 12] = [
    (BODY, font!("InstrumentSans-400")),
    (BODY, font!("InstrumentSans-500")),
    (BODY, font!("InstrumentSans-600")),
    (BODY, font!("InstrumentSans-700")),
    ("Bricolage 16", font!("Bricolage-16-500")),
    ("Bricolage 19", font!("Bricolage-19-700")),
    ("Bricolage 20", font!("Bricolage-20-800")),
    ("Bricolage 22", font!("Bricolage-22-700")),
    ("Bricolage 26", font!("Bricolage-26-800")),
    ("Bricolage 34", font!("Bricolage-34-800")),
    ("Bricolage 46", font!("Bricolage-46-800")),
    ("Bricolage 52", font!("Bricolage-52-800")),
];

pub fn load_fonts(text: &mut glass_bench::render::TextEngine) {
    if text.has_family(BODY) {
        return;
    }
    for (family, bytes) in FACES {
        if !text.add_family(family, bytes.to_vec()) {
            tracing::error!("font {family} did not load");
        }
    }
    text.set_default_family(BODY);
}

fn display_family(px: f32) -> &'static str {
    DISPLAY
        .iter()
        .min_by(|a, b| (a.0 - px).abs().total_cmp(&(b.0 - px).abs()))
        .map_or(BODY, |d| d.1)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    None,
    Fill {
        color: Color,
        radius: f32,
    },
    Frame {
        fill: Color,
        line: Color,
        radius: f32,
    },
    Text {
        text: String,
        style: TextStyle,
    },
    Icon {
        name: &'static str,
        color: Color,
    },
    Image {
        url: Option<String>,
        radius: f32,
        back: Color,
    },
    Cover {
        name: &'static str,
        radius: f32,
    },
    Gradient {
        stops: [u32; 3],
        radius: f32,
    },
    Scrim {
        radius: f32,
    },
    Bar {
        color: Color,
        width: f32,
        radius: f32,
    },
    Ring {
        color: Color,
        width: f32,
        radius: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct El {
    pub name: String,
    pub rect: Rect,
    pub paint: Paint,
    pub id: Option<Id>,
    pub click: bool,
    pub open: Option<String>,
}

impl El {
    pub fn node_id(&self) -> Id {
        self.id.unwrap_or_else(|| Id::new(&self.name))
    }

    fn act(&mut self, id: Id) -> &mut El {
        self.id = Some(id);
        self.click = true;
        self
    }
}

pub struct Inputs {
    pub size: (f32, f32),
    pub signed_in: bool,
    pub avatar: Option<String>,
}

#[derive(Clone, Copy, Default)]
pub struct State {
    pub here: Option<usize>,
    pub hovered: Id,
    pub focused: Option<Id>,
    pub typing: bool,
}

pub fn styled(els: &[El], state: State) -> Vec<El> {
    let mut out = Vec::with_capacity(els.len() + 3);
    let lit = |id: Option<Id>| id.is_some_and(|id| id == state.hovered);
    let mut text = false;
    let mut icon = false;
    for el in els {
        let mut el = el.clone();
        let item =
            (0..NAV_ENTRIES.len()).find(|i| el.click && el.id == Some(screen::nav_entry(*i)));
        if let Some(i) = item {
            let on = state.here == Some(i);
            text = on || lit(el.id);
            icon = text;
            if text {
                el.paint = Paint::Fill {
                    color: hex(LAYER_2),
                    radius: 8.0,
                };
            }
            let r = el.rect;
            out.push(el);
            if on {
                out.push(El {
                    name: format!("nav.bar.{i}"),
                    rect: Rect::new(r.x, r.y, 11.0, r.h),
                    paint: Paint::Bar {
                        color: hex(PRIMARY),
                        width: 3.0,
                        radius: 8.0,
                    },
                    id: None,
                    click: false,
                    open: None,
                });
            }
            continue;
        }
        match &mut el.paint {
            Paint::Text { style, .. } if text && el.name.ends_with(".text") => {
                style.color = hex(TEXT);
            }
            Paint::Icon { color, .. } if icon && el.name.ends_with(".icon") => {
                *color = hex(TEXT);
            }
            _ => {}
        }
        if let Some(rest) = el.name.strip_prefix("tabs.")
            && let Some(Ok(i)) = rest.strip_suffix(".text").map(str::parse::<usize>)
            && state.hovered == screen::chip(i)
            && let Paint::Text { style, .. } = &mut el.paint
        {
            style.color = hex(TEXT);
        }
        if let Paint::Frame { line, .. } = &mut el.paint
            && el.name == "header.search"
            && state.typing
        {
            *line = hex(SIGNAL);
        }
        if let Paint::Fill { color, .. } = &mut el.paint {
            let watch = el.name == "hero.watch"
                && (lit(Some(screen::featured_watch())) || lit(Some(screen::featured())));
            if watch {
                *color = Color::new(color.r * 1.1, color.g * 1.1, color.b * 1.1, color.a);
            }
            if el.name == "header.login" && lit(el.id) {
                *color = color.alpha(0.8);
            }
        }
        let outline = (el.name.ends_with(".thumb") && lit(el.id.and(state_card(&el.name))))
            .then_some((el.rect, 12.0, 2.0, hex(LAYER_3), 0.0));
        let ring = (el.click && el.id.is_some() && el.id == state.focused).then_some((
            el.rect,
            8.0,
            2.0,
            hex(SIGNAL),
            2.0,
        ));
        out.push(el);
        for (r, radius, width, color, offset) in outline.into_iter().chain(ring) {
            let grow = offset + width;
            out.push(El {
                name: "ring".to_string(),
                rect: Rect::new(r.x - grow, r.y - grow, r.w + grow * 2.0, r.h + grow * 2.0),
                paint: Paint::Ring {
                    color,
                    width,
                    radius: radius + grow,
                },
                id: None,
                click: false,
                open: None,
            });
        }
    }
    out
}

fn state_card(name: &str) -> Option<Id> {
    let i = name.strip_prefix("card.")?.split('.').next()?;
    i.parse().ok().map(screen::card)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Site {
    pub header: Vec<El>,
    pub side: Vec<El>,
    pub drawer: Vec<El>,
    pub home: Vec<El>,
    pub tabs: Vec<El>,
    pub tabs_rect: Rect,
    pub tabs_width: f32,
    pub home_height: f32,
    pub main_x: f32,
}

pub fn has_side(width: f32) -> bool {
    width >= SIDE_MIN_DP
}

fn hex(c: u32) -> Color {
    Color::hex(c)
}

#[derive(Default)]
struct Out(Vec<El>);

impl Out {
    fn push(&mut self, name: impl Into<String>, rect: Rect, paint: Paint) -> &mut El {
        self.0.push(El {
            name: name.into(),
            rect,
            paint,
            id: None,
            click: false,
            open: None,
        });
        self.0.last_mut().expect("just pushed")
    }

    fn fill(&mut self, name: impl Into<String>, rect: Rect, color: u32, radius: f32) -> &mut El {
        let color = hex(color);
        self.push(name, rect, Paint::Fill { color, radius })
    }

    fn icon(
        &mut self,
        name: impl Into<String>,
        rect: Rect,
        icon: &'static str,
        color: u32,
    ) -> &mut El {
        let color = hex(color);
        self.push(name, rect, Paint::Icon { name: icon, color })
    }

    fn text(&mut self, name: impl Into<String>, rect: Rect, text: &str, style: TextStyle) {
        let text = text.to_string();
        self.push(name, rect, Paint::Text { text, style });
    }
}

struct Area {
    x: f32,
    w: f32,
    view_w: f32,
    view_h: f32,
}

struct Type<'a>(&'a mut dyn Measurer);

impl Type<'_> {
    fn body(size: f32, line: f32, weight: u16, color: u32) -> TextStyle {
        TextStyle::new(size, weight, hex(color))
            .family(BODY)
            .leading(line / size)
    }

    fn display(size: f32, line: f32, weight: u16, color: u32, em: f32) -> TextStyle {
        TextStyle::new(size, weight, hex(color))
            .family(display_family(size))
            .leading(line / size)
            .tracking(size * em)
    }

    fn width(&mut self, text: &str, style: TextStyle) -> f32 {
        self.0
            .measure_styled(text, &style.width(100_000.0).lines(1))
            .width
    }

    fn block(&mut self, text: &str, style: TextStyle, max: f32, lines: usize) -> (f32, f32) {
        let m = self.0.measure_styled(text, &style.width(max).lines(lines));
        let line = style.size * style.line_height;
        let rows = (m.height / line).round().clamp(1.0, lines as f32);
        (m.width.min(max), rows * line)
    }
}

fn header(ty: &mut Type, out: &mut Out, inputs: &Inputs) {
    let (width, signed_in) = (inputs.size.0, inputs.signed_in);
    let wide = width >= WORDMARK_MIN_DP;
    let desk = has_side(width);
    out.fill(
        "header",
        Rect::new(0.0, 0.0, width, HEADER_DP),
        LAYER_0,
        0.0,
    );
    out.fill(
        "header.rule",
        Rect::new(0.0, HEADER_DP - 1.0, width, 1.0),
        LAYER_3,
        0.0,
    );
    let mid = (HEADER_DP - 1.0) * 0.5;
    let mut x = 16.0;
    if !desk {
        out.push(
            "header.menu",
            Rect::new(x, mid - 18.0, 36.0, 36.0),
            Paint::None,
        )
        .act(screen::hamburger());
        out.icon(
            "header.menu.icon",
            Rect::new(x + 8.0, mid - 10.0, 20.0, 20.0),
            "hamburger",
            TEXT,
        );
        x += 48.0;
    }
    let logo_x = x;
    out.icon(
        "header.logo",
        Rect::new(x, mid - 10.45, 30.0, 20.9),
        "logo",
        PRIMARY,
    );
    x += 30.0;
    if wide {
        let style = Type::display(20.0, 28.0, 800, TEXT, -0.025);
        x += 8.0;
        let zap = ty.width("zap", style);
        let dot = ty.width(".", style);
        let all = ty.width("zap.stream", style);
        out.text(
            "header.wordmark",
            Rect::new(x, mid - 14.0, all, 28.0),
            "zap",
            style,
        );
        out.text(
            "header.wordmark.dot",
            Rect::new(x + zap, mid - 14.0, dot, 28.0),
            ".",
            style.color(hex(PRIMARY)),
        );
        out.text(
            "header.wordmark.rest",
            Rect::new(x + zap + dot, mid - 14.0, all - zap - dot, 28.0),
            "stream",
            style,
        );
        x += all;
    }
    out.push(
        "header.home",
        Rect::new(logo_x, mid - 14.0, x - logo_x, 28.0),
        Paint::None,
    )
    .act(screen::logo());
    let left = x - 16.0;

    let lang = Type::body(16.0, 24.0, 700, TEXT);
    let lang_w = ty.width("EN", lang);
    let (button, pad_y) = if desk {
        (Type::body(16.0, 16.0, 600, ON_PRIMARY), 8.0)
    } else {
        (Type::body(14.0, 14.0, 600, ON_PRIMARY), 6.0)
    };
    let login_w = if signed_in {
        32.0
    } else {
        ty.width("Login", button) + 24.0
    };
    let golive_w = if signed_in { 54.0 } else { 0.0 };
    let right = 24.0 + 8.0 + lang_w + 12.0 + login_w + golive_w;
    let rx = width - 16.0 - right;

    let free = width - 32.0 - left - right - 32.0;
    let search_w = free.clamp(0.0, 460.0);
    let search_x = if free > 460.0 {
        16.0 + left + (width - 32.0 - left - right - 460.0) * 0.5
    } else {
        16.0 + left + 16.0
    };
    let search = Rect::new(search_x, mid - 21.0, search_w, 42.0);
    out.push(
        "header.search",
        search,
        Paint::Frame {
            fill: hex(LAYER_1),
            line: hex(LAYER_3),
            radius: 12.0,
        },
    );
    out.push(
        "header.search.input",
        Rect::new(
            search.x + 13.0,
            mid - 12.0,
            (search.w - 50.0).max(0.0),
            24.0,
        ),
        Paint::None,
    );
    let lens = Rect::new(search.right() - 29.0, mid - 8.0, 16.0, 16.0);
    out.icon("header.search.icon", lens, "search", LAYER_4)
        .act(screen::search_go());

    let rx = rx + golive_w;
    out.icon(
        "header.flag",
        Rect::new(rx, mid - 12.0, 24.0, 24.0),
        "flag-us",
        TEXT,
    );
    out.text(
        "header.lang",
        Rect::new(rx + 32.0, mid - 10.0, lang_w, 20.0),
        "EN",
        lang,
    );
    let bx = rx + 32.0 + lang_w + 12.0;
    if signed_in {
        let avatar = Rect::new(bx, mid - 16.0, 32.0, 32.0);
        out.push(
            "header.avatar",
            avatar,
            Paint::Image {
                url: inputs.avatar.clone(),
                radius: 16.0,
                back: hex(LAYER_3),
            },
        )
        .act(screen::header_profile());
        let go = Rect::new(rx - 12.0 - 42.0, mid - 16.0, 42.0, 32.0);
        out.push(
            "header.golive",
            go,
            Paint::Frame {
                fill: hex(LAYER_0),
                line: hex(LAYER_3),
                radius: 12.0,
            },
        )
        .act(screen::go_live());
        out.icon(
            "header.golive.icon",
            Rect::new(go.x + 12.0, mid - 9.0, 18.0, 18.0),
            "clapperboard",
            TEXT,
        );
    } else {
        let h = button.size + pad_y * 2.0;
        let r = Rect::new(bx, mid - h * 0.5, login_w, h);
        out.fill("header.login", r, PRIMARY, 12.0)
            .act(screen::login_button());
        out.text(
            "header.login.text",
            Rect::new(r.x + 12.0, r.y + pad_y, login_w - 24.0, button.size),
            "Login",
            button,
        );
    }
}

fn nav_items(out: &mut Out, prefix: &str, x: f32, y: f32, w: f32) -> f32 {
    let style = Type::body(16.0, 24.0, 500, LAYER_4);
    for (i, (label, _, icon)) in NAV_ENTRIES.iter().enumerate() {
        let r = Rect::new(x, y + 42.0 * i as f32, w, 40.0);
        out.push(format!("{prefix}.item.{i}"), r, Paint::None)
            .act(screen::nav_entry(i));
        out.icon(
            format!("{prefix}.item.{i}.icon"),
            Rect::new(r.x + 10.0, r.y + 10.0, 20.0, 20.0),
            icon,
            LAYER_4,
        );
        out.text(
            format!("{prefix}.item.{i}.text"),
            Rect::new(r.x + 42.0, r.y + 8.0, (w - 52.0).max(0.0), 24.0),
            label,
            style,
        );
    }
    y + 42.0 * NAV_ENTRIES.len() as f32 - 2.0
}

fn following(out: &mut Out, view: &View, x: f32, y: f32, w: f32) {
    let live = view.sorted(FEED_WINDOW_SECS).live;
    let rows = view.following(&live);
    if rows.is_empty() {
        return;
    }
    let mut y = y + 28.0;
    out.text(
        "following",
        Rect::new(x + 10.0, y, w - 20.0, 20.0),
        "Following",
        Type::body(14.0, 20.0, 600, LAYER_4),
    );
    y += 28.0;
    for (i, s) in rows.iter().take(10).enumerate() {
        let r = Rect::new(x, y, w, 40.0);
        let row = out.push(format!("following.{i}"), r, Paint::None);
        row.act(screen::follow_row(i));
        row.open = Some(s.id.clone());
        out.push(
            format!("following.{i}.avatar"),
            Rect::new(x + 10.0, y + 6.0, 28.0, 28.0),
            Paint::Image {
                url: view.social.picture(&s.host).map(str::to_string),
                radius: 14.0,
                back: hex(LAYER_3),
            },
        );
        out.text(
            format!("following.{i}.name"),
            Rect::new(x + 48.0, y + 9.0, (w - 76.0).max(0.0), 22.5),
            &view.social.name(&s.host),
            Type::body(15.0, 22.5, 400, TEXT),
        );
        out.fill(
            format!("following.{i}.dot"),
            Rect::new(x + w - 18.0, y + 16.0, 8.0, 8.0),
            PRIMARY,
            4.0,
        );
        y += 42.0;
    }
}

fn side(out: &mut Out, view: &View, height: f32) {
    let h = (height - HEADER_DP).max(0.0);
    out.push("side", Rect::new(0.0, HEADER_DP, SIDE_DP, h), Paint::None);
    out.fill(
        "side.rule",
        Rect::new(SIDE_DP - 1.0, HEADER_DP, 1.0, h),
        LAYER_3,
        0.0,
    );
    let end = nav_items(out, "side", 12.0, HEADER_DP + 20.0, SIDE_DP - 25.0);
    following(out, view, 12.0, end, SIDE_DP - 25.0);
}

fn drawer(ty: &mut Type, out: &mut Out, view: &View, height: f32) {
    let style = Type::body(16.0, 24.0, 500, LAYER_4);
    let item = NAV_ENTRIES
        .iter()
        .map(|(label, _, _)| ty.width(label, style))
        .fold(0.0, f32::max)
        + 52.0;
    let w = item + 24.0;
    let back = hex(LAYER_2).alpha(0.9);
    out.push(
        "drawer",
        Rect::new(0.0, 0.0, w, height),
        Paint::Fill {
            color: back,
            radius: 0.0,
        },
    );
    let close = Rect::new(12.0, 16.0, 40.0, 40.0);
    out.push("drawer.close", close, Paint::None)
        .act(screen::drawer_close());
    out.icon(
        "drawer.close.icon",
        Rect::new(24.0, 28.0, 16.0, 16.0),
        "x",
        TEXT,
    );
    let end = nav_items(out, "drawer", 12.0, 80.0, item);
    following(out, view, 12.0, end, item);
}

fn hero(ty: &mut Type, out: &mut Out, view: &View, area: &Area, y: f32, s: &Stream) -> f32 {
    let key = coordinate(s);
    let rows = view.social.zaps.rows(&key);
    let beside = !rows.is_empty() && area.view_w >= ZAPS_BESIDE_MIN_DP;
    let small = area.view_w < SM_DP;
    let w = if beside {
        area.w - ZAPS_DP - 20.0
    } else {
        area.w
    };
    let aspect = if small { 4.0 / 3.0 } else { 16.0 / 9.0 };
    let h = (w / aspect).min((area.view_h * 0.7).min(620.0));
    let card = Rect::new(area.x, y, w, h);
    let el = out.push(
        "hero",
        card,
        Paint::Image {
            url: s.image.clone(),
            radius: 16.0,
            back: hex(LAYER_1),
        },
    );
    el.act(screen::featured());
    el.open = Some(s.id.clone());
    out.push("hero.scrim", card, Paint::Scrim { radius: 16.0 })
        .id = Some(screen::featured_thumb());

    let (ix, iy) = if small { (20.0, 16.0) } else { (28.0, 24.0) };
    let inner_w = card.w - ix * 2.0;
    let bottom = card.bottom() - iy;
    let button = Type::body(16.0, 24.0, 600, ON_PRIMARY);
    let watch_w = if small {
        0.0
    } else {
        ty.width("Watch stream", button) + 32.0
    };
    let room = if small {
        inner_w
    } else {
        inner_w - watch_w - 16.0
    };

    let px = (area.view_w * 0.036).clamp(26.0, 52.0);
    let title = Type::display(px, px * 1.02, 800, TEXT, -0.015);
    let ch = ty.width("0", title.tracking(0.0));
    let title_max = room.min(ch * 20.0);
    let name = view.social.name(&s.host);
    let meta = Type::body(16.0, 24.0, 400, LAYER_5);
    let mut parts = vec![name];
    parts.extend(internal_game(s).map(str::to_string));
    parts.extend(s.watching.map(|w| format!("{} watching", compact_sats(w))));
    let widths: Vec<f32> = parts.iter().map(|p| ty.width(p, meta)).collect();
    let mut lines = 1;
    let mut at = 0.0;
    let mut spots = Vec::new();
    for pw in &widths {
        if at > 0.0 && at + pw > room {
            lines += 1;
            at = 0.0;
        }
        spots.push((at, (lines - 1) as f32 * 24.0));
        at += pw + 16.0;
    }
    let meta_h = lines as f32 * 24.0;
    let (title_w, title_h) = ty.block(s.display_title(), title, title_max, 3);
    let title_w = if title_h > px * 1.5 {
        title_max
    } else {
        title_w
    };
    let top = bottom - (20.0 + 8.0 + title_h + 8.0 + meta_h) - 1.0;

    let live = Type::body(14.0, 20.0, 600, TEXT);
    let live_w = 18.0 + ty.width("Live now", live);
    let lx = card.x + ix;
    out.push("hero.live", Rect::new(lx, top, live_w, 20.0), Paint::None);
    out.push(
        "hero.halo",
        Rect::new(lx - 4.0, top + 1.0, 18.0, 18.0),
        Paint::Fill {
            color: hex(PRIMARY).alpha(0.22),
            radius: 9.0,
        },
    );
    out.fill(
        "hero.dot",
        Rect::new(lx, top + 5.0, 10.0, 10.0),
        PRIMARY,
        5.0,
    );
    out.text(
        "hero.live.text",
        Rect::new(lx + 18.0, top, live_w - 18.0, 20.0),
        "Live now",
        live,
    );
    let ty0 = top + 29.0;
    out.text(
        "hero.title",
        Rect::new(lx, ty0, title_w, title_h),
        s.display_title(),
        title.width(title_max).lines(3).css_wrap(),
    );
    let my = ty0 + title_h + 8.0;
    for (i, ((part, pw), (dx, dy))) in parts.iter().zip(&widths).zip(spots).enumerate() {
        out.text(
            format!("hero.meta.{i}"),
            Rect::new(lx + dx, my + dy, *pw, 24.0),
            part,
            meta,
        );
    }
    if !small {
        let r = Rect::new(card.right() - ix - watch_w, bottom - 44.0, watch_w, 44.0);
        let el = out.fill("hero.watch", r, PRIMARY, 12.0);
        el.id = Some(screen::featured_watch());
        el.open = Some(s.id.clone());
        out.text(
            "hero.watch.text",
            Rect::new(r.x + 16.0, r.y + 10.0, watch_w - 32.0, 24.0),
            "Watch stream",
            button,
        );
    }
    if rows.is_empty() {
        return card.bottom();
    }

    let who = Type::body(16.0, 24.0, 600, TEXT);
    let amount = Type::body(16.0, 24.0, 600, PRIMARY).tabular();
    let quote = Type::body(14.0, 20.0, 400, LAYER_4);
    let shown = &rows[..rows.len().min(ZAP_ROWS)];
    let row_h = |message: &str| if message.is_empty() { 47.0 } else { 67.0 };
    let list: f32 = shown.iter().map(|z| row_h(&z.message)).sum();
    let head = 16.0 + 17.25 + 42.5 + 12.0 + 1.0;
    let panel = if beside {
        Rect::new(card.right() + 20.0, y, ZAPS_DP, h)
    } else {
        Rect::new(
            area.x,
            card.bottom() + 20.0,
            area.w,
            (head + list + 2.0).min(340.0),
        )
    };
    out.push(
        "zaps",
        panel,
        Paint::Frame {
            fill: hex(LAYER_1),
            line: hex(LAYER_3),
            radius: 16.0,
        },
    )
    .id = Some(screen::zap_panel());
    let (px0, pw) = (panel.x + 1.0, panel.w - 2.0);
    out.push(
        "zaps.head",
        Rect::new(px0, panel.y + 1.0, pw, head),
        Paint::None,
    );
    let tx = px0 + 18.0;
    let label = Type::body(15.0, 17.25, 600, LAYER_4);
    out.text(
        "zaps.label",
        Rect::new(tx, panel.y + 17.0, pw - 36.0, 17.25),
        "Zapped in the last 24 hours",
        label,
    );
    let total = grouped(view.social.zaps.sats(&key));
    let big = Type::display(34.0, 42.5, 800, TEXT, -0.015).tabular();
    let big_w = ty.width(&total, big);
    let unit = Type::display(16.0, 24.0, 500, PRIMARY, -0.0319);
    let unit_w = ty.width("sats", unit);
    let ty1 = panel.y + 17.0 + 17.25;
    out.text(
        "zaps.total",
        Rect::new(tx, ty1, big_w + 4.0 + unit_w, 41.0),
        &total,
        big,
    );
    out.text(
        "zaps.sats",
        Rect::new(tx + big_w + 4.0, ty1 + 17.0, unit_w, 19.0),
        "sats",
        unit,
    );
    out.fill(
        "zaps.rule",
        Rect::new(px0, panel.y + head, pw, 1.0),
        LAYER_3,
        0.0,
    );
    let mut ry = panel.y + 1.0 + head;
    for (i, z) in shown.iter().enumerate() {
        let rh = row_h(&z.message);
        if ry + rh > panel.bottom() {
            break;
        }
        let sender = z
            .sender
            .as_deref()
            .map_or_else(|| "Anon".to_string(), |p| view.social.name(p));
        let sats = grouped(z.sats());
        let sw = ty.width(&sats, amount);
        out.push(
            format!("zaps.row.{i}"),
            Rect::new(px0, ry, pw, rh),
            Paint::None,
        );
        if ry + rh < panel.bottom() - 2.0 {
            out.fill(
                format!("zaps.row.{i}.rule"),
                Rect::new(px0, ry + rh - 1.0, pw, 1.0),
                LAYER_3,
                0.0,
            );
        }
        out.text(
            format!("zaps.row.{i}.who"),
            Rect::new(tx, ry + 11.0, pw - 36.0 - 12.0 - sw, 24.0),
            &sender,
            who,
        );
        out.text(
            format!("zaps.row.{i}.sats"),
            Rect::new(px0 + pw - 18.0 - sw, ry + 11.0, sw, 24.0),
            &sats,
            amount,
        );
        if !z.message.is_empty() {
            out.text(
                format!("zaps.row.{i}.message"),
                Rect::new(tx, ry + 35.0, pw - 36.0, 20.0),
                &z.message,
                quote,
            );
        }
        ry += rh;
    }
    if beside {
        card.bottom()
    } else {
        panel.bottom()
    }
}

#[derive(Default)]
struct Strip {
    els: Vec<El>,
    rect: Rect,
    width: f32,
}

fn tabs(ty: &mut Type, out: &mut Out, strip: &mut Strip, area: &Area, y: f32) -> f32 {
    out.push("tabs", Rect::new(area.x, y, area.w, 38.0), Paint::None);
    out.fill(
        "tabs.rule",
        Rect::new(area.x, y + 37.0, area.w, 1.0),
        LAYER_3,
        0.0,
    );
    let names = std::iter::once("All live").chain(CATEGORIES.iter().map(|c| c.name));
    let mut items = Out::default();
    let mut x = area.x;
    for (i, name) in names.enumerate() {
        let color = if i == 0 { TEXT } else { LAYER_4 };
        let style = Type::body(16.0, 24.0, 500, color);
        let w = ty.width(name, style);
        items
            .push(format!("tabs.{i}"), Rect::new(x, y, w, 38.0), Paint::None)
            .act(screen::chip(i));
        items.text(
            format!("tabs.{i}.text"),
            Rect::new(x, y, w, 24.0),
            name,
            style,
        );
        if i == 0 {
            items.fill("tabs.mark", Rect::new(x, y + 36.0, w, 2.0), PRIMARY, 0.0);
        }
        x += w + 24.0;
    }
    strip.els = items.0;
    strip.rect = Rect::new(area.x, y, area.w, 38.0);
    strip.width = x - 24.0 - area.x;
    y + 38.0
}

struct Badge<'a> {
    name: String,
    text: &'a str,
    zap: bool,
}

fn badge(ty: &mut Type, out: &mut Out, b: Badge, x: f32, y: f32, right: bool) {
    let color = if b.zap { PRIMARY } else { TEXT };
    let style = Type::body(13.0, 19.5, 600, color);
    let style = if b.zap { style.tabular() } else { style };
    let lead = if b.zap { 18.0 } else { 13.0 };
    let tw = ty.width(b.text, style);
    let w = 16.0 + lead + tw;
    let r = Rect::new(if right { x - w } else { x }, y, w, 23.5);
    out.push(
        b.name.clone(),
        r,
        Paint::Fill {
            color: hex(LAYER_0).alpha(0.8),
            radius: 6.0,
        },
    );
    if b.zap {
        out.icon(
            format!("{}.icon", b.name),
            Rect::new(r.x + 8.0, r.y + 5.75, 12.0, 12.0),
            "zap-filled",
            PRIMARY,
        );
    } else {
        out.fill(
            format!("{}.dot", b.name),
            Rect::new(r.x + 8.0, r.y + 8.25, 7.0, 7.0),
            PRIMARY,
            3.5,
        );
    }
    out.text(
        format!("{}.text", b.name),
        Rect::new(r.x + 8.0 + lead, r.y + 2.0, tw, 19.5),
        b.text,
        style,
    );
}

fn grid(
    ty: &mut Type,
    out: &mut Out,
    view: &View,
    area: &Area,
    y: f32,
    items: &[Stream],
    start: usize,
) -> f32 {
    let cols = (((area.w + 20.0) / (CARD_MIN_DP.min(area.w) + 20.0)).floor() as usize).max(1);
    let cw = (area.w - 20.0 * (cols - 1) as f32) / cols as f32;
    let th = cw * 9.0 / 16.0;
    let mut y = y;
    for (row, chunk) in items.chunks(cols).enumerate() {
        let mut tallest = 0.0f32;
        for (col, s) in chunk.iter().enumerate() {
            let i = start + row * cols + col;
            let x = area.x + (cw + 20.0) * col as f32;
            let title = Type::display(19.0, 23.75, 700, TEXT, -0.015);
            let host = Type::body(14.5, 21.75, 400, TEXT);
            let name = view.social.name(&s.host);
            let (title_w, title_h) = ty.block(s.display_title(), title, cw, 2);
            let title_w = if title_h > title.size * title.line_height * 1.5 {
                cw
            } else {
                title_w
            };
            let name_w = ty.width(&name, host).min(cw);
            let suffix = internal_game(s).map(|g| format!(" in {g}"));
            let suffix_w = suffix.as_deref().map_or(0.0, |t| ty.width(t, host));
            let col_w = title_w.max((name_w + suffix_w).min(cw));
            let h = th + 12.0 + title_h + 4.0 + 21.75;
            tallest = tallest.max(h);
            let el = out.push(format!("card.{i}"), Rect::new(x, y, cw, h), Paint::None);
            el.act(screen::card(i));
            el.open = Some(s.id.clone());
            let thumb = Rect::new(x, y, cw, th);
            out.push(
                format!("card.{i}.thumb"),
                thumb,
                Paint::Image {
                    url: s.image.clone(),
                    radius: 12.0,
                    back: hex(LAYER_1),
                },
            )
            .id = Some(screen::thumb(i));
            if s.image.is_none() {
                out.icon(
                    format!("card.{i}.placeholder"),
                    Rect::new(x + (cw - 60.0) * 0.5, y, 60.0, th),
                    "logo",
                    LAYER_3,
                );
            }
            let status = s
                .watching
                .map(|w| format!("{} watching", compact_sats(w)))
                .unwrap_or_else(|| "Live".to_string());
            badge(
                ty,
                out,
                Badge {
                    name: format!("card.{i}.status"),
                    text: &status,
                    zap: false,
                },
                x + 10.0,
                y + 10.0,
                false,
            );
            let sats = view.social.zaps.sats(&coordinate(s));
            if sats > 0 {
                let text = compact_sats(sats);
                badge(
                    ty,
                    out,
                    Badge {
                        name: format!("card.{i}.zapped"),
                        text: &text,
                        zap: true,
                    },
                    x + cw - 10.0,
                    y + 10.0,
                    true,
                );
            }
            let tt = y + th + 12.0;
            out.text(
                format!("card.{i}.title"),
                Rect::new(x, tt, col_w, title_h),
                s.display_title(),
                title.width(cw).lines(2).css_wrap(),
            );
            out.text(
                format!("card.{i}.host"),
                Rect::new(x, tt + title_h + 4.0, col_w, 21.75),
                &name,
                host,
            );
            if let Some(suffix) = suffix {
                out.text(
                    format!("card.{i}.game"),
                    Rect::new(
                        x + name_w,
                        tt + title_h + 4.0,
                        (cw - name_w).min(suffix_w),
                        21.75,
                    ),
                    &suffix,
                    host.color(hex(LAYER_4)),
                );
            }
        }
        y += tallest + 28.0;
    }
    y - 28.0
}

fn game_id(s: &Stream) -> Option<&str> {
    let word = |w: &str, digits: bool| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_alphabetic() || c == '-' || (digits && c.is_ascii_digit()))
    };
    s.tags.iter().map(String::as_str).find(|t| {
        t.split_once(':')
            .is_some_and(|(a, b)| word(a, false) && word(b, true))
    })
}

fn internal_game(s: &Stream) -> Option<&'static str> {
    let id = game_id(s)?.strip_prefix("internal:")?;
    CATEGORIES.iter().find(|c| c.id == id).map(|c| c.name)
}

const HEADING_DP: f32 = 41.3;

fn heading(out: &mut Out, section: usize, area: &Area, y: f32, text: &str) {
    let name = format!("section.{section}");
    out.push(
        name.clone(),
        Rect::new(area.x, y, area.w, HEADING_DP),
        Paint::None,
    );
    out.text(
        format!("{name}.text"),
        Rect::new(area.x, y + 16.0, area.w, 25.3),
        text,
        Type::display(22.0, 25.3, 700, TEXT, -0.015),
    );
}

fn popular(
    ty: &mut Type,
    out: &mut Out,
    area: &Area,
    y: f32,
    live: &[Stream],
    section: usize,
) -> f32 {
    let mut games: Vec<(&str, usize, u64)> = Vec::new();
    for s in live {
        let Some(id) = game_id(s) else {
            continue;
        };
        let viewers = s.watching.unwrap_or(0);
        match games.iter_mut().find(|g| g.0 == id) {
            Some(g) => {
                g.1 += 1;
                g.2 += viewers;
            }
            None => games.push((id, 1, viewers)),
        }
    }
    if games.is_empty() {
        return y;
    }
    games.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)));
    games.truncate(8);
    let mut y = y + 24.0;
    heading(out, section, area, y, "Popular categories");
    y += 16.0 + 25.3 + 24.0;
    let least = 150.0f32.min(area.w * 0.45);
    let cols = (((area.w + 16.0) / (least + 16.0)).floor() as usize).max(1);
    let w = (area.w - 16.0 * (cols - 1) as f32) / cols as f32;
    let cover_h = w * 4.0 / 3.0;
    let mut bottom = y;
    for (i, (id, count, viewers)) in games.iter().enumerate() {
        let x = area.x + (w + 16.0) * (i % cols) as f32;
        let top = y + (cover_h + 8.0 + 40.0 + 16.0) * (i / cols) as f32;
        let category = CATEGORIES
            .iter()
            .find(|c| id.strip_prefix("internal:") == Some(c.id));
        let name = category.map_or(*id, |c| c.name);
        if let Some(c) = category {
            let index = CATEGORIES.iter().position(|x| x.id == c.id).unwrap_or(0);
            out.push(
                format!("category.{i}"),
                Rect::new(x, top, w, cover_h + 48.0),
                Paint::None,
            )
            .act(screen::tile(index));
        } else {
            out.push(
                format!("category.{i}"),
                Rect::new(x, top, w, cover_h + 48.0),
                Paint::None,
            );
        }
        out.push(
            format!("category.{i}.cover"),
            Rect::new(x, top, w, cover_h),
            match category {
                Some(c) if COVERS.iter().any(|cover| cover.0 == c.id) => Paint::Cover {
                    name: c.id,
                    radius: 12.0,
                },
                Some(c) => Paint::Gradient {
                    stops: c.gradient,
                    radius: 12.0,
                },
                None => Paint::Fill {
                    color: hex(LAYER_1),
                    radius: 12.0,
                },
            },
        );
        badge(
            ty,
            out,
            Badge {
                name: format!("category.{i}.badge"),
                text: &format!("{count} live"),
                zap: false,
            },
            x + 10.0,
            top + 10.0,
            false,
        );
        out.text(
            format!("category.{i}.name"),
            Rect::new(x, top + cover_h + 8.0, w, 20.0),
            name,
            Type::body(16.0, 20.0, 600, TEXT),
        );
        let sub = if *viewers > 0 {
            format!("{} watching", compact_sats(*viewers))
        } else {
            "Live now".to_string()
        };
        out.text(
            format!("category.{i}.sub"),
            Rect::new(x, top + cover_h + 28.0, w, 20.0),
            &sub,
            Type::body(14.0, 20.0, 400, LAYER_4),
        );
        bottom = bottom.max(top + cover_h + 48.0);
    }
    bottom
}

fn home(
    ty: &mut Type,
    out: &mut Out,
    strip: &mut Strip,
    view: &View,
    width: f32,
    height: f32,
    main_x: f32,
) -> f32 {
    let main_w = (width - main_x).max(0.0);
    let (px, py) = if width < SM_DP {
        (16.0, 16.0)
    } else {
        (32.0, 28.0)
    };
    let area = Area {
        x: main_x + px,
        w: (main_w.min(CONTENT_MAX_DP) - px * 2.0).max(0.0),
        view_w: width,
        view_h: height,
    };
    let mut y = HEADER_DP + py;
    let nothing = view.featured().is_none() && view.sections().iter().all(|s| s.1.is_empty());
    for (i, (relay, cause)) in view.failures.iter().filter(|_| nothing).enumerate() {
        out.text(
            format!("notice.{i}"),
            Rect::new(area.x, y, area.w, 20.0),
            &format!("Could not load from {relay}: {cause}"),
            Type::body(14.0, 20.0, 400, LAYER_4),
        );
        y += 28.0;
    }
    if let Some(f) = view.featured() {
        y = hero(ty, out, view, &area, y, &f) + 40.0;
    }
    y = tabs(ty, out, strip, &area, y) + 24.0;
    let sections = view.sections();
    let following = sections
        .iter()
        .any(|(name, items)| *name == "Following" && !items.is_empty());
    let mut start = 0;
    let mut section = 0;
    for (name, items) in &sections {
        if items.is_empty() {
            continue;
        }
        if following {
            if section > 0 {
                y += 24.0;
            }
            heading(out, section, &area, y, name);
            y += 25.3 + 16.0 + 24.0;
        }
        y = grid(ty, out, view, &area, y, items, start);
        start += items.len();
        section += 1;
    }
    let live = view.sorted(FEED_WINDOW_SECS).live;
    y = popular(
        ty,
        out,
        &area,
        y,
        &live,
        if following { section } else { 0 },
    );
    if start == 0 {
        let text = if view.loading {
            "Loading streams"
        } else if view.unreachable {
            "Could not load from any relay"
        } else {
            "Nobody is live"
        };
        out.text(
            "empty",
            Rect::new(area.x, y, area.w, 24.0),
            text,
            Type::body(16.0, 24.0, 400, LAYER_4),
        );
        y += 24.0;
    }
    y + py - HEADER_DP
}

#[derive(serde::Serialize)]
pub struct Reported {
    pub rect: [f32; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
}

fn rgb(c: Color) -> String {
    let v = |x: f32| (x * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", v(c.r), v(c.g), v(c.b))
}

impl Reported {
    fn of(e: &El) -> Reported {
        let r = e.rect;
        let mut out = Reported {
            rect: [r.x, r.y, r.w, r.h],
            text: None,
            family: None,
            size: None,
            weight: None,
            color: None,
            bg: None,
            radius: None,
        };
        match &e.paint {
            Paint::Text { text, style } => {
                out.text = Some(text.clone());
                out.family = style.family;
                out.size = Some(style.size);
                out.weight = Some(style.weight);
                out.color = Some(rgb(style.color));
            }
            Paint::Fill { color, radius } => {
                out.bg = Some(rgb(*color));
                out.radius = Some(*radius);
            }
            Paint::Frame { fill, radius, .. } => {
                out.bg = Some(rgb(*fill));
                out.radius = Some(*radius);
            }
            Paint::Image { radius, .. }
            | Paint::Cover { radius, .. }
            | Paint::Gradient { radius, .. } => {
                out.radius = Some(*radius);
            }
            Paint::Icon { color, .. } => out.color = Some(rgb(*color)),
            _ => {}
        }
        out
    }
}

pub fn rects_from(
    events: &[crate::model::RawEvent],
    now: u64,
    size: (f32, f32),
) -> std::collections::BTreeMap<String, Reported> {
    let mut text = glass_bench::render::TextEngine::new(false);
    load_fonts(&mut text);
    let mut view = View::new(screen::Page::Home, crate::model::streams_from(events), now);
    view.social = crate::browse::Social::from_events(events, now, None);
    view.size_dp = size;
    let inputs = Inputs {
        size,
        signed_in: false,
        avatar: None,
    };
    let site = layout(&view, &inputs, &mut text);
    let state = State {
        here: Some(0),
        ..State::default()
    };
    [
        &site.header,
        &site.side,
        &site.drawer,
        &site.home,
        &site.tabs,
    ]
    .into_iter()
    .flat_map(|els| styled(els, state))
    .map(|e| (e.name.clone(), Reported::of(&e)))
    .collect()
}

pub fn layout(view: &View, inputs: &Inputs, meas: &mut dyn Measurer) -> Site {
    let (width, height) = inputs.size;
    let mut ty = Type(meas);
    let main_x = if has_side(width) { SIDE_DP } else { 0.0 };
    let mut head = Out::default();
    header(&mut ty, &mut head, inputs);
    let mut left = Out::default();
    let mut fly = Out::default();
    if has_side(width) {
        side(&mut left, view, height);
    } else {
        drawer(&mut ty, &mut fly, view, height);
    }
    let mut body = Out::default();
    let mut strip = Strip::default();
    let home_height = home(&mut ty, &mut body, &mut strip, view, width, height, main_x);
    Site {
        header: head.0,
        side: left.0,
        drawer: fly.0,
        home: body.0,
        tabs: strip.els,
        tabs_rect: strip.rect,
        tabs_width: strip.width,
        home_height,
        main_x,
    }
}
