use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use glass_bench::ui::{CachedTexture, TextureCache};
use glass_bench::{Renderer, TextureId};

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

pub struct ImageStore {
    dir: PathBuf,
    cache: TextureCache,
    pending: BTreeMap<u64, ()>,
}

impl ImageStore {
    pub fn new(dir: &Path, r: &Renderer) -> ImageStore {
        let budget = r.gpu.device.limits().max_buffer_size as usize;
        tracing::info!(
            budget_bytes = budget,
            source = "adapter max_buffer_size",
            "texture cache"
        );
        ImageStore {
            dir: dir.to_path_buf(),
            cache: TextureCache::new(budget),
            pending: BTreeMap::new(),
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
        if let Some(t) = self.cache.get(k) {
            return Some(t);
        }
        if self.pending.contains_key(&k) {
            return None;
        }
        let path = self.dir.join(file_name(url));
        let bytes = std::fs::read(&path).ok()?;
        match decode(&bytes, side) {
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
