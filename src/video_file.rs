use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

#[cfg(target_os = "android")]
use crate::android as platform;
#[cfg(target_os = "ios")]
use crate::ios as platform;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use desktop as platform;

const POSTER_QUALITY: u8 = 85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration: Option<Duration>,
}

impl VideoInfo {
    pub fn upright(
        width: u32,
        height: u32,
        rotation: i32,
        duration: Option<Duration>,
    ) -> Result<Self> {
        if width == 0 || height == 0 {
            bail!("that file has no video picture");
        }
        let (width, height) = if rotation.rem_euclid(180) == 90 {
            (height, width)
        } else {
            (width, height)
        };
        Ok(Self {
            width,
            height,
            duration: duration.filter(|d| !d.is_zero()),
        })
    }
}

pub fn poster_time(duration: Duration) -> Duration {
    duration / 10
}

pub fn from_report(raw: &str) -> Result<VideoInfo> {
    let v = crate::bridge::reply(raw)?;
    let number = |name: &str| v.get(name).and_then(serde_json::Value::as_i64);
    let side = |name: &str| {
        number(name)
            .and_then(|n| u32::try_from(n).ok())
            .context("that file has no video picture")
    };
    VideoInfo::upright(
        side("width")?,
        side("height")?,
        number("rotation")
            .and_then(|r| i32::try_from(r).ok())
            .unwrap_or(0),
        number("duration_ms")
            .and_then(|ms| u64::try_from(ms).ok())
            .map(Duration::from_millis),
    )
}

pub fn probe(source: &str) -> Result<VideoInfo> {
    let started = Instant::now();
    let out = platform::probe_video(source);
    let millis = started.elapsed().as_millis() as u64;
    match &out {
        Ok(i) => tracing::info!(
            width = i.width,
            height = i.height,
            duration = ?i.duration,
            millis,
            "video read"
        ),
        Err(e) => tracing::error!(millis, "{e:#}"),
    }
    out
}

