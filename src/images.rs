use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::arrival::Pictures;

use anyhow::{Context, Result};
use glasswork::ui::{CachedTexture, TextureCache};
use glasswork::{Renderer, TextureId};

pub fn key(url: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn file_name(url: &str) -> String {
    format!("{:016x}.img", key(url))
}

pub struct Decoded {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub fn decode(bytes: &[u8], max_side: u32) -> Result<Decoded> {
    let img = image::load_from_memory(bytes).context("decode image")?;
    let img = if img.width().max(img.height()) > max_side {
        img.thumbnail(max_side, max_side)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(Decoded {
        w: rgba.width(),
        h: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Blur {
    pub size: (u32, u32),
    pub radius: f32,
    pub sigma: f32,
}

impl Blur {
    pub fn spread(&self) -> u32 {
        (2.0 * self.sigma).ceil() as u32
    }
}

pub fn blur(bytes: &[u8], look: Blur) -> Result<Decoded> {
    let (w, h) = (look.size.0.max(1), look.size.1.max(1));
    let cover = image::load_from_memory(bytes)
        .context("decode image")?
        .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let spread = look.spread();
    let mut canvas = image::RgbaImage::new(w + 2 * spread, h + 2 * spread);
    let r = look.radius.min(w.min(h) as f32 / 2.0);
    for (x, y, pixel) in cover.enumerate_pixels() {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (r - px).max(px - (w as f32 - r)).max(0.0);
        let dy = (r - py).max(py - (h as f32 - r)).max(0.0);
        if dx * dx + dy * dy <= r * r {
            canvas.put_pixel(x + spread, y + spread, *pixel);
        }
    }
    let out = image::imageops::fast_blur(&canvas, look.sigma);
    Ok(Decoded {
        w: out.width(),
        h: out.height(),
        rgba: out.into_raw(),
    })
}

pub fn max_image_bytes(max_texture_side: u32) -> u64 {
    max_texture_side as u64 * max_texture_side as u64 * 4
}

pub fn download(url: &str, timeout: Duration, max_bytes: u64) -> Result<Vec<u8>> {
    let started = std::time::Instant::now();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .call()
        .with_context(|| format!("get {url}"))?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(max_bytes)
        .read_to_vec()
        .with_context(|| format!("read {url}"))?;
    tracing::info!(
        url,
        bytes = bytes.len(),
        ms = started.elapsed().as_millis() as u64,
        "image fetch"
    );
    Ok(bytes)
}

pub fn fetch_into(dir: &Path, url: &str, timeout: Duration, max_bytes: u64) -> Result<()> {
    let path = dir.join(file_name(url));
    if path.exists() {
        return Ok(());
    }
    let bytes = download(url, timeout, max_bytes)?;
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).with_context(|| format!("write {}", part.display()))?;
    std::fs::rename(&part, &path).with_context(|| format!("rename to {}", path.display()))
}

#[derive(Default)]
struct Queue {
    wanted: Vec<String>,
    taken: BTreeSet<String>,
    done: BTreeSet<String>,
    failed: BTreeSet<String>,
    closed: bool,
}

struct Fetcher {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    wake: crate::wake::WakeSlot,
}

impl Fetcher {
    fn start(
        dir: PathBuf,
        timeout: Duration,
        max_bytes: u64,
        wake: crate::wake::WakeSlot,
    ) -> Fetcher {
        let shared: Arc<(Mutex<Queue>, Condvar)> = Arc::default();
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::error!(dir = %dir.display(), error = %e, "image cache directory");
        }
        tracing::info!(
            dir = %dir.display(),
            workers,
            source = "available_parallelism",
            max_bytes,
            "image fetcher"
        );
        for _ in 0..workers {
            let shared = shared.clone();
            let dir = dir.clone();
            let wake = wake.clone();
            std::thread::spawn(move || {
                while let Some(url) = next(&shared) {
                    let fetched = fetch_into(&dir, &url, timeout, max_bytes);
                    if let Err(e) = &fetched {
                        tracing::warn!(url, error = %format!("{e:#}"), "image fetch failed");
                    }
                    if let Ok(mut q) = shared.0.lock() {
                        if fetched.is_err() {
                            q.failed.insert(url.clone());
                        }
                        q.done.insert(url);
                    }
                    wake.wake();
                }
            });
        }
        Fetcher { shared, wake }
    }

    fn gave_up(&self, url: &str) -> bool {
        self.shared.0.lock().is_ok_and(|q| q.failed.contains(url))
    }

    fn want(&self, url: &str) {
        let Ok(mut q) = self.shared.0.lock() else {
            return;
        };
        if !q.taken.contains(url) && !q.wanted.iter().any(|u| u == url) {
            q.wanted.push(url.to_string());
            self.shared.1.notify_one();
        }
    }
}

impl Drop for Fetcher {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.0.lock() {
            q.closed = true;
        }
        self.shared.1.notify_all();
    }
}

fn next(shared: &(Mutex<Queue>, Condvar)) -> Option<String> {
    let mut q = shared.0.lock().ok()?;
    loop {
        if q.closed {
            return None;
        }
        if !q.wanted.is_empty() {
            let url = q.wanted.remove(0);
            q.taken.insert(url.clone());
            return Some(url);
        }
        q = shared.1.wait(q).ok()?;
    }
}

pub struct ImageStore {
    dir: PathBuf,
    cache: TextureCache,
    pending: BTreeMap<u64, ()>,
    fetcher: Option<Fetcher>,
    frame: Pictures,
}

impl ImageStore {
    fn empty_cache(r: &Renderer) -> TextureCache {
        let budget = r.gpu.device.limits().max_buffer_size as usize;
        tracing::info!(
            budget_bytes = budget,
            source = "adapter max_buffer_size",
            "texture cache"
        );
        TextureCache::new(budget)
    }

    pub fn rebind(&mut self, r: &Renderer) {
        self.cache = ImageStore::empty_cache(r);
    }

    pub fn new(dir: &Path, r: &Renderer) -> ImageStore {
        ImageStore {
            dir: dir.to_path_buf(),
            cache: ImageStore::empty_cache(r),
            pending: BTreeMap::new(),
            fetcher: None,
            frame: Pictures::default(),
        }
    }

    pub fn fetching(dir: &Path, r: &Renderer, timeout: Duration) -> ImageStore {
        let wake = crate::wake::WakeSlot::new();
        let mut store = ImageStore::new(dir, r);
        let max = max_image_bytes(r.gpu.device.limits().max_texture_dimension_2d);
        store.fetcher = Some(Fetcher::start(dir.to_path_buf(), timeout, max, wake));
        store
    }

    pub fn wake_slot(&self) -> Option<crate::wake::WakeSlot> {
        self.fetcher.as_ref().map(|f| f.wake.clone())
    }

    pub fn frame_pictures(&self) -> Pictures {
        self.frame
    }

    pub fn begin_frame(&mut self) {
        self.frame = Pictures::default();
        if let Some(f) = &self.fetcher
            && let Ok(mut q) = f.shared.0.lock()
        {
            q.wanted.clear();
            q.done.clear();
        }
    }

    pub fn budget(&self) -> usize {
        self.cache.budget()
    }

    pub fn bytes(&self) -> usize {
        self.cache.bytes()
    }

    pub fn texture(&mut self, r: &mut Renderer, url: &str) -> Option<CachedTexture> {
        let side = r.gpu.device.limits().max_texture_dimension_2d;
        self.texture_within(r, url, side)
    }

    pub fn texture_within(
        &mut self,
        r: &mut Renderer,
        url: &str,
        wanted_side: u32,
    ) -> Option<CachedTexture> {
        let device_side = r.gpu.device.limits().max_texture_dimension_2d;
        let side = wanted_side.clamp(1, device_side);
        let k = key(url) ^ (side as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.cached(r, url, k, |bytes| decode(bytes, side))
    }

    pub fn blurred(&mut self, r: &mut Renderer, url: &str, look: Blur) -> Option<CachedTexture> {
        let k = key(&format!("{look:?} {url}"));
        self.cached(r, url, k, |bytes| blur(bytes, look))
    }

    fn cached(
        &mut self,
        r: &mut Renderer,
        url: &str,
        k: u64,
        make: impl FnOnce(&[u8]) -> Result<Decoded>,
    ) -> Option<CachedTexture> {
        if let Some(t) = self.cache.get(k) {
            return Some(t);
        }
        if self.pending.contains_key(&k) {
            return None;
        }
        let path = self.dir.join(file_name(url));
        let started = Instant::now();
        let Ok(bytes) = std::fs::read(&path) else {
            if let Some(f) = &self.fetcher {
                if !f.gave_up(url) {
                    self.frame.missing += 1;
                }
                f.want(url);
            }
            return None;
        };
        let made = make(&bytes);
        self.frame.decoded += 1;
        self.frame.decode_ms += started.elapsed().as_secs_f32() * 1000.0;
        match made {
            Ok(d) => self.cache.insert(r, k, d.w, d.h, &d.rgba),
            Err(e) => {
                tracing::warn!(url, error = %e, "image decode failed");
                self.pending.insert(k, ());
                None
            }
        }
    }

    pub fn id(&self, t: CachedTexture) -> TextureId {
        t.id
    }
}
