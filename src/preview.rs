use std::sync::Arc;

use glasswork::render::Gpu;
use glasswork::{Color, Painter, Rect, Renderer};

use crate::lumina::LuminaPlayer;
use crate::play::host_of;
use crate::player_state::{Effect, Event, Sound};

pub fn audio(ambient: bool, sound: Sound) -> Effect {
    Effect::ApplyAudio {
        muted: ambient || sound.muted,
        volume: if ambient { 0 } else { sound.volume },
    }
}

#[derive(Default)]
pub struct Preview {
    url: Option<String>,
    player: Option<LuminaPlayer>,
    opens: usize,
}

pub fn wanted(url: Option<&str>, home: bool, reduced_motion: bool) -> Option<&str> {
    url.filter(|u| home && !reduced_motion && u.to_lowercase().contains(".m3u8"))
}

impl Preview {
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    pub fn opens(&self) -> usize {
        self.opens
    }

    pub fn set_paused(&mut self, paused: bool) {
        if let Some(p) = self.player.as_mut() {
            p.set_paused(paused);
        }
    }

    pub fn follow(
        &mut self,
        url: Option<&str>,
        gpu: &Arc<Gpu>,
        wake: Option<&crate::wake::Wake>,
        ambient: bool,
        sound: Sound,
    ) {
        if self.url.as_deref() != url {
            if let Some(old) = self.url.take() {
                tracing::info!(
                    host = %host_of(&old),
                    reason = "url changed",
                    after = url.map(host_of).as_deref().unwrap_or("none"),
                    opens = self.opens,
                    "hero preview closed"
                );
            }
            self.url = url.map(str::to_string);
            self.player = None;
            let Some(url) = url else {
                return;
            };
            match LuminaPlayer::new(gpu.clone()) {
                Ok(mut p) => {
                    if let Some(w) = wake {
                        p.wake_slot().set(w.clone());
                    }
                    self.opens += 1;
                    tracing::info!(
                        host = %host_of(url),
                        source = %crate::play::redacted_source(url),
                        opens = self.opens,
                        ambient,
                        "preview"
                    );
                    p.set_fill(ambient);
                    p.set_null_audio(ambient);
                    p.apply(vec![audio(ambient, sound)]);
                    p.set_paused(false);
                    p.open(url, None);
                    self.player = Some(p);
                }
                Err(e) => tracing::warn!(reason = %e, "no hero preview"),
            }
            return;
        }
        let host = self.host();
        let events = self.player.as_mut().map(|p| p.tick()).unwrap_or_default();
        for event in events {
            match event {
                Event::Failed(reason) => {
                    tracing::warn!(reason = %reason, %host, "hero preview stopped");
                    self.player = None;
                    return;
                }
                Event::Opened { video: false, .. } => {
                    tracing::info!(%host, reason = "no video", "hero preview stopped");
                    self.player = None;
                    return;
                }
                Event::Opened { video: true, .. } => {
                    tracing::info!(%host, "hero preview opened");
                }
                _ => {}
            }
        }
    }

    fn host(&self) -> String {
        self.url.as_deref().map(host_of).unwrap_or_default()
    }

    pub fn rebind(&mut self) {
        if let Some(old) = self.url.take() {
            tracing::info!(
                host = %host_of(&old),
                reason = "new graphics device",
                opens = self.opens,
                "hero preview closed"
            );
        }
        self.player = None;
    }

    pub fn needs_tick(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.needs_tick())
    }

    pub fn has_picture(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.has_picture())
    }

    pub fn present(&self, renderer: &mut Renderer, area_px: Rect) {
        match &self.player {
            Some(p) if p.has_picture() => {
                p.set_area(area_px);
                renderer.set_video(Some(p.layer()));
            }
            _ => renderer.set_video(None),
        }
    }
}

pub fn round_corners(p: &mut Painter, card_px: Rect, radius_px: f32, page: Color) {
    let outer = Rect::new(
        card_px.x - radius_px,
        card_px.y - radius_px,
        card_px.w + radius_px * 2.0,
        card_px.h + radius_px * 2.0,
    );
    p.push_clip(card_px);
    p.ring(outer, radius_px * 2.0, radius_px, page);
    p.pop_clip();
}
