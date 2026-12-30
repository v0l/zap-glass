use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use nostr::event::{Event, EventBuilder, FinalizeUnsignedEvent, Kind, Tag};

use crate::account;
use crate::browse::{SHORT_KINDS, VIDEO_KINDS};
use crate::event_cache::EventCache;
use crate::lists::{self, ListChange, ListResult};
use crate::media;
use crate::signer::Signer;
use crate::video_file::VideoInfo;

pub const TITLE_MIN_CHARS: usize = 5;
pub const TITLE_MAX_CHARS: usize = 50;
const SHORT_MAX_SECS: f64 = 60.0;
const DURATION_SPREAD_SECS: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Video,
    Thumb,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub mime: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Sending,
    Done(Blob),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upload {
    pub role: Role,
    pub name: String,
    pub server: String,
    pub video: Option<VideoInfo>,
    pub sent: Sent,
}

impl Upload {
    pub fn blob(&self) -> Option<&Blob> {
        match &self.sent {
            Sent::Done(b) => Some(b),
            _ => None,
        }
    }
}

fn done(uploads: &[Upload], role: Role) -> impl Iterator<Item = (&Upload, &Blob)> {
    uploads
        .iter()
        .filter(move |u| u.role == role)
        .filter_map(|u| u.blob().map(|b| (u, b)))
}

fn durations(uploads: &[Upload]) -> Option<(f64, f64)> {
    done(uploads, Role::Video)
        .filter_map(|(u, _)| u.video.and_then(|v| v.duration))
        .map(|d| d.as_secs_f64())
        .fold(None, |held, d| {
            let (low, high) = held.unwrap_or((d, d));
            Some((low.min(d), high.max(d)))
        })
}

pub fn title_problems(title: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars = title.chars().count();
    if chars > TITLE_MAX_CHARS {
        out.push(format!(
            "Your title is very long, please make sure its less than {TITLE_MAX_CHARS} chars."
        ));
    }
    if chars < TITLE_MIN_CHARS {
        out.push("Your title is too short".to_string());
    }
    out
}

pub fn problems(title: &str, uploads: &[Upload]) -> Vec<String> {
    let mut out = title_problems(title);
    if done(uploads, Role::Video).next().is_none() {
        out.push("Please upload at least 1 video".to_string());
    }
    if done(uploads, Role::Thumb).next().is_none() {
        out.push("Please add a thumbnail".to_string());
    }
    match durations(uploads) {
        None => out.push("No duration provided, please try another upload server.".to_string()),
        Some((low, high)) if high - low >= DURATION_SPREAD_SECS => out.push(
            "Video durations vary too much, are you sure each variant is the same video?"
                .to_string(),
        ),
        Some(_) => {}
    }
    out
}

pub fn can_publish(title: &str, uploads: &[Upload]) -> bool {
    problems(title, uploads).is_empty() && uploads.iter().all(|u| u.blob().is_some())
}

fn unique<'a>(items: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

pub fn video_builder(title: &str, summary: &str, uploads: &[Upload]) -> Result<EventBuilder> {
    let short = durations(uploads).is_some_and(|(_, high)| high <= SHORT_MAX_SECS);
    let kind = if short {
        SHORT_KINDS[0]
    } else {
        VIDEO_KINDS[0]
    };
    let mut tags = vec![Tag::parse(["title", title])?];
    let images = unique(done(uploads, Role::Thumb).map(|(_, b)| b.url.as_str()));
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    for (u, blob) in done(uploads, Role::Video) {
        let info = u.video.context("a video was not read")?;
        if sizes.contains(&(info.width, info.height)) {
            continue;
        }
        sizes.push((info.width, info.height));
        let mut imeta = vec![
            "imeta".to_string(),
            format!("url {}", blob.url),
            format!("m {}", blob.mime),
            format!("x {}", blob.sha256),
            format!("size {}", blob.size),
            format!("dim {}x{}", info.width, info.height),
        ];
        if let Some(d) = info.duration {
            imeta.push(format!("duration {}", d.as_secs_f64()));
        }
        imeta.extend(images.iter().map(|i| format!("image {i}")));
        let others = done(uploads, Role::Video)
            .filter(|(o, b)| o.video == u.video && b.url != blob.url)
            .map(|(_, b)| b.url.as_str());
        imeta.extend(unique(others).iter().map(|f| format!("fallback {f}")));
        tags.push(Tag::parse(imeta)?);
    }
    if sizes.is_empty() {
        bail!("Please upload at least 1 video");
    }
    Ok(EventBuilder::new(Kind::Custom(kind), summary).tags(tags))
}

