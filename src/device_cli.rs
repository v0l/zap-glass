use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Subcommand;
use serde_json::json;

use crate::clipboard::ClipboardSink;
use crate::picker::{Kind, PicturePicker};
use crate::{media, video_file};

#[derive(Debug, Subcommand)]
pub enum DeviceCommand {
    #[command(about = "Read a video file or address and take its thumbnail")]
    Video {
        source: String,
        #[arg(long, value_name = "FILE", help = "Write the thumbnail jpeg here")]
        poster: Option<PathBuf>,
    },
    #[command(about = "Put the text on standard input on the clipboard")]
    Copy,
    #[command(about = "Open the platform file picker and print what was chosen")]
    Pick { kind: Kind },
}

fn video(source: &str, poster: Option<&Path>) -> Result<serde_json::Value> {
    let info = video_file::probe(source)?;
    let jpeg = video_file::poster(source)?;
    if let Some(path) = poster {
        std::fs::write(path, &jpeg).with_context(|| path.display().to_string())?;
    }
    Ok(json!({
        "width": info.width,
        "height": info.height,
        "duration_ms": info.duration.map(|d| d.as_millis() as u64),
        "poster_bytes": jpeg.len(),
    }))
}

pub fn run(
    action: &DeviceCommand,
    clipboard: &dyn ClipboardSink,
    picker: &dyn PicturePicker,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<()> {
    let report = match action {
        DeviceCommand::Video { source, poster } => video(source, poster.as_deref())?,
        DeviceCommand::Copy => {
            let mut text = String::new();
            input.read_to_string(&mut text).context("read the text")?;
            clipboard.set(&text)?;
            json!({ "copied_chars": text.chars().count() })
        }
        DeviceCommand::Pick { kind } => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            match kind {
                Kind::Picture => match rt.block_on(picker.pick())? {
                    Some(data) => json!({ "bytes": data.len(), "mime": media::mime_of(&data) }),
                    None => json!({ "cancelled": true }),
                },
                Kind::Video => match rt.block_on(picker.pick_video())? {
                    Some(path) => video(&path.to_string_lossy(), None)?,
                    None => json!({ "cancelled": true }),
                },
            }
        }
    };
    writeln!(out, "{report}")?;
    Ok(())
}