pub fn poster(source: &str) -> Result<Vec<u8>> {
    let started = Instant::now();
    let out = platform::video_poster(source, POSTER_QUALITY);
    let millis = started.elapsed().as_millis() as u64;
    match &out {
        Ok(jpeg) => tracing::info!(bytes = jpeg.len(), millis, "thumbnail taken from the video"),
        Err(e) => tracing::error!(millis, "thumbnail: {e:#}"),
    }
    out
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop {
    use std::sync::Arc;

    use anyhow::{Context, Result, anyhow, bail};
    use image::RgbImage;
    use image::codecs::jpeg::JpegEncoder;
    use lumina_video_core::colour::{ColourInfo, Matrix, Range};
    use lumina_video_core::media_backend::default_providers;
    use lumina_video_core::media_decoder::MediaVideoDecoder;
    use lumina_video_core::video::{
        CpuFrame, DecodedFrame, PixelFormat, VideoDecoderBackend, VideoMetadata,
    };
    use yuv::{YuvBiPlanarImage, YuvConversionMode, YuvPlanarImage, YuvRange, YuvStandardMatrix};

    use super::{VideoInfo, poster_time};

    fn open(source: &str) -> Result<MediaVideoDecoder> {
        let providers = default_providers().context("this build cannot read video files")?;
        MediaVideoDecoder::open_with(source, Arc::new(providers), true)
            .map_err(|e| anyhow!("that video cannot be read: {e}"))
    }

    fn info(m: &VideoMetadata) -> Result<VideoInfo> {
        VideoInfo::upright(m.width, m.height, 0, m.duration)
    }

    pub fn probe_video(source: &str) -> Result<VideoInfo> {
        open(source).and_then(|d| info(d.metadata()))
    }

    pub fn video_poster(source: &str, quality: u8) -> Result<Vec<u8>> {
        let mut decoder = open(source)?;
        if let Some(d) = decoder.metadata().duration
            && let Err(e) = decoder.seek(poster_time(d))
        {
            tracing::warn!("poster taken from the start: {e}");
            decoder = open(source)?;
        }
        let frame = decoder
            .decode_next()
            .map_err(|e| anyhow!("that video cannot be decoded: {e}"))?
            .context("that video has no frames")?;
        let DecodedFrame::Cpu(cpu) = frame.frame else {
            bail!("the decoder did not give a frame that can be read");
        };
        let rgb = to_rgb(&cpu, decoder.colour())?;
        let mut out = Vec::new();
        rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))?;
        tracing::info!(
            width = cpu.width,
            height = cpu.height,
            format = ?cpu.format,
            "frame decoded"
        );
        Ok(out)
    }

    fn matrix_of(colour: Option<&ColourInfo>, width: u32, height: u32) -> YuvStandardMatrix {
        match colour.map(|c| c.matrix) {
            Some(Matrix::Bt709) => YuvStandardMatrix::Bt709,
            Some(Matrix::Bt601) => YuvStandardMatrix::Bt601,
            Some(Matrix::Bt2020NonConstant | Matrix::Bt2020Constant) => YuvStandardMatrix::Bt2020,
            _ if width >= 1280 || height > 576 => YuvStandardMatrix::Bt709,
            _ => YuvStandardMatrix::Bt601,
        }
    }

    fn wide(data: &[u8]) -> Vec<u16> {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect()
    }

    fn to_rgb(f: &CpuFrame, colour: Option<ColourInfo>) -> Result<RgbImage> {
        let (width, height) = (f.width, f.height);
        let plane = |i: usize| f.plane(i).context("the frame is missing a plane");
        let range = match colour.as_ref().map(|c| c.range) {
            Some(Range::Full) => YuvRange::Full,
            _ => YuvRange::Limited,
        };
        let matrix = matrix_of(colour.as_ref(), width, height);
        let stride = width * 3;
        let mut rgb = vec![0; stride as usize * height as usize];
        match f.format {
            PixelFormat::Yuv420p => {
                let (y, u, v) = (plane(0)?, plane(1)?, plane(2)?);
                let image = YuvPlanarImage {
                    y_plane: &y.data,
                    y_stride: y.stride as u32,
                    u_plane: &u.data,
                    u_stride: u.stride as u32,
                    v_plane: &v.data,
                    v_stride: v.stride as u32,
                    width,
                    height,
                };
                yuv::yuv420_to_rgb(&image, &mut rgb, stride, range, matrix)?;
            }
            PixelFormat::Nv12 => {
                let (y, uv) = (plane(0)?, plane(1)?);
                let image = YuvBiPlanarImage {
                    y_plane: &y.data,
                    y_stride: y.stride as u32,
                    uv_plane: &uv.data,
                    uv_stride: uv.stride as u32,
                    width,
                    height,
                };
                let mode = YuvConversionMode::Balanced;
                yuv::yuv_nv12_to_rgb(&image, &mut rgb, stride, range, matrix, mode)?;
            }
            PixelFormat::Yuv420p10 => {
                let (y, u, v) = (plane(0)?, plane(1)?, plane(2)?);
                let (yd, ud, vd) = (wide(&y.data), wide(&u.data), wide(&v.data));
                let image = YuvPlanarImage {
                    y_plane: &yd,
                    y_stride: y.stride as u32 / 2,
                    u_plane: &ud,
                    u_stride: u.stride as u32 / 2,
                    v_plane: &vd,
                    v_stride: v.stride as u32 / 2,
                    width,
                    height,
                };
                yuv::i010_to_rgb(&image, &mut rgb, stride, range, matrix)?;
            }
            PixelFormat::P010 => {
                let (y, uv) = (plane(0)?, plane(1)?);
                let (yd, uvd) = (wide(&y.data), wide(&uv.data));
                let image = YuvBiPlanarImage {
                    y_plane: &yd,
                    y_stride: y.stride as u32 / 2,
                    uv_plane: &uvd,
                    uv_stride: uv.stride as u32 / 2,
                    width,
                    height,
                };
                let mode = YuvConversionMode::Balanced;
                yuv::p010_to_rgb(&image, &mut rgb, stride, range, matrix, mode)?;
            }
            PixelFormat::Rgb24 | PixelFormat::Rgba | PixelFormat::Bgra => {
                let p = plane(0)?;
                let step = if f.format == PixelFormat::Rgb24 { 3 } else { 4 };
                let rows = p.data.chunks(p.stride).take(height as usize);
                for (row, out) in rows.zip(rgb.chunks_mut(stride as usize)) {
                    for (px, o) in row.chunks_exact(step).zip(out.as_chunks_mut::<3>().0) {
                        o.copy_from_slice(&px[..3]);
                        if f.format == PixelFormat::Bgra {
                            o.swap(0, 2);
                        }
                    }
                }
            }
        }
        RgbImage::from_raw(width, height, rgb).context("the frame size is wrong")
    }
}