pub async fn sign(signer: &dyn Signer, builder: EventBuilder) -> Result<Event> {
    let public = signer.public_key().await?;
    signer.sign_event(builder.finalize_unsigned(public)).await
}

pub async fn publish_video(
    signer: &dyn Signer,
    relays: &[String],
    title: &str,
    summary: &str,
    uploads: &[Upload],
    wait: Duration,
) -> Result<(Event, usize)> {
    if let Some(problem) = problems(title, uploads).first() {
        bail!("{problem}");
    }
    let event = sign(signer, video_builder(title, summary, uploads)?).await?;
    let sent = crate::chat_net::publish(relays, &event, wait).await?;
    let accepted = sent.iter().filter(|p| p.ok).count();
    if accepted == 0 {
        let why = sent.first().map_or("no relay", |p| p.detail.as_str());
        return Err(anyhow!("no relay accepted the video: {why}"));
    }
    tracing::info!(
        event = %event.id,
        kind = event.kind.as_u16(),
        relays = accepted,
        "video published"
    );
    Ok((event, accepted))
}

fn extension(mime: &str) -> &str {
    mime.rsplit('/').next().unwrap_or(mime)
}

pub async fn send_bytes(
    server: &str,
    data: Vec<u8>,
    signer: Arc<dyn Signer>,
    deadline: Option<Duration>,
) -> Result<Blob> {
    let mime = media::mime_of(&data);
    let blob = media::upload_blob(server, data, mime, signer, deadline).await?;
    Ok(Blob {
        url: blob.url.to_string(),
        sha256: blob.sha256.to_string(),
        size: u64::from(blob.size),
        mime: blob.mime_type.unwrap_or_else(|| mime.to_string()),
    })
}

