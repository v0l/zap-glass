pub mod app;
pub mod cli;
pub mod config;
pub mod fetch;
pub mod gpu;
pub mod images;
pub mod logging;
pub mod model;
pub mod paths;
pub mod screen;
pub mod window;

use anyhow::{Context, Result};
use clap::Parser;

use cli::{Cli, Command};
use config::{effective, get_effective};
use paths::Paths;

pub fn main_with(args: impl IntoIterator<Item = String>) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    match dispatch(cli) {
        Ok(()) => 0,
        Err(e) => {
            tracing::error!("{e:#}");
            eprintln!("error: {e:#}");
            1
        }
    }
}

fn dispatch(cli: Cli) -> Result<()> {
    let paths = Paths::resolve(cli.home.as_deref())?;
    let command = cli.command.unwrap_or(Command::Run {
        software: false,
        frames: None,
        width: None,
        height: None,
    });
    match command {
        Command::Check {
            width,
            height,
            scale,
            software,
            no_gpu,
            json,
        } => {
            let r = cli::check_report(width, height, scale, software, no_gpu);
            if json {
                println!("{}", serde_json::to_string_pretty(&r)?);
            } else {
                print!("{}", cli::render_check(&r));
            }
            if r.adapter_error.is_some() {
                anyhow::bail!("no usable adapter");
            }
            Ok(())
        }
        Command::Images { fixture, dir, max } => {
            let _guard = logging::init(&paths.logs(), "info", false)?;
            cli::run_images(&fixture, &dir, max)
        }
        Command::Events {
            relay,
            kind,
            limit,
            tag,
            search,
            json,
            out,
        } => {
            let _guard = logging::init(&paths.logs(), "info", false)?;
            cli::run_events(&relay, kind, limit, tag, search, json, out.as_deref())
        }
        Command::Still {
            page,
            arg,
            fixture,
            images,
            now,
            width,
            height,
            scale,
            out,
            software,
        } => {
            let store = cli::open_store(&paths)?;
            let theme = get_effective(&store, "ui.theme")?;
            let page = screen::Page::parse(&page, arg.as_deref())
                .with_context(|| format!("unknown page {page:?} or a missing argument"))?;
            let events = match &fixture {
                Some(f) => cli::read_fixture(f)?,
                None => Vec::new(),
            };
            let now = now.unwrap_or_else(|| events.iter().map(|e| e.created_at).max().unwrap_or(0));
            let streams = model::streams_from(&events);
            tracing::info!(
                page = page.name(),
                events = events.len(),
                streams = streams.len(),
                now,
                "still"
            );
            let (gpu, _) = gpu::open(software)?;
            app::write_still(
                gpu,
                app::StillRequest {
                    out: &out,
                    width,
                    height,
                    factor: scale,
                    theme: &theme,
                    page,
                    streams,
                    now,
                    image_dir: images.as_deref(),
                },
            )?;
            println!(
                "wrote {} ({width}x{height} px, scale {scale})",
                out.display()
            );
            Ok(())
        }
        Command::Log { lines } => {
            for l in logging::tail(&paths.logs(), lines)? {
                println!("{l}");
            }
            Ok(())
        }
        Command::Config { action } => {
            let store = cli::open_store(&paths)?;
            cli::run_config(&action, &store, &mut std::io::stdout())
        }
        Command::Run {
            software,
            frames,
            width,
            height,
        } => {
            let size = width.zip(height);
            run_gui(
                &paths,
                GuiArgs {
                    software,
                    frames,
                    size,
                    console: true,
                },
                None,
            )
        }
    }
}

pub struct GuiArgs {
    pub software: bool,
    pub frames: Option<u32>,
    pub size: Option<(u32, u32)>,
    pub console: bool,
}

pub fn run_gui(
    paths: &Paths,
    args: GuiArgs,
    event_loop: Option<winit::event_loop::EventLoop<()>>,
) -> Result<()> {
    let store = cli::open_store(paths)?;
    let values = effective(&store)?;
    let level = values["log.level"].clone();
    let _guard = logging::init(&paths.logs(), &level, args.console)?;
    logging::log_startup(&logging::Startup {
        platform: cli::platform(),
        data: paths.data.clone(),
        config: paths.config.clone(),
        logs: paths.logs(),
        store: paths.store(),
        settings: config::redacted(&values).into_iter().collect(),
    });
    let scale_override = match values["ui.scale"].as_str() {
        "auto" => None,
        v => v.parse::<f32>().ok(),
    };
    window::run(
        window::Options {
            theme: values["ui.theme"].clone(),
            scale_override,
            software: args.software,
            size: args.size,
            frames: args.frames,
        },
        event_loop,
    )
}

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let Some(home) = app.internal_data_path() else {
        return;
    };
    let paths = Paths::under(&home);
    let event_loop = match winit::event_loop::EventLoop::builder()
        .with_android_app(app)
        .build()
    {
        Ok(el) => el,
        Err(_) => return,
    };
    let args = GuiArgs {
        software: false,
        frames: None,
        size: None,
        console: false,
    };
    if let Err(e) = run_gui(&paths, args, Some(event_loop)) {
        tracing::error!("{e:#}");
    }
}
