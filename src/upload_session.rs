use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Result, bail};

use crate::publish::{self, Blob, Role, Sent, Upload};
use crate::session::Controller;
use crate::signer::Signer;
use crate::upload_page::{UploadState, next_upload_id};
use crate::video_file::{self, VideoInfo};
use crate::wake::Outbox;
use crate::{browse, fetch, media};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadIntent {
    Servers,
    Change { server: String, present: bool },
    Video,
    Thumb,
    Generate { source: String },
    Files,
    Add(Vec<Blob>),
    Publish { title: String, summary: String },
}

#[derive(Debug)]
pub enum UploadNews {
    Servers(Vec<String>),
    Files(Vec<Blob>),
    Started(u64, Upload),
    Finished(u64, Sent),
    Published(String),
    Failed(String),
}

pub type Tagged = (u32, UploadNews);

struct Job {
    signer: Arc<dyn Signer>,
    tx: Outbox<Tagged>,
    draft: u32,
    servers: Vec<String>,
}

impl Job {
    fn tell(&self, news: UploadNews) {
        let _ = self.tx.send((self.draft, news));
    }

    async fn send(
        &self,
        role: Role,
        name: &str,
        video: Option<VideoInfo>,
        data: Vec<u8>,
        deadline: Option<std::time::Duration>,
    ) {
        let sends = self.servers.iter().map(|server| {
            let id = next_upload_id();
            self.tell(UploadNews::Started(
                id,
                Upload {
                    role,
                    name: name.to_string(),
                    server: server.clone(),
                    video,
                    sent: Sent::Sending,
                },
            ));
            let (server, data, signer) = (server.clone(), data.clone(), self.signer.clone());
            let task =
                tokio::spawn(
                    async move { publish::send_bytes(&server, data, signer, deadline).await },
                );
            (id, task)
        });
        for (id, task) in sends.collect::<Vec<_>>() {
            let sent = match task.await {
                Ok(Ok(blob)) => Sent::Done(blob),
                Ok(Err(e)) => Sent::Failed(format!("{e:#}")),
                Err(e) => Sent::Failed(e.to_string()),
            };
            if let Sent::Failed(why) = &sent {
                tracing::error!("upload to a server failed: {why}");
            }
            self.tell(UploadNews::Finished(id, sent));
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work).await?
}

async fn add_video(job: &Job, path: Option<PathBuf>) -> Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let (name, data, info) = blocking(move || {
        let (name, data) = publish::read_file(&path, Role::Video)?;
        let info = video_file::probe(&path.to_string_lossy())?;
        Ok((name, data, info))
    })
    .await?;
    job.send(Role::Video, &name, Some(info), data, None).await;
    Ok(())
}

async fn add_remote(job: &Job, files: Vec<Blob>) -> Result<()> {
    for blob in files {
        let role = if blob.mime.starts_with("image/") {
            Role::Thumb
        } else if blob.mime.starts_with("video/") {
            Role::Video
        } else {
            bail!("that file is not a video or a picture");
        };
        let video = match role {
            Role::Video => {
                let url = blob.url.clone();
                Some(blocking(move || video_file::probe(&url)).await?)
            }
            Role::Thumb => None,
        };
        let parsed = url::Url::parse(&blob.url)?;
        let server = parsed.join("/")?.to_string();
        let name = crate::upload_page::short_name(&blob.url);
        job.tell(UploadNews::Started(
            next_upload_id(),
            Upload {
                role,
                name,
                server,
                video,
                sent: Sent::Done(blob),
            },
        ));
    }
    Ok(())
}

impl Controller {
    pub fn pump_upload(&self, screen: &mut UploadState, me: Option<&str>) {
        if screen.owner.as_deref() != me {
            screen.reset_owner(me.map(str::to_string));
            if me.is_some() {
                screen.intents.push(UploadIntent::Servers);
            }
        }
        for intent in std::mem::take(&mut screen.intents) {
            if me.is_some() {
                self.upload_handle(screen, intent);
            } else {
                tracing::info!("sign in to upload");
            }
        }
        while let Ok((draft, news)) = self.upload_rx.try_recv() {
            screen.receive(draft, news);
        }
    }

