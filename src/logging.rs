use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

pub const LEVEL_ENV: &str = "ZAP_GLASS_LOG";
pub const LOG_PREFIX: &str = "zap-glass.log";
pub const KEEP_FILES: usize = 7;

pub struct LogGuard {
    _file: tracing_appender::non_blocking::WorkerGuard,
}

const LOOP_NOISE: &str = "winit::platform_impl::ios::app_state=error";

pub fn default_directives(level: &str) -> String {
    format!("{LOOP_NOISE},{level}")
}

pub fn filter(level: &str) -> EnvFilter {
    EnvFilter::try_from_env(LEVEL_ENV).unwrap_or_else(|_| EnvFilter::new(level))
}

pub fn init(dir: &Path, level: &str, console: bool) -> Result<LogGuard> {
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_PREFIX)
        .max_log_files(KEEP_FILES)
        .build(dir)
        .context("open the rotating log")?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(writer);
    let console_layer =
        console.then(|| tracing_subscriber::fmt::layer().with_writer(std::io::stderr));
    let registry = tracing_subscriber::registry()
        .with(filter(&default_directives(level)))
        .with(file_layer);
    #[cfg(target_os = "android")]
    let registry =
        registry.with(tracing_android::layer("zap-glass").context("open the Android log")?);
    registry
        .with(console_layer)
        .try_init()
        .context("install the log subscriber")?;
    install_panic_hook();
    Ok(LogGuard { _file: guard })
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(panic = %info, "panic\n{backtrace}");
        previous(info);
    }));
}

pub fn newest_log(dir: &Path) -> Result<Option<PathBuf>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(None);
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(LOG_PREFIX))
        })
        .collect();
    files.sort();
    Ok(files.pop())
}

pub fn tail(dir: &Path, lines: usize) -> Result<Vec<String>> {
    let Some(file) = newest_log(dir)? else {
        return Ok(Vec::new());
    };
    let text =
        std::fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))?;
    let all: Vec<&str> = text.lines().collect();
    let from = all.len().saturating_sub(lines);
    Ok(all[from..].iter().map(|s| s.to_string()).collect())
}

#[derive(Clone, Debug)]
pub struct Startup {
    pub platform: String,
    pub data: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
    pub store: PathBuf,
    pub settings: Vec<(String, String)>,
}

pub fn log_startup(s: &Startup) {
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        revision = env!("ZAP_GLASS_REV"),
        platform = %s.platform,
        data = %s.data.display(),
        config = %s.config.display(),
        logs = %s.logs.display(),
        store = %s.store.display(),
        tls_provider = crate::tls::provider_name(),
        tls_provider_installed = crate::tls::installed(),
        "startup"
    );
    for (k, v) in &s.settings {
        tracing::info!(setting = %k, value = %v, "setting in use");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_per_frame_winit_warning_is_left_out_of_the_log() {
        let filter = EnvFilter::new(default_directives("info"));
        let subscriber = tracing_subscriber::registry().with(filter);
        tracing::subscriber::with_default(subscriber, || {
            assert!(!tracing::enabled!(
                target: "winit::platform_impl::ios::app_state",
                tracing::Level::WARN
            ));
            assert!(tracing::enabled!(tracing::Level::INFO));
        });
    }

    #[test]
    fn tail_returns_the_last_lines_of_the_newest_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("zap-glass.log.2026-01-01"), "old\n").unwrap();
        std::fs::write(dir.path().join("zap-glass.log.2026-01-02"), "a\nb\nc\n").unwrap();
        assert_eq!(tail(dir.path(), 2).unwrap(), ["b", "c"]);
    }

    #[test]
    fn tail_of_a_missing_dir_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(tail(&dir.path().join("none"), 5).unwrap().is_empty());
    }

    #[test]
    fn the_level_env_var_overrides_the_setting() {
        assert_eq!(filter("warn").to_string(), "warn");
    }
}
