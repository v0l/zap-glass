use std::future::Future;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Instant;

use anyhow::{Context, Result};

#[cfg(target_os = "android")]
use crate::android as platform;
#[cfg(target_os = "ios")]
use crate::ios as platform;

pub type Picking = Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>>> + Send>>;

pub type PickingFile = Pin<Box<dyn Future<Output = Result<Option<PathBuf>>> + Send>>;

pub trait PicturePicker: Send + Sync {
    fn pick(&self) -> Picking;

    fn pick_video(&self) -> PickingFile;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Kind {
    Picture,
    Video,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Picture => "picture",
            Kind::Video => "video",
        }
    }
}

pub struct PlatformPicker;

fn choose(kind: Kind) -> PickingFile {
    tracing::info!(kind = kind.name(), "picker opened");
    let started = Instant::now();
    let chosen = platform::choose_file(kind);
    Box::pin(async move {
        let out = chosen.await;
        let millis = started.elapsed().as_millis() as u64;
        match &out {
            Ok(path) => tracing::info!(
                kind = kind.name(),
                chosen = path.is_some(),
                millis,
                "picker closed"
            ),
            Err(e) => tracing::error!(kind = kind.name(), millis, "picker: {e:#}"),
        }
        out
    })
}

impl PicturePicker for PlatformPicker {
    fn pick(&self) -> Picking {
        let chosen = choose(Kind::Picture);
        Box::pin(async {
            let Some(path) = chosen.await? else {
                return Ok(None);
            };
            let data = std::fs::read(&path).context("read the picked picture")?;
            tracing::info!(bytes = data.len(), "picture read");
            Ok(Some(data))
        })
    }

    fn pick_video(&self) -> PickingFile {
        choose(Kind::Video)
    }
}

pub fn fresh_dir(base: &Path, kind: Kind) -> Result<PathBuf> {
    let dir = base.join("picked").join(kind.name());
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            return Err(e).context("clear the last picked file");
        }
        _ => {}
    }
    std::fs::create_dir_all(&dir).context("make the folder for the picked file")?;
    Ok(dir)
}

pub fn keep(picked: &Path, base: &Path, kind: Kind) -> Result<PathBuf> {
    let name = picked.file_name().context("the picked file has no name")?;
    let kept = fresh_dir(base, kind)?.join(name);
    std::fs::copy(picked, &kept).context("keep the picked file")?;
    Ok(kept)
}

pub fn from_report(raw: &str) -> Result<Option<PathBuf>> {
    let v = crate::bridge::reply(raw)?;
    if v.get("cancelled").is_some() {
        return Ok(None);
    }
    let path = v
        .get("path")
        .and_then(|p| p.as_str())
        .context("the picker gave no file")?;
    Ok(Some(PathBuf::from(path)))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod platform {
    use super::{Kind, PickingFile};

    pub fn choose_file(kind: Kind) -> PickingFile {
        let (name, extensions): (_, &[&str]) = match kind {
            Kind::Picture => ("Pictures", &["png", "jpg", "jpeg", "webp"]),
            Kind::Video => ("Videos", &["mp4", "m4v", "mov", "webm", "mkv"]),
        };
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter(name, extensions)
            .pick_file();
        Box::pin(async { Ok(dialog.await.map(|f| f.path().to_path_buf())) })
    }
}
