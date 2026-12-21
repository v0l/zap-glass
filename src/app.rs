use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use glass_bench::core::SizeClass;
use glass_bench::core::input::Event;
use glass_bench::core::nav::NavStack;
use glass_bench::render::image_out::write_png;
use glass_bench::widgets::{FrameInfo, Look, Measurer, Query, Responses, Tree, Ui};
use glass_bench::{Gpu, Painter, Rect, Renderer, Scale};

use crate::screen::Shell;

pub fn scale_for(width_px: f32, height_px: f32, factor: f32) -> Scale {
    let factor = if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    };
    Scale {
        factor,
        width_dp: width_px.max(1.0) / factor,
        height_dp: height_px.max(1.0) / factor,
    }
}

pub fn look_named(theme: &str) -> Look {
    match theme {
        "daylight" => Look::flat(),
        _ => Look::cinema(),
    }
}

pub struct App {
    pub ui: Ui,
    pub nav: NavStack<u32>,
    pub shell: Shell,
}

impl App {
    pub fn new(look: Look, scale: Scale) -> App {
        App {
            ui: Ui::new(look, scale),
            nav: NavStack::new(0),
            shell: Shell::default(),
        }
    }

    pub fn resize(&mut self, scale: Scale) {
        self.ui.scale = scale;
    }

    pub fn class(&self) -> SizeClass {
        self.ui.scale.size_class()
    }

    pub fn frame(&mut self, events: &[Event], dt: f32, meas: &mut dyn Measurer) -> FrameInfo {
        let class = self.class();
        let shell = &mut self.shell;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| shell.build(t, r, q, class);
        self.ui.frame(&mut self.nav, events, dt, meas, &mut build)
    }

    pub fn paint(&mut self, width_px: f32, height_px: f32) -> Painter {
        let mut p = Painter::new(width_px, height_px);
        p.fill(
            Rect::new(0.0, 0.0, width_px, height_px),
            0.0,
            self.ui.look.theme.ink,
        );
        p.snapshot_backdrop();
        self.ui.paint(&mut p);
        p
    }
}

pub fn still(
    r: &mut Renderer,
    width: u32,
    height: u32,
    factor: f32,
    theme: &str,
) -> Result<(u32, u32, Vec<u8>)> {
    let scale = scale_for(width as f32, height as f32, factor);
    let mut app = App::new(look_named(theme), scale);
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, r);
    }
    let p = app.paint(width as f32, height as f32);
    r.render(&p)?;
    r.read_rgba()
}

pub fn write_still(
    gpu: Arc<Gpu>,
    out: &Path,
    width: u32,
    height: u32,
    factor: f32,
    theme: &str,
) -> Result<()> {
    let mut r = Renderer::new(gpu)?;
    let (w, h, rgba) = still(&mut r, width, height, factor, theme)?;
    write_png(out, w, h, &rgba)
}
