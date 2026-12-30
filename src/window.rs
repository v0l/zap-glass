use anyhow::Result;
use glasswork::core::input::Event;
use glasswork::core::text_field::TextState;
use glasswork::core::text_focus::{KeyboardHint, KeyboardRequest};
use glasswork::winit_run::{self, Ready, WindowApp};
use glasswork::{Painter, Renderer};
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
    if let Some(store) = opts.settings.take() {
        app.use_settings(store)?;
    }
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

    fn copied(&mut self) -> Option<String> {
        self.app.ui.clipboard_out.take()
    }

    fn paste_requested(&mut self) -> bool {
        std::mem::take(&mut self.app.ui.want_paste)
    }

    fn primary_paste_requested(&mut self) -> bool {
        std::mem::take(&mut self.app.ui.want_primary_paste)
    }

    fn paste(&mut self, text: &str) {
        self.app.ui.paste(text);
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

    fn wanted_fullscreen(&mut self) -> Option<bool> {
        self.app.take_fullscreen()
    }

    fn fullscreen_changed(&mut self, on: bool) {
        self.app.fullscreen_changed(on);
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
    use crate::login_screen::{Step, nsec_field};
    use glasswork::clipboard::{Clipboard, Selection, pump};
    use glasswork::core::input::{Button, KeyName, Mods, Point};
    use glasswork::widgets::FixedMeasure;

    struct Fake(String);

    impl Clipboard for Fake {
        fn read(&mut self, _: Selection) -> Result<String> {
            Ok(self.0.clone())
        }

        fn write(&mut self, text: String) -> Result<()> {
            self.0 = text;
            Ok(())
        }
    }

    fn step(shell: &mut Shell, events: Vec<Event>) {
        let mut m = FixedMeasure::default();
        for e in events {
            shell.input(e);
        }
        for _ in 0..3 {
            let events = std::mem::take(&mut shell.queue);
            shell.app.frame(&events, 1.0 / 60.0, &mut m);
        }
    }

    #[test]
    fn a_paste_on_the_sign_in_key_field_puts_the_clipboard_text_in_it_and_copy_gives_nothing() {
        let mut shell = Shell {
            app: App::new(look_named("zap_stream"), scale_for(1280.0, 800.0, 1.0)),
            scale_override: None,
            queue: Vec::new(),
            first: true,
        };
        shell.app.account.login.show(Step::Key);
        step(&mut shell, Vec::new());
        let tree = &shell.app.ui.tree;
        let field = tree.find(nsec_field()).expect("the key field");
        let (x, y) = tree.nodes[field as usize].rect.center();
        let button = |down| Event::PointerButton {
            button: Button::Left,
            down,
        };
        step(&mut shell, vec![Event::PointerMoved(Point { x, y })]);
        step(&mut shell, vec![button(true)]);
        step(&mut shell, vec![button(false)]);
        let ctrl = |c| Event::Key {
            key: KeyName::Char(c),
            down: true,
            mods: Mods {
                ctrl: true,
                ..Mods::default()
            },
            repeat: false,
        };
        let mut board = Fake("nsec1throwaway".into());
        step(&mut shell, vec![ctrl('v')]);
        assert!(pump(&mut shell, Some(&mut board)));
        assert_eq!(shell.app.ui.field_text(nsec_field()), "nsec1throwaway");
        board.0 = "untouched".into();
        step(&mut shell, vec![ctrl('a'), ctrl('c'), ctrl('x')]);
        pump(&mut shell, Some(&mut board));
        assert_eq!(board.0, "untouched");
        assert_eq!(shell.app.ui.field_text(nsec_field()), "nsec1throwaway");
    }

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
