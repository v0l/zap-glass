use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use glasswork::Renderer;
use glasswork::core::input::{Event, KeyName, Mods};

use crate::app::{App, look_named, scale_for};
use crate::arrival::Report;
use crate::artwork::load_fonts;
use crate::screen::Page;

pub struct Walk {
    pub setup: crate::loader::Setup,
    pub images: std::path::PathBuf,
    pub width: u32,
    pub height: u32,
    pub factor: f32,
    pub dwell: Duration,
    pub software: bool,
    pub json: bool,
}

#[derive(serde::Serialize)]
struct Step {
    step: String,
    complete: bool,
    sleeps_on_old_page: bool,
    max_frame_ms: f32,
    offset: f32,
    texture_mb: f32,
    #[serde(flatten)]
    arrival: Option<Report>,
}

fn resolve(app: &App, step: &str) -> Result<Page> {
    let (name, arg) = match step.split_once(':') {
        Some((n, a)) => (n, Some(a.to_string())),
        None => (step, None),
    };
    let arg = match (name, arg.as_deref()) {
        ("stream", Some("first")) => app.view.featured().map(|s| s.id.clone()),
        ("profile", Some("first")) => app.view.featured().map(|s| s.host.clone()),
        ("video", Some("first")) => app.first_video(false),
        ("short", Some("first")) => app.first_video(true),
        _ => arg,
    };
    Page::parse(name, arg.as_deref())
        .with_context(|| format!("unknown page {step:?} or nothing loaded to resolve it"))
}

fn escape(down: bool) -> Event {
    Event::Key {
        key: KeyName::Escape,
        down,
        mods: Mods::default(),
        repeat: false,
    }
}

pub fn run(steps: &[String], walk: Walk) -> Result<()> {
    let (gpu, _) = crate::gpu::open(walk.software)?;
    let mut r = Renderer::new(gpu)?;
    load_fonts(&mut r.text);
    let (w, h) = (walk.width, walk.height);
    let scale = scale_for(w as f32, h as f32, walk.factor);
    let mut app = App::new(look_named("dark"), scale);
    app.load(walk.setup, walk.images)?;
    let mut out = Vec::new();
    for step in steps {
        let mut events = Vec::new();
        if step == "back" {
            events = vec![escape(true), escape(false)];
        } else {
            let page = resolve(&app, step)?;
            app.open(page);
        }
        let start = Instant::now();
        let mut last = start;
        let mut slowest = 0.0f32;
        let mut arrival = None;
        let mut sleeps = None;
        while start.elapsed() < walk.dwell {
            let began = Instant::now();
            let dt = began.duration_since(last).as_secs_f32();
            last = began;
            app.drive(&std::mem::take(&mut events), dt, &mut r);
            let painted = app.paint(w as f32, h as f32, Some(&mut r));
            r.render(&painted)?;
            let pressed = step == "back";
            sleeps.get_or_insert(pressed && !app.needs_redraw());
            slowest = slowest.max(began.elapsed().as_secs_f32() * 1000.0);
            arrival = arrival.or_else(|| app.take_arrival());
            std::thread::sleep(Duration::from_millis(16).saturating_sub(began.elapsed()));
        }
        out.push(Step {
            step: step.clone(),
            complete: arrival.is_some(),
            sleeps_on_old_page: sleeps.unwrap_or(false),
            max_frame_ms: slowest,
            offset: app.offset(),
            texture_mb: app.texture_bytes() as f32 / 1e6,
            arrival: arrival.or_else(|| app.pending_arrival()),
        });
        if out.len() < steps.len() {
            app.scroll_down(h as f32 / walk.factor);
        }
    }
    if walk.json {
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    for s in &out {
        let a = s.arrival.as_ref();
        println!(
            "{} -> {}: first {:.0} ms, full {}, decoded {} ({:.0} ms on the UI thread), slowest frame {:.0} ms, offset {:.0}, textures {:.0} MB{}",
            s.step,
            a.map_or("?", |a| a.page),
            a.map_or(0.0, |a| a.first_ms),
            match a {
                Some(a) if s.complete => format!("{:.0} ms", a.full_ms),
                _ => "not complete".to_string(),
            },
            a.map_or(0, |a| a.decoded),
            a.map_or(0.0, |a| a.ui_decode_ms),
            s.max_frame_ms,
            s.offset,
            s.texture_mb,
            if s.sleeps_on_old_page {
                ", WINDOW SLEEPS ON THE OLD PAGE until another event"
            } else {
                ""
            }
        );
    }
    Ok(())
}
