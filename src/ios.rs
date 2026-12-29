use std::time::Duration;

use anyhow::{Context as _, Result, anyhow};
use futures::channel::oneshot;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_av_foundation::{
    AVAsset, AVAssetImageGenerator, AVAssetTrack, AVMediaTypeVideo, AVURLAsset,
};
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_foundation::{NSString, NSURL};
use objc2_ui_kit::{UIImage, UIPasteboard};
use robius_file_picker::{FileDialog, MediaKind, MediaRepresentation, PickedFile};

use crate::picker::{Kind, PickingFile};
use crate::video_file::{self, VideoInfo};

const TIMESCALE: i32 = 600;

#[allow(unsafe_code)]
pub fn set_clipboard(text: &str) -> Result<()> {
    autoreleasepool(|_| unsafe {
        UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(text)));
    });
    Ok(())
}

pub fn choose_file(kind: Kind) -> PickingFile {
    let (send, receive) = oneshot::channel();
    let media = match kind {
        Kind::Picture => MediaKind::Image,
        Kind::Video => MediaKind::Video,
    };
    let shown = FileDialog::new()
        .set_media_representation(MediaRepresentation::Compatible)
        .pick_media(media, move |picked| {
            if send.send(picked).is_err() {
                tracing::warn!("nothing was waiting for the picked file");
            }
        });
    Box::pin(async move {
        shown.map_err(|e| anyhow!("picker: {e}"))?;
        let picked = receive
            .await
            .context("the picker closed without an answer")?
            .map_err(|e| anyhow!("picker: {e}"))?;
        picked.map(|f| keep(f, kind)).transpose()
    })
}

fn keep(file: PickedFile, kind: Kind) -> Result<std::path::PathBuf> {
    let local = file
        .into_local_file()
        .map_err(|e| anyhow!("the picked file cannot be read: {e}"))?;
    crate::picker::keep(local.path(), &std::env::temp_dir(), kind)
}

#[allow(unsafe_code)]
fn asset(source: &str) -> Result<Retained<AVURLAsset>> {
    let text = NSString::from_str(source);
    let url = if source.starts_with("https://") || source.starts_with("http://") {
        NSURL::URLWithString(&text).context("bad video address")?
    } else {
        NSURL::fileURLWithPath(&text)
    };
    Ok(unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) })
}

fn seconds(time: CMTime) -> Option<Duration> {
    if !time.flags.contains(CMTimeFlags::Valid) || time.timescale <= 0 {
        return None;
    }
    Duration::try_from_secs_f64(time.value as f64 / f64::from(time.timescale)).ok()
}

#[allow(deprecated, unsafe_code)]
fn video_track(asset: &AVAsset) -> Result<Retained<AVAssetTrack>> {
    let media = unsafe { AVMediaTypeVideo }.context("AVFoundation has no video media type")?;
    unsafe { asset.tracksWithMediaType(media) }
        .firstObject()
        .context("that file has no video picture")
}

#[allow(deprecated, unsafe_code)]
pub fn probe_video(source: &str) -> Result<VideoInfo> {
    autoreleasepool(|_| {
        let asset = asset(source)?;
        let track = video_track(&asset).context("that video cannot be read")?;
        let (size, turn, duration) = unsafe {
            (
                track.naturalSize(),
                track.preferredTransform(),
                asset.duration(),
            )
        };
        let rotation = turn.b.atan2(turn.a).to_degrees().round() as i32;
        VideoInfo::upright(
            size.width.abs().round() as u32,
            size.height.abs().round() as u32,
            rotation,
            seconds(duration),
        )
    })
}

#[allow(deprecated, unsafe_code)]
pub fn video_poster(source: &str, quality: u8) -> Result<Vec<u8>> {
    autoreleasepool(|_| {
        let asset = asset(source)?;
        video_track(&asset).context("that video cannot be read")?;
        let at = seconds(unsafe { asset.duration() })
            .map(video_file::poster_time)
            .unwrap_or_default();
        let generator =
            unsafe { AVAssetImageGenerator::initWithAsset(AVAssetImageGenerator::alloc(), &asset) };
        let frame = unsafe {
            generator.setAppliesPreferredTrackTransform(true);
            generator.copyCGImageAtTime_actualTime_error(
                CMTime::with_seconds(at.as_secs_f64(), TIMESCALE),
                std::ptr::null_mut(),
            )
        }
        .map_err(|e| anyhow!("that video cannot be decoded: {e}"))?;
        let image = UIImage::imageWithCGImage(&frame);
        let jpeg = image
            .jpeg_representation(f64::from(quality) / 100.0)
            .context("the thumbnail was not written")?;
        Ok(jpeg.to_vec())
    })
}
