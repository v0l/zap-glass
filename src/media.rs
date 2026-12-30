use std::future::Future;
use std::io::Cursor;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use nostr::event::{AsyncSignEvent, Event, UnsignedEvent};
use nostr::key::{AsyncGetPublicKey, PublicKey};
use nostr_blossom::bud02::BlobDescriptor;
use nostr_blossom::client::BlossomClient;
use url::Url;

use crate::signer::Signer;

pub const DEFAULT_SERVER: &str = "https://nostr.download/";
pub const PICTURE_MAX_SIDE: u32 = 512;
const JPEG_QUALITY: u8 = 85;

pub fn server_list(list: Option<&Event>) -> Vec<String> {
    let mut servers: Vec<String> = list
        .into_iter()
        .flat_map(|e| e.tags.iter())
        .map(|t| t.as_slice())
        .filter(|t| t.first().map(String::as_str) == Some("server"))
        .filter_map(|t| t.get(1).filter(|u| server_url(u).is_ok()).cloned())
        .collect();
    if servers.is_empty() {
        servers.push(DEFAULT_SERVER.to_string());
    }
    servers
}

pub fn first_server(list: Option<&Event>) -> String {
    server_list(list).swap_remove(0)
}

pub fn mime_of(data: &[u8]) -> &'static str {
    infer::get(data).map_or("application/octet-stream", |t| t.mime_type())
}

#[derive(Debug)]
pub struct Picture {
    pub data: Vec<u8>,
    pub mime: &'static str,
}

pub fn prepare_picture(data: Vec<u8>) -> Result<Picture> {
    let format = image::guess_format(&data).context("that file is not a picture")?;
    let original = Picture {
        mime: format.to_mime_type(),
        data,
    };
    match shrink(&original.data, format) {
        Ok(Some(data)) => Ok(Picture {
            data,
            mime: original.mime,
        }),
        Ok(None) => Ok(original),
        Err(e) => {
            tracing::warn!(error = %e, mime = original.mime, "picture uploaded as it is");
            Ok(original)
        }
    }
}

fn shrink(data: &[u8], format: ImageFormat) -> Result<Option<Vec<u8>>> {
    let mut decoder = ImageReader::with_format(Cursor::new(data), format).into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > PICTURE_MAX_SIDE {
        picture = picture.resize(
            PICTURE_MAX_SIDE,
            PICTURE_MAX_SIDE,
            image::imageops::FilterType::Lanczos3,
        );
    } else if orientation == image::metadata::Orientation::NoTransforms {
        return Ok(None);
    }
    let mut out = Cursor::new(Vec::new());
    if format == ImageFormat::Jpeg {
        picture
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))?;
    } else {
        picture.write_to(&mut out, format)?;
    }
    Ok(Some(out.into_inner()))
}

#[derive(Debug)]
struct SignFailed(String);

impl std::fmt::Display for SignFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SignFailed {}

#[derive(Clone)]
struct BlossomSigner(Arc<dyn Signer>);

impl std::fmt::Debug for BlossomSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BlossomSigner")
    }
}

type Signing<'a, T> = Pin<Box<dyn Future<Output = Result<T, SignFailed>> + Send + 'a>>;

impl AsyncGetPublicKey for BlossomSigner {
    type Error = SignFailed;

    fn get_public_key_async(&self) -> Signing<'_, PublicKey> {
        Box::pin(async move {
            self.0
                .public_key()
                .await
                .map_err(|e| SignFailed(format!("{e:#}")))
        })
    }
}

impl AsyncSignEvent for BlossomSigner {
    type Error = SignFailed;

    fn sign_event_async(&self, unsigned: UnsignedEvent) -> Signing<'_, Event> {
        Box::pin(async move {
            self.0
                .sign_event(unsigned)
                .await
                .map_err(|e| SignFailed(format!("{e:#}")))
        })
    }
}

pub fn server_url(server: &str) -> Result<Url> {
    let mut url = Url::parse(server).with_context(|| format!("media server {server}"))?;
    if !matches!(url.scheme(), "https" | "http") {
        bail!("media server {server} is not a web address");
    }
    if !url.path().ends_with('/') {
        url.set_path(&format!("{}/", url.path()));
    }
    Ok(url)
}

pub async fn upload(
    server: &str,
    picture: Picture,
    signer: Arc<dyn Signer>,
    timeout: Duration,
) -> Result<String> {
    let blob = upload_blob(server, picture.data, picture.mime, signer, Some(timeout)).await?;
    Ok(blob.url.to_string())
}