pub fn read_file(path: &Path, role: Role) -> Result<(String, Vec<u8>)> {
    let data = std::fs::read(path).with_context(|| path.display().to_string())?;
    let mime = media::mime_of(&data);
    let wanted = match role {
        Role::Video => "video/",
        Role::Thumb => "image/",
    };
    if !mime.starts_with(wanted) {
        bail!(
            "that file is not {}",
            extension(wanted.trim_end_matches('/'))
        );
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok((name, data))
}

pub async fn read_servers(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    cache: &EventCache,
    mut each: impl FnMut(Vec<String>),
) -> Result<Vec<String>> {
    let who = signer.public_key().await?;
    let filters = account::newest_of(&who, nostr::event::Kind::BlossomServerList);
    let mut reading = crate::feed::read(relays, filters, wait, cache);
    let mut held = None;
    while let Some(e) = reading.newer().await {
        each(media::server_list(Some(&e)));
        held = Some(e);
    }
    let servers = media::server_list(held.as_ref());
    tracing::info!(
        servers = servers.len(),
        listed = held.is_some(),
        "media server list read"
    );
    Ok(servers)
}

pub async fn first_servers(
    signer: &dyn Signer,
    relays: &[String],
    wait: Duration,
    cache: &EventCache,
) -> Result<Vec<String>> {
    let who = signer.public_key().await?;
    let filters = account::newest_of(&who, nostr::event::Kind::BlossomServerList);
    let held = crate::feed::read(relays, filters, wait, cache).next().await;
    Ok(media::server_list(held.as_ref()))
}

pub async fn change_server(
    signer: &dyn Signer,
    relays: &[String],
    server: &str,
    present: bool,
    wait: Duration,
) -> Result<Vec<String>> {
    let change = ListChange {
        kind: lists::MEDIA_SERVERS,
        target: media::server_url(server)?.to_string(),
        present,
        create_if_missing: present,
        fallback: Vec::new(),
    };
    match lists::publish(signer, relays, wait, &change).await? {
        ListResult::Published { event, .. } => Ok(media::server_list(Some(&event))),
        ListResult::NoList => bail!("that server is not on your list"),
        ListResult::Unreadable => {
            bail!("your server list could not be read, nothing was changed")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostr::event::FinalizeEvent;
    use nostr::key::Keys;

    fn upload(role: Role, url: &str, duration: Option<f64>) -> Upload {
        Upload {
            role,
            name: "a".into(),
            server: "https://a.example/".into(),
            video: (role == Role::Video).then_some(VideoInfo {
                width: 640,
                height: 360,
                duration: duration.map(Duration::from_secs_f64),
            }),
            sent: Sent::Done(Blob {
                url: url.into(),
                sha256: "00".into(),
                size: 5,
                mime: "video/mp4".into(),
            }),
        }
    }

    #[test]
    fn problems_and_publish_follow_the_uploads() {
        assert_eq!(problems("Hello there", &[]).len(), 3);
        let video = upload(Role::Video, "https://a/v.mp4", Some(12.0));
        assert_eq!(
            problems("Hello there", std::slice::from_ref(&video)).len(),
            1
        );
        let mut both = vec![video, upload(Role::Thumb, "https://a/t.jpg", None)];
        assert!(can_publish("Hello there", &both));
        both.push(upload(Role::Video, "https://b/v.mp4", Some(20.0)));
        assert!(problems("Hello there", &both)[0].starts_with("Video durations"));
        both[2].sent = Sent::Sending;
        assert!(!can_publish("Hello there", &both));
    }

    #[test]
    fn the_event_is_a_short_up_to_a_minute_and_lists_every_copy() {
        let thumb = upload(Role::Thumb, "https://a/t.jpg", None);
        for (secs, kind) in [(60.0, 22), (61.0, 21)] {
            let uploads = [
                upload(Role::Video, "https://a/v.mp4", Some(secs)),
                upload(Role::Video, "https://b/v.mp4", Some(secs)),
                thumb.clone(),
            ];
            let event = video_builder("Hello there", "About", &uploads)
                .unwrap()
                .finalize(&Keys::generate())
                .unwrap();
            assert_eq!(event.kind.as_u16(), kind);
            let read = crate::browse::video_from(&crate::fetch::raw(&event)).unwrap();
            assert_eq!(read.title, "Hello there");
            assert_eq!(read.image.as_deref(), Some("https://a/t.jpg"));
            assert_eq!(read.duration, Some(secs as u64));
            let imeta: Vec<_> = event
                .tags
                .iter()
                .filter(|t| t.as_slice()[0] == "imeta")
                .collect();
            assert_eq!(imeta.len(), 1);
            assert!(
                imeta[0]
                    .as_slice()
                    .contains(&"fallback https://b/v.mp4".to_string())
            );
        }
    }

    #[tokio::test]
    async fn a_server_change_keeps_the_rest_of_the_list() {
        let signer = crate::signer::LocalSigner::new(Keys::generate());
        let held = EventBuilder::new(Kind::BlossomServerList, "kept")
            .tags([
                Tag::parse(["server", "https://one.example"]).unwrap(),
                Tag::parse(["other", "x"]).unwrap(),
            ])
            .finalize(&Keys::generate())
            .unwrap();
        let change = |target: &str, present| ListChange {
            kind: lists::MEDIA_SERVERS,
            target: target.to_string(),
            present,
            create_if_missing: present,
            fallback: Vec::new(),
        };
        let built = lists::build(
            &signer,
            Some(&held),
            &change("https://two.example", true),
            1,
        )
        .await
        .unwrap();
        let ListResult::Published { event: added, .. } = built else {
            panic!("not published");
        };
        assert_eq!(
            media::server_list(Some(&added)),
            ["https://one.example", "https://two.example/"]
        );
        assert_eq!(added.content, "kept");
        let built = lists::build(
            &signer,
            Some(&added),
            &change("https://one.example/", false),
            1,
        )
        .await
        .unwrap();
        let ListResult::Published { event: removed, .. } = built else {
            panic!("not published");
        };
        assert_eq!(removed.tags.len(), 2);
    }
}
