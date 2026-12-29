use glass_bench::Color;
use glass_bench::render::TextAlign;
use glass_bench::ui::parts::{PartStyle, Parts};

#[derive(Clone, Copy)]
pub struct Accent {
    pub primary: Color,
    pub bright: Color,
}

pub const fn rgb(v: u32) -> Color {
    Color::from_rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

pub const fn rgba(v: u32) -> Color {
    Color::from_rgba8((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const AMBER: Color = rgb(0xffb000);
pub const AMBER_BRIGHT: Color = rgb(0xffc200);
pub const ON_PRIMARY: Color = rgb(0x1a1100);
pub const BUTTON_NEUTRAL: Color = rgb(0x262626);
pub const LAYER_0: Color = rgb(0x0d0c0f);
pub const LAYER_1: Color = rgb(0x16141b);
pub const LAYER_2: Color = rgb(0x201d26);
pub const LAYER_3: Color = rgb(0x2c2933);
pub const LAYER_4: Color = rgb(0x9a95a3);
pub const LAYER_5: Color = rgb(0xc9c4cc);
pub const TEXT: Color = rgb(0xf2eee8);
pub const SIGNAL: Color = rgb(0x4d7cff);
pub const WARNING: Color = rgb(0xff563f);
pub const CREDIT: Color = rgb(0x05df72);
pub const WHITE: Color = rgb(0xffffff);
pub const BUTTON_TEXT: Color = WHITE;
pub const BLACK: Color = rgb(0x000000);
pub const CLEAR: Color = rgba(0x00000000);
pub const BLACK_60: Color = rgba(0x00000099);
pub const WHITE_10: Color = rgba(0xffffff1a);
pub const WHITE_20: Color = rgba(0xffffff33);
pub const GREY_0F: Color = rgb(0x0f0f0f);
pub const GREY_73: Color = rgb(0x737373);
pub const GREY_AA: Color = rgb(0xaaaaaa);
pub const GREY_EE: Color = rgb(0xeeeeee);
pub const GREY_F1: Color = rgb(0xf1f1f1);
pub const LIVE_RED: Color = rgb(0xfb2c36);

pub const DISPLAY: &str = "Bricolage Grotesque";

pub fn set_all(parts: &mut Parts, add: &[(&'static str, PartStyle)]) {
    for (name, style) in add {
        parts.set(name, *style);
    }
}

pub trait Build: Sized {
    fn align(self, value: TextAlign) -> Self;
    fn alpha(self, value: f32) -> Self;
    fn angle(self, value: f32) -> Self;
    fn bar(self, value: Color) -> Self;
    fn bar_width(self, value: f32) -> Self;
    fn clip(self, value: bool) -> Self;
    fn color(self, value: Color) -> Self;
    fn family(self, value: &'static str) -> Self;
    fn fill(self, value: Color) -> Self;
    fn gap(self, value: [f32; 2]) -> Self;
    fn halo(self, value: Color) -> Self;
    fn halo_width(self, value: f32) -> Self;
    fn height(self, value: f32) -> Self;
    fn hit(self, value: f32) -> Self;
    fn leading(self, value: f32) -> Self;
    fn line(self, value: Color) -> Self;
    fn line_dash(self, value: [f32; 2]) -> Self;
    fn line_edges(self, value: [f32; 4]) -> Self;
    fn line_width(self, value: f32) -> Self;
    fn lines(self, value: usize) -> Self;
    fn margin(self, value: [f32; 4]) -> Self;
    fn max_ch(self, value: f32) -> Self;
    fn max_height(self, value: f32) -> Self;
    fn max_width(self, value: f32) -> Self;
    fn outline(self, value: Color) -> Self;
    fn outline_offset(self, value: f32) -> Self;
    fn outline_width(self, value: f32) -> Self;
    fn pad(self, value: [f32; 4]) -> Self;
    fn radius(self, value: f32) -> Self;
    fn size(self, value: f32) -> Self;
    fn stops(self, value: [Color; 3]) -> Self;
    fn tabular(self, value: bool) -> Self;
    fn tracking(self, value: f32) -> Self;
    fn weight(self, value: u16) -> Self;
    fn width(self, value: f32) -> Self;
}

macro_rules! build_field {
    ($f:ident: $t:ty) => {
        fn $f(mut self, value: $t) -> Self {
            self.$f = Some(value);
            self
        }
    };
}

impl Build for PartStyle {
    build_field!(align: TextAlign);
    build_field!(alpha: f32);
    build_field!(angle: f32);
    build_field!(bar: Color);
    build_field!(bar_width: f32);
    build_field!(clip: bool);
    build_field!(color: Color);
    build_field!(family: &'static str);
    build_field!(fill: Color);
    build_field!(gap: [f32; 2]);
    build_field!(halo: Color);
    build_field!(halo_width: f32);
    build_field!(height: f32);
    build_field!(hit: f32);
    build_field!(leading: f32);
    build_field!(line: Color);
    build_field!(line_dash: [f32; 2]);
    build_field!(line_edges: [f32; 4]);
    build_field!(line_width: f32);
    build_field!(lines: usize);
    build_field!(margin: [f32; 4]);
    build_field!(max_ch: f32);
    build_field!(max_height: f32);
    build_field!(max_width: f32);
    build_field!(outline: Color);
    build_field!(outline_offset: f32);
    build_field!(outline_width: f32);
    build_field!(pad: [f32; 4]);
    build_field!(radius: f32);
    build_field!(size: f32);
    build_field!(stops: [Color; 3]);
    build_field!(tabular: bool);
    build_field!(tracking: f32);
    build_field!(weight: u16);
    build_field!(width: f32);
}

pub fn part() -> PartStyle {
    PartStyle::default()
}

pub fn display(size: f32, weight: u16) -> PartStyle {
    part().family(DISPLAY).size(size).weight(weight)
}

pub fn live_dot(colour: Color) -> PartStyle {
    square(10.0)
        .radius(5.0)
        .fill(colour)
        .halo(colour.alpha(0.22))
        .halo_width(4.0)
}

pub fn focus() -> PartStyle {
    part().outline(SIGNAL).outline_width(2.0)
}

pub fn focus_ring() -> PartStyle {
    focus().outline_offset(2.0)
}

pub fn prose() -> PartStyle {
    part().size(16.0).leading(1.5)
}

pub fn small() -> PartStyle {
    part().size(14.0).leading(1.4286)
}

pub fn body() -> PartStyle {
    prose().color(TEXT)
}

pub fn body_medium() -> PartStyle {
    body().weight(500)
}

pub fn body_muted() -> PartStyle {
    prose().color(LAYER_4)
}

pub fn note() -> PartStyle {
    small().color(LAYER_4)
}

pub fn small_strong() -> PartStyle {
    small().weight(600).color(TEXT)
}

pub fn label() -> PartStyle {
    part().size(16.0).weight(600).leading(1.0)
}

pub fn label_small() -> PartStyle {
    label().size(14.0)
}

pub fn bordered() -> PartStyle {
    part().line(LAYER_3).line_width(1.0)
}

pub fn ruled() -> PartStyle {
    part().line(LAYER_3).line_edges([0.0, 0.0, 1.0, 0.0])
}

pub fn dimmed() -> PartStyle {
    part().alpha(0.8)
}

pub fn square(side: f32) -> PartStyle {
    part().width(side).height(side)
}

pub fn gap_x(gap: f32) -> PartStyle {
    part().gap([0.0, gap])
}

pub fn gap_y(gap: f32) -> PartStyle {
    part().gap([gap, 0.0])
}