    fn upload_handle(&self, screen: &UploadState, intent: UploadIntent) {
        let signer = match self.signer() {
            Ok(s) => Arc::from(s),
            Err(e) => {
                tracing::error!("upload: {e:#}");
                let _ = self
                    .upload_tx
                    .send((screen.draft(), UploadNews::Failed(format!("{e:#}"))));
                return;
            }
        };
        let mut job = Job {
            signer,
            tx: self.upload_tx.clone(),
            draft: screen.draft(),
            servers: screen.server_urls(),
        };
        let uploads = screen.uploads();
        let relays = self.relays.clone();
        let (wait, timeout) = (self.relay_wait, self.timeout);
        let cache = self.cache.clone();
        let picker = self.picker.clone();
        let picking_video = matches!(intent, UploadIntent::Video).then(|| picker.pick_video());
        let picking_picture = matches!(intent, UploadIntent::Thumb).then(|| picker.pick());
        self.rt.spawn(async move {
            let out: Result<()> = async {
                let sends = !matches!(
                    intent,
                    UploadIntent::Servers
                        | UploadIntent::Change { .. }
                        | UploadIntent::Publish { .. }
                );
                if sends && job.servers.is_empty() {
                    job.servers =
                        publish::first_servers(&*job.signer, &relays, wait, &cache).await?;
                    job.tell(UploadNews::Servers(job.servers.clone()));
                }
                match intent {
                    UploadIntent::Servers => {
                        let shown = |list| job.tell(UploadNews::Servers(list));
                        let list =
                            publish::read_servers(&*job.signer, &relays, wait, &cache, shown)
                                .await?;
                        job.tell(UploadNews::Servers(list));
                    }
                    UploadIntent::Change { server, present } => {
                        let list =
                            publish::change_server(&*job.signer, &relays, &server, present, wait)
                                .await?;
                        job.tell(UploadNews::Servers(list));
                    }
                    UploadIntent::Video => {
                        if let Some(picking) = picking_video {
                            add_video(&job, picking.await?).await?;
                        }
                    }
                    UploadIntent::Thumb => {
                        if let Some(picking) = picking_picture
                            && let Some(data) = picking.await?
                        {
                            if !media::mime_of(&data).starts_with("image/") {
                                bail!("that file is not a picture");
                            }
                            job.send(Role::Thumb, "thumbnail", None, data, Some(timeout))
                                .await;
                        }
                    }
                    UploadIntent::Generate { source } => {
                        let data = blocking(move || video_file::poster(&source)).await?;
                        job.send(Role::Thumb, "thumb.jpg", None, data, Some(timeout))
                            .await;
                    }
                    UploadIntent::Files => {
                        let mut files: Vec<Blob> = Vec::new();
                        let mut failed = None;
                        for server in &job.servers {
                            let found =
                                media::list_blobs(server, job.signer.clone(), timeout).await;
                            for b in found.unwrap_or_else(|e| {
                                failed = Some(e);
                                Vec::new()
                            }) {
                                let file = Blob {
                                    url: b.url.to_string(),
                                    sha256: b.sha256.to_string(),
                                    size: u64::from(b.size),
                                    mime: b.mime_type.unwrap_or_default(),
                                };
                                if !files.iter().any(|f| f.sha256 == file.sha256) {
                                    files.push(file);
                                }
                            }
                        }
                        if let Some(e) = failed
                            && files.is_empty()
                        {
                            return Err(e);
                        }
                        job.tell(UploadNews::Files(files));
                    }
                    UploadIntent::Add(files) => add_remote(&job, files).await?,
                    UploadIntent::Publish { title, summary } => {
                        let (event, _) = publish::publish_video(
                            &*job.signer,
                            &relays,
                            &title,
                            &summary,
                            &uploads,
                            wait,
                        )
                        .await?;
                        let key = browse::event_key(&fetch::raw(&event));
                        job.tell(UploadNews::Published(key));
                    }
                }
                Ok(())
            }
            .await;
            if let Err(e) = out {
                tracing::error!("upload: {e:#}");
                job.tell(UploadNews::Failed(format!("{e:#}")));
            }
        });
    }
}
