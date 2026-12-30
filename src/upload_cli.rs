use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, bail};
use clap::Subcommand;
use serde_json::json;

use crate::media;
use crate::profile_cli::ProfileContext;
use crate::publish::{self, Role, Sent, Upload};
use crate::signer::Signer;
use crate::video_file::{self, VideoInfo};

#[derive(Subcommand, Debug)]
pub enum UploadCommand {
    #[command(about = "Upload a video and thumbnail to your Blossom servers and publish it")]
    Publish {
        video: PathBuf,
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        summary: String,
        #[arg(long, help = "Thumbnail picture, default a frame of the video")]
        thumb: Option<PathBuf>,
        #[arg(long, help = "Upload here, not to the servers on your list")]
        server: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Show, add to or remove from your Blossom server list")]
    Servers {
        #[arg(long, conflicts_with = "remove")]
        add: Option<String>,
        #[arg(long)]
        remove: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "List your files on your Blossom servers")]
    Files {
        #[arg(long)]
        json: bool,
    },
}

async fn held_servers(
    signer: &dyn Signer,
    relays: &[String],
    wait: std::time::Duration,
) -> Result<Vec<String>> {
    let none = crate::event_cache::EventCache::none();
    publish::read_servers(signer, relays, wait, &none, |_| {}).await
}

pub fn run_upload(action: &UploadCommand, ctx: &ProfileContext, out: &mut dyn Write) -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let signer: Arc<dyn Signer> = Arc::from(ctx.auth.signer(ctx.timeout)?);
    match action {
        UploadCommand::Publish {
            video,
            title,
            summary,
            thumb,
            server,
            json,
        } => {
            if let Some(problem) = publish::title_problems(title).first() {
                bail!("{problem}");
            }
            let (video_name, video_data) = publish::read_file(video, Role::Video)?;
            let source = video.to_string_lossy();
            let info = video_file::probe(&source)?;
            let (thumb_name, thumb_data) = match thumb {
                Some(p) => publish::read_file(p, Role::Thumb)?,
                None => ("thumb.jpg".to_string(), video_file::poster(&source)?),
            };
            let servers = if server.is_empty() {
                rt.block_on(held_servers(&*signer, ctx.relays, ctx.wait))?
            } else {
                server.clone()
            };
            if !*json {
                writeln!(
                    out,
                    "video {video_name}: {}x{} {}s, {} bytes\nservers {}",
                    info.width,
                    info.height,
                    info.duration.unwrap_or_default().as_secs_f64(),
                    video_data.len(),
                    servers.join(" ")
                )?;
            }
            let mut uploads = Vec::new();
            for (role, name, data) in [
                (Role::Video, &video_name, &video_data),
                (Role::Thumb, &thumb_name, &thumb_data),
            ] {
                for server in &servers {
                    let deadline = (role == Role::Thumb).then_some(ctx.timeout);
                    let sent = match rt.block_on(publish::send_bytes(
                        server,
                        data.clone(),
                        signer.clone(),
                        deadline,
                    )) {
                        Ok(blob) => {
                            if !*json {
                                writeln!(out, "uploaded {name} to {}", blob.url)?;
                            }
                            Sent::Done(blob)
                        }
                        Err(e) => {
                            if !*json {
                                writeln!(out, "failed {name} to {server}: {e:#}")?;
                            }
                            Sent::Failed(format!("{e:#}"))
                        }
                    };
                    uploads.push(Upload {
                        role,
                        name: name.clone(),
                        server: server.clone(),
                        video: (role == Role::Video).then_some(info),
                        sent,
                    });
                }
            }
            let failed = uploads.iter().filter(|u| u.blob().is_none()).count();
            if failed > 0 {
                bail!(
                    "{failed} of {} uploads failed, nothing published",
                    uploads.len()
                );
            }
            let (event, relays) = rt.block_on(publish::publish_video(
                &*signer, ctx.relays, title, summary, &uploads, ctx.wait,
            ))?;
            if *json {
                let urls: Vec<&str> = uploads
                    .iter()
                    .filter_map(|u| u.blob())
                    .map(|b| b.url.as_str())
                    .collect();
                writeln!(
                    out,
                    "{}",
                    json!({ "video": report(info), "servers": servers, "urls": urls, "relays": relays, "event": event })
                )?;
            } else {
                writeln!(
                    out,
                    "published kind {} {} to {relays} relays",
                    event.kind.as_u16(),
                    event.id.to_hex()
                )?;
            }
        }
        UploadCommand::Servers { add, remove, json } => {
            let servers = match (add, remove) {
                (Some(url), _) => rt.block_on(publish::change_server(
                    &*signer, ctx.relays, url, true, ctx.wait,
                ))?,
                (None, Some(url)) => rt.block_on(publish::change_server(
                    &*signer, ctx.relays, url, false, ctx.wait,
                ))?,
                (None, None) => rt.block_on(held_servers(&*signer, ctx.relays, ctx.wait))?,
            };
            if *json {
                writeln!(out, "{}", json!({ "servers": servers }))?;
            } else {
                for s in servers {
                    writeln!(out, "{s}")?;
                }
            }
        }
        UploadCommand::Files { json } => {
            let servers = rt.block_on(held_servers(&*signer, ctx.relays, ctx.wait))?;
            let mut files = Vec::new();
            for server in &servers {
                files.extend(rt.block_on(media::list_blobs(
                    server,
                    signer.clone(),
                    ctx.timeout,
                ))?);
            }
            if *json {
                writeln!(out, "{}", serde_json::to_string(&files)?)?;
            } else {
                for f in files {
                    let mime = f.mime_type.unwrap_or_default();
                    writeln!(out, "{} {} {mime}", f.url, f.size)?;
                }
            }
        }
    }
    Ok(())
}

fn report(info: VideoInfo) -> serde_json::Value {
    json!({ "width": info.width, "height": info.height, "duration": info.duration.map(|d| d.as_secs_f64()) })
}