pub async fn upload_blob(
    server: &str,
    data: Vec<u8>,
    mime: &str,
    signer: Arc<dyn Signer>,
    deadline: Option<Duration>,
) -> Result<BlobDescriptor> {
    let url = server_url(server)?;
    let host = url.host_str().unwrap_or_default().to_string();
    let bytes = data.len();
    let started = Instant::now();
    tracing::info!(host, bytes, mime, "upload started");
    let signer = BlossomSigner(signer);
    let client = BlossomClient::new(url);
    let send = client.upload_blob(data, Some(mime.to_string()), None, Some(&signer));
    let sent = match deadline {
        Some(d) => tokio::time::timeout(d, send).await,
        None => Ok(send.await),
    };
    let millis = started.elapsed().as_millis() as u64;
    let out = match sent {
        Ok(Ok(blob)) => Ok(blob),
        Ok(Err(e)) => Err(anyhow!("upload to {host}: {e}")),
        Err(_) => Err(anyhow!("upload to {host} timed out")),
    };
    match &out {
        Ok(_) => tracing::info!(host, bytes, millis, "upload done"),
        Err(e) => tracing::error!(host, bytes, millis, "{e:#}"),
    }
    out
}

pub async fn list_blobs(
    server: &str,
    signer: Arc<dyn Signer>,
    deadline: Duration,
) -> Result<Vec<BlobDescriptor>> {
    let url = server_url(server)?;
    let host = url.host_str().unwrap_or_default().to_string();
    let who = signer.public_key().await?;
    let signer = BlossomSigner(signer);
    let client = BlossomClient::new(url.join("list/")?);
    let list = client.list_blobs(&who, None, None, None, Some(&signer));
    let out = match tokio::time::timeout(deadline, list).await {
        Ok(Ok(blobs)) => Ok(blobs),
        Ok(Err(e)) => Err(anyhow!("list {host}: {e}")),
        Err(_) => Err(anyhow!("list {host} timed out")),
    };
    match &out {
        Ok(b) => tracing::info!(host, blobs = b.len(), "files listed"),
        Err(e) => tracing::warn!(host, "{e:#}"),
    }
    out
}

pub async fn upload_picture(
    signer: Arc<dyn Signer>,
    relays: &[String],
    cache: &crate::event_cache::EventCache,
    server: Option<&str>,
    data: Vec<u8>,
    wait: Duration,
    timeout: Duration,
) -> Result<String> {
    let picture = prepare_picture(data)?;
    let server = match server {
        Some(s) => s.to_string(),
        None => {
            let who = signer.public_key().await?;
            let filters = crate::account::newest_of(&who, nostr::event::Kind::BlossomServerList);
            let list = crate::feed::read(relays, filters, wait, cache).next().await;
            first_server(list.as_ref())
        }
    };
    upload(&server, picture, signer, timeout).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};

    use crate::signer::LocalSigner;
    use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
    use nostr::key::Keys;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height)
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn large_picture_is_shrunk_to_fit_and_small_one_is_untouched() {
        let big = prepare_picture(png(2048, 1024)).unwrap();
        let read = image::load_from_memory(&big.data).unwrap();
        assert_eq!((read.width(), read.height()), (512, 256));
        assert_eq!(big.mime, "image/png");

        let small = png(100, 50);
        assert_eq!(prepare_picture(small.clone()).unwrap().data, small);
    }

    #[test]
    fn a_file_that_is_not_a_picture_is_refused() {
        assert!(prepare_picture(b"hello".to_vec()).is_err());
    }

    #[test]
    fn upload_goes_to_the_first_listed_server() {
        let list = EventBuilder::new(Kind::BlossomServerList, "")
            .tags([
                Tag::parse(["server", "https://one.example"]).unwrap(),
                Tag::parse(["server", "https://two.example"]).unwrap(),
            ])
            .finalize(&Keys::generate())
            .unwrap();
        assert_eq!(first_server(Some(&list)), "https://one.example");
        assert_eq!(first_server(None), DEFAULT_SERVER);
        assert_eq!(
            server_url("https://a.example/media").unwrap().as_str(),
            "https://a.example/media/"
        );
    }

    fn serve_once(status: &'static str, body: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            write!(
                reader.get_mut(),
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            head
        });
        (url, seen)
    }

    fn send(server: &str) -> Result<String> {
        crate::tls::init_crypto();
        let signer: Arc<dyn Signer> = Arc::new(LocalSigner::new(Keys::generate()));
        tokio::runtime::Runtime::new().unwrap().block_on(upload(
            server,
            prepare_picture(png(8, 8)).unwrap(),
            signer,
            Duration::from_secs(10),
        ))
    }

    #[test]
    fn upload_is_a_signed_put_that_answers_with_the_blob_url() {
        let hash = "a".repeat(64);
        let body = format!(
            r#"{{"url":"https://cdn.example/{hash}.png","sha256":"{hash}","size":1,"type":"image/png","uploaded":1}}"#
        );
        let (server, seen) = serve_once("200 OK", body);
        assert_eq!(
            send(&server).unwrap(),
            format!("https://cdn.example/{hash}.png")
        );
        let head = seen.join().unwrap();
        assert!(head.starts_with("PUT /upload "), "{head}");
        assert!(head.to_lowercase().contains("authorization: nostr "));
    }

    #[test]
    fn refused_upload_is_an_error() {
        let (server, seen) = serve_once("401 Unauthorized", String::new());
        let error = send(&server).unwrap_err().to_string();
        assert!(error.contains("401"), "{error}");
        seen.join().unwrap();
    }
}
