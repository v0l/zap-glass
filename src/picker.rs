use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use anyhow::Result;

pub type Picking = Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>>> + Send>>;

pub type PickingFile = Pin<Box<dyn Future<Output = Result<Option<PathBuf>>> + Send>>;

pub trait PicturePicker: Send + Sync {
    fn pick(&self) -> Picking;

    fn pick_video(&self) -> PickingFile {
        Box::pin(async { anyhow::bail!("Uploading a video is not supported on phones yet") })
    }
}

pub struct PlatformPicker;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl PicturePicker for PlatformPicker {
    fn pick(&self) -> Picking {
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])
            .pick_file();
        Box::pin(async {
            let Some(file) = dialog.await else {
                return Ok(None);
            };
            Ok(Some(std::fs::read(file.path())?))
        })
    }

    fn pick_video(&self) -> PickingFile {
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter("Videos", &["mp4", "m4v", "mov", "webm", "mkv"])
            .pick_file();
        Box::pin(async { Ok(dialog.await.map(|f| f.path().to_path_buf())) })
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
impl PicturePicker for PlatformPicker {
    fn pick(&self) -> Picking {
        Box::pin(async {
            anyhow::bail!("Uploading a picture is not supported on phones yet");
        })
    }
}
