use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::ProjectDirs;

pub const HOME_ENV: &str = "ZAP_GLASS_HOME";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub data: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn resolve(home: Option<&Path>) -> Result<Paths> {
        if let Some(home) = home {
            return Ok(Paths::under(home));
        }
        if let Some(home) = std::env::var_os(HOME_ENV) {
            return Ok(Paths::under(Path::new(&home)));
        }
        let dirs = ProjectDirs::from("stream", "zap", "zap-glass")
            .context("no home directory for this platform")?;
        Ok(Paths {
            data: dirs.data_dir().to_path_buf(),
            config: dirs.config_dir().to_path_buf(),
            cache: dirs.cache_dir().to_path_buf(),
        })
    }

    pub fn under(home: &Path) -> Paths {
        Paths {
            data: home.join("data"),
            config: home.join("config"),
            cache: home.join("cache"),
        }
    }

    pub fn images(&self) -> PathBuf {
        self.cache.join("images")
    }

    pub fn events(&self) -> PathBuf {
        self.cache.join("events.sqlite")
    }

    pub fn logs(&self) -> PathBuf {
        self.data.join("logs")
    }

    pub fn store(&self) -> PathBuf {
        self.data.join("settings.redb")
    }

    pub fn seed_file(&self) -> PathBuf {
        self.config.join("zap-glass.toml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_home_wins_and_splits_data_from_config() {
        let p = Paths::resolve(Some(Path::new("/tmp/zg-home"))).unwrap();
        assert_eq!(p.data, Path::new("/tmp/zg-home/data"));
        assert_eq!(p.config, Path::new("/tmp/zg-home/config"));
        assert_eq!(p.logs(), Path::new("/tmp/zg-home/data/logs"));
        assert_eq!(p.store(), Path::new("/tmp/zg-home/data/settings.redb"));
    }
}
