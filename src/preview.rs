use std::sync::Arc;

use glass_bench::render::Gpu;
use glass_bench::{Color, Painter, Rect, Renderer};

use crate::lumina::LuminaPlayer;
use crate::play::host_of;
use crate::player_state::{Effect, Event};
use crate::site::LAYER_0;

pub const RADIUS_DP: f32 = 16.0;

#[derive(Default)]
pub struct Preview {
    url: Option<String>,
    player: Option<LuminaPlayer>,
}

pub fn wanted(url: Option<&str>, home: bool, reduced_motion: bool) -> Option<&str> {
    url.filter(|u| home && !reduced_motion && u.to_lowercase().contains(".m3u8"))
}

impl Preview {
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    pub fn follow(&mut self, url: Option<&str>, gpu: &Arc<Gpu>, wake: Option<&crate::wake::Wake>) {
        if self.url.as_deref() != url {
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
                    tracing::info!(host = %host_of(url), "hero preview");
                    p.set_fill(true);
                    p.set_null_audio(true);
                    p.apply(vec![Effect::ApplyAudio {
                        muted: true,
                        volume: 0,
                    }]);
                    p.open(url, None);
                    self.player = Some(p);
                }
                Err(e) => tracing::warn!(reason = %e, "no hero preview"),
            }
            return;
        }
        let Some(p) = self.player.as_mut() else {
            return;
        };
        for event in p.tick() {
            match event {
                Event::Failed(reason) => {
                    tracing::warn!(%reason, "hero preview stopped");
                    self.player = None;
                    return;
                }
                Event::Opened { video: false, .. } => {
                    self.player = None;
                    return;
                }
                _ => {}
            }
        }
    }

    pub fn rebind(&mut self) {
        self.url = None;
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

pub fn round_corners(p: &mut Painter, card_px: Rect, radius_px: f32) {
    let outer = Rect::new(
        card_px.x - radius_px,
        card_px.y - radius_px,
        card_px.w + radius_px * 2.0,
        card_px.h + radius_px * 2.0,
    );
    p.push_clip(card_px);
    p.ring(outer, radius_px * 2.0, radius_px, Color::hex(LAYER_0));
    p.pop_clip();
}
