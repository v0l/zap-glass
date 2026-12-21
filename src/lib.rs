pub mod app;
pub mod cli;
pub mod config;
pub mod gpu;
pub mod logging;
pub mod paths;
pub mod screen;
pub mod window;

use anyhow::Result;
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
        Command::Still {
            width,
            height,
            scale,
            out,
            software,
        } => {
            let store = cli::open_store(&paths)?;
            let theme = get_effective(&store, "ui.theme")?;
            let (gpu, _) = gpu::open(software)?;
            app::write_still(gpu, &out, width, height, scale, &theme)?;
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
            let store = cli::open_store(&paths)?;
            let values = effective(&store)?;
            let level = values["log.level"].clone();
            let _guard = logging::init(&paths.logs(), &level, true)?;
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
            let size = width.zip(height);
            window::run(window::Options {
                theme: values["ui.theme"].clone(),
                scale_override,
                software,
                size,
                frames,
            })
        }
    }
}
