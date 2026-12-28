use std::future::Future;
use std::pin::Pin;

use anyhow::Result;

pub type Picking = Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>>> + Send>>;

pub trait PicturePicker: Send + Sync {
    fn pick(&self) -> Picking;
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
}

#[cfg(any(target_os = "android", target_os = "ios"))]
impl PicturePicker for PlatformPicker {
    fn pick(&self) -> Picking {
        Box::pin(async {
            anyhow::bail!("Uploading a picture is not supported on phones yet");
        })
    }
}
