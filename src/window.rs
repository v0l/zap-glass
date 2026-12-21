use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glass_bench::core::input::{Button, Event, KeyName, Point, TouchPhase};
use glass_bench::winit_keys::{key_name_physical, mods_of};
use glass_bench::{Gpu, Renderer};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use crate::app::{App, look_named, scale_for};
use crate::gpu::{AdapterReport, log_adapters, report};

pub struct Options {
    pub theme: String,
    pub scale_override: Option<f32>,
    pub software: bool,
    pub size: Option<(u32, u32)>,
    pub frames: Option<u32>,
}

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    app: App,
    last: Instant,
    pointer: Point,
    mods: ModifiersState,
    queue: Vec<Event>,
    drawn: u32,
}

struct Runner {
    opts: Options,
    live: Option<Live>,
    error: Option<anyhow::Error>,
}

fn factor_of(window: &Window, over: Option<f32>) -> f32 {
    over.unwrap_or(window.scale_factor() as f32)
}

impl Runner {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<Live> {
        let mut attrs = Window::default_attributes().with_title("zap.stream");
        if let Some((w, h)) = self.opts.size {
            attrs = attrs.with_inner_size(winit::dpi::PhysicalSize::new(w, h));
        }
        let window = Arc::new(el.create_window(attrs).context("create the window")?);
        let (gpu, surface) = if self.opts.software {
            let gpu = Gpu::software()?;
            let surface = gpu
                .instance
                .create_surface(window.clone())
                .context("create the surface")?;
            (gpu, surface)
        } else {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let surface = instance
                .create_surface(window.clone())
                .context("create the surface")?;
            (Gpu::with_instance(instance, Some(&surface))?, surface)
        };
        let gpu = Arc::new(gpu);
        let info = gpu.adapter.get_info();
        let adapters: Vec<AdapterReport> = report(&gpu.instance, &info);
        log_adapters(&info.name, &adapters);
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .context("the adapter cannot present to this surface")?;
        config.format = config.format.remove_srgb_suffix();
        config.view_formats = vec![];
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(gpu)?;
        let factor = factor_of(&window, self.opts.scale_override);
        let scale = scale_for(size.width as f32, size.height as f32, factor);
        tracing::info!(
            width_px = size.width,
            height_px = size.height,
            scale = factor,
            width_dp = scale.width_dp,
            class = scale.size_class().name(),
            format = ?config.format,
            "window ready"
        );
        Ok(Live {
            window,
            surface,
            config,
            renderer,
            app: App::new(look_named(&self.opts.theme), scale),
            last: Instant::now(),
            pointer: Point { x: 0.0, y: 0.0 },
            mods: ModifiersState::empty(),
            queue: Vec::new(),
            drawn: 0,
        })
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        match self.start(el) {
            Ok(live) => {
                live.window.request_redraw();
                self.live = Some(live);
            }
            Err(e) => {
                tracing::error!("start failed: {e:#}");
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.live = None;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let over = self.opts.scale_override;
        let max_frames = self.opts.frames;
        let Some(l) = self.live.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                l.config.width = s.width.max(1);
                l.config.height = s.height.max(1);
                l.surface.configure(&l.renderer.gpu.device, &l.config);
                let scale = scale_for(
                    l.config.width as f32,
                    l.config.height as f32,
                    factor_of(&l.window, over),
                );
                tracing::info!(
                    width_dp = scale.width_dp,
                    class = scale.size_class().name(),
                    "resized"
                );
                l.app.resize(scale);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let scale = scale_for(
                    l.config.width as f32,
                    l.config.height as f32,
                    factor_of(&l.window, over),
                );
                l.app.resize(scale);
            }
            WindowEvent::ModifiersChanged(m) => l.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                l.pointer = Point {
                    x: position.x as f32,
                    y: position.y as f32,
                };
                l.queue.push(Event::PointerMoved(l.pointer));
            }
            WindowEvent::CursorLeft { .. } => l.queue.push(Event::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Right => Button::Right,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::Back => Button::Back,
                    MouseButton::Forward => Button::Forward,
                    MouseButton::Other(_) => return,
                };
                l.queue.push(Event::PointerButton {
                    button,
                    down: state == ElementState::Pressed,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy, lines) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (-x, -y, true),
                    MouseScrollDelta::PixelDelta(p) => (-p.x as f32, -p.y as f32, false),
                };
                l.queue.push(Event::Wheel {
                    dx,
                    dy,
                    lines,
                    mods: mods_of(l.mods),
                });
            }
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    winit::event::TouchPhase::Started => TouchPhase::Started,
                    winit::event::TouchPhase::Moved => TouchPhase::Moved,
                    winit::event::TouchPhase::Ended => TouchPhase::Ended,
                    winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
                };
                l.queue.push(Event::Touch {
                    id: t.id,
                    phase,
                    at: Point {
                        x: t.location.x as f32,
                        y: t.location.y as f32,
                    },
                });
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let key = key_name_physical(&event.logical_key, &event.physical_key);
                if key != KeyName::Other {
                    l.queue.push(Event::Key {
                        key,
                        down: event.state == ElementState::Pressed,
                        mods: mods_of(l.mods),
                        repeat: event.repeat,
                    });
                }
            }
            WindowEvent::RedrawRequested => {
                let dt = l.last.elapsed().as_secs_f32().min(0.1);
                l.last = Instant::now();
                let events = std::mem::take(&mut l.queue);
                l.app.frame(&events, dt, &mut l.renderer);
                let p = l.app.paint(l.config.width as f32, l.config.height as f32);
                if let wgpu::CurrentSurfaceTexture::Success(f)
                | wgpu::CurrentSurfaceTexture::Suboptimal(f) = l.surface.get_current_texture()
                {
                    let view = f.texture.create_view(&Default::default());
                    if let Err(e) = l.renderer.render_to(&p, Some((&view, l.config.format))) {
                        tracing::error!("render failed: {e:#}");
                    }
                    l.renderer.gpu.queue.present(f);
                }
                l.drawn += 1;
                if l.drawn == 1 {
                    tracing::info!("first frame presented");
                }
                if max_frames.is_some_and(|m| l.drawn >= m) {
                    tracing::info!(frames = l.drawn, "frame limit reached, closing");
                    el.exit();
                    return;
                }
                l.window.request_redraw();
            }
            _ => {}
        }
    }
}

pub fn run(opts: Options) -> Result<()> {
    let el = EventLoop::new().context("create the event loop")?;
    el.set_control_flow(ControlFlow::Poll);
    let mut runner = Runner {
        opts,
        live: None,
        error: None,
    };
    el.run_app(&mut runner).context("run the event loop")?;
    match runner.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
