use anyhow::Result;
use glass_bench::core::input::Event;
use glass_bench::core::text_field::TextState;
use glass_bench::core::text_focus::{KeyboardHint, KeyboardRequest};
use glass_bench::winit_run::{self, Ready, WindowApp};
use glass_bench::{Painter, Renderer};
use winit::event_loop::EventLoop;

use crate::app::{App, look_named, scale_for};
use crate::gpu::{log_adapters, report};

pub struct Options {
    pub theme: String,
    pub accent: String,
    pub settings: Option<std::rc::Rc<dyn crate::config::ConfigStore>>,
    pub scale_override: Option<f32>,
    pub software: bool,
    pub size: Option<(u32, u32)>,
    pub frames: Option<u32>,
    pub seconds: Option<f32>,
    pub controller: Option<crate::session::Controller>,
    pub loader: Option<crate::loader::Setup>,
    pub image_cache: std::path::PathBuf,
    pub page: Option<crate::screen::Page>,
}

pub fn app(opts: &mut Options) -> Result<App> {
    let scale = scale_for(
        opts.size.map_or(800.0, |s| s.0 as f32),
        opts.size.map_or(600.0, |s| s.1 as f32),
        opts.scale_override.unwrap_or(1.0),
    );
    let mut app = App::new(look_named(&opts.theme), scale);
    if opts.theme == "zap_stream" {
        app.set_accent(&opts.accent);
    }
    app.settings = opts.settings.take();
    if let Some(c) = opts.controller.take() {
        app.attach(c);
    }
    if let Some(setup) = opts.loader.take() {
        app.load(setup, opts.image_cache.clone())?;
    }
    if let Some(page) = opts.page.take() {
        app.open(page);
    }
    Ok(app)
}

struct Shell {
    app: App,
    scale_override: Option<f32>,
    queue: Vec<Event>,
    first: bool,
}

impl WindowApp for Shell {
    fn ready(&mut self, ready: &Ready) {
        let info = ready.gpu.adapter.get_info();
        log_adapters(&info.name, &report(&ready.gpu.instance, &info));
        let factor = self
            .scale_override
            .unwrap_or(ready.window.scale_factor() as f32);
        let scale = scale_for(ready.width as f32, ready.height as f32, factor);
        tracing::info!(
            width_px = ready.width,
            height_px = ready.height,
            scale = factor,
            width_dp = scale.width_dp,
            class = scale.size_class().name(),
            format = ?ready.format,
            "window ready"
        );
        self.app.resize(scale);
    }

    fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
        let factor = self.scale_override.unwrap_or(scale_factor as f32);
        let scale = scale_for(width as f32, height as f32, factor);
        tracing::info!(
            width_dp = scale.width_dp,
            class = scale.size_class().name(),
            "resized"
        );
        self.app.resize(scale);
    }

    fn safe_area(&mut self, insets_dp: [f32; 4]) {
        self.app.set_safe_area(insets_dp);
    }

    fn input(&mut self, event: Event) {
        self.queue.push(event);
    }

    fn keyboard_requests(&mut self) -> Vec<KeyboardRequest> {
        self.app.keyboard_requests()
    }

    fn text_input(&self) -> Option<(KeyboardHint, TextState)> {
        self.app.text_input()
    }

    fn frame(&mut self, r: &mut Renderer, dt: f32, width: f32, height: f32) -> Painter {
        let events = std::mem::take(&mut self.queue);
        self.app.drive(&events, dt, r);
        if self.app.take_leave() {
            leave_app();
        }
        if self.first {
            self.first = false;
            tracing::info!("first frame presented");
        }
        self.app.paint(width, height, Some(r))
    }

    fn needs_redraw(&self) -> bool {
        self.app.needs_redraw()
    }

    fn set_wake(&mut self, wake: crate::wake::Wake) {
        self.app.set_wake(wake);
    }
}

#[cfg(target_os = "android")]
fn leave_app() {
    if let Err(e) = crate::android::move_to_back() {
        tracing::error!("leaving the app: {e:#}");
    }
}

#[cfg(not(target_os = "android"))]
fn leave_app() {}

pub fn run(mut opts: Options, event_loop: Option<EventLoop<()>>) -> Result<()> {
    let app = app(&mut opts)?;
    let shell = Shell {
        app,
        scale_override: opts.scale_override,
        queue: Vec::new(),
        first: true,
    };
    let wopts = winit_run::Options {
        title: "zap.stream".to_string(),
        size: opts.size,
        software: opts.software,
        max_frames: opts.frames,
        max_seconds: opts.seconds,
    };
    match event_loop {
        Some(el) => winit_run::run_on(el, shell, wopts)?,
        None => winit_run::run(shell, wopts)?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_insets_reach_the_layout() {
        let mut shell = Shell {
            app: App::new(look_named("zap_stream"), scale_for(412.0, 900.0, 1.0)),
            scale_override: None,
            queue: Vec::new(),
            first: true,
        };
        shell.safe_area([0.0, 52.0, 0.0, 24.0]);
        assert_eq!(shell.app.ui.safe, [0.0, 52.0, 0.0, 24.0]);
    }
}
