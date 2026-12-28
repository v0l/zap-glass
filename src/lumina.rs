#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
use crate::player_state::Quality;
use crate::player_state::{Effect, Event};

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod desktop {
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use glass_bench::Rect;
    use glass_bench::render::{Gpu, SCENE_FORMAT, VideoLayer};
    use lumina_video_core::audio_output::set_null_output;
    use lumina_video_core::capabilities::{note_opened, software_decoder_caps};
    use lumina_video_core::frame_queue::{AudioThread, VideoTimeline};
    use lumina_video_core::gpu_video::{ColorParams, VideoRenderer, VideoTexture};
    use lumina_video_core::hls_open::live_target_duration_secs;
    use lumina_video_core::media_backend::REQUEST_DEADLINE;
    use lumina_video_core::media_info::{AspectMode, Variant, fetch_variants, place_video};
    use lumina_video_core::packet_player::stall_bound;
    use lumina_video_core::player::CorePlayer;
    use lumina_video_core::video::VideoState;

    use super::{Effect, Event, Quality};
    use crate::play::host_of;

    struct Shared {
        renderer: VideoRenderer,
        texture: Option<VideoTexture>,
        area: Rect,
        fill: bool,
    }

    pub struct Layer {
        gpu: Arc<Gpu>,
        shared: Arc<Mutex<Shared>>,
    }

    impl VideoLayer for Layer {
        fn active(&self) -> bool {
            self.shared.lock().is_ok_and(|s| s.texture.is_some())
        }

        fn draw(&self, pass: &mut wgpu::RenderPass<'_>, width: f32, height: f32) {
            let Ok(s) = self.shared.lock() else { return };
            let Some(tex) = s.texture.as_ref() else {
                return;
            };
            if s.area.w < 1.0 || s.area.h < 1.0 {
                return;
            }
            let (w, h) = tex.dimensions();
            let mode = if s.fill {
                AspectMode::Fill
            } else {
                AspectMode::Fit
            };
            let (rect, crop) = place_video(w, h, 1.0, s.area.w, s.area.h, mode);
            s.renderer.set_color_params(
                &self.gpu.queue,
                ColorParams {
                    bt601: h < 720,
                    crop,
                    ..ColorParams::default()
                },
            );
            pass.set_viewport(
                s.area.x + rect.x,
                s.area.y + rect.y,
                rect.width,
                rect.height,
                0.0,
                1.0,
            );
            s.renderer.draw(pass, tex);
            pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
        }
    }

    pub struct Layers(pub Vec<Arc<dyn VideoLayer + Send + Sync>>);

    impl VideoLayer for Layers {
        fn active(&self) -> bool {
            self.0.iter().any(|l| l.active())
        }

        fn draw(&self, pass: &mut wgpu::RenderPass<'_>, width: f32, height: f32) {
            for layer in self.0.iter().filter(|l| l.active()) {
                layer.draw(pass, width, height);
            }
        }
    }

    pub fn decodes() -> Vec<&'static str> {
        crate::sources::CODECS
            .into_iter()
            .filter(|c| software_decoder_caps(c).is_some())
            .collect()
    }

    struct Probe {
        variants: Vec<Variant>,
        target_duration: Option<f64>,
    }

    pub struct LuminaPlayer {
        gpu: Arc<Gpu>,
        shared: Arc<Mutex<Shared>>,
        core: Option<CorePlayer>,
        audio: Option<AudioThread>,
        url: String,
        host: String,
        opening: bool,
        video: bool,
        paused: bool,
        ended: bool,
        started: Instant,
        last_progress: Instant,
        bound: Option<Duration>,
        underruns: u64,
        reported_path: bool,
        probe: Option<Receiver<Probe>>,
        wake: crate::wake::WakeSlot,
        variants: Vec<Variant>,
        muted: bool,
        volume: u32,
        null_audio: bool,
        looped: bool,
        seeking: Option<Instant>,
        rewound: bool,
        frames: u64,
    }

    fn quality_of(v: &Variant) -> Quality {
        Quality {
            index: v.index,
            height: v.height,
            bitrate: v.bitrate,
        }
    }

    impl LuminaPlayer {
        pub fn new(gpu: Arc<Gpu>) -> Result<Self, String> {
            note_opened(&gpu.adapter, &gpu.device, &gpu.queue);
            let renderer =
                VideoRenderer::new(&gpu.device, SCENE_FORMAT).map_err(|e| e.to_string())?;
            Ok(LuminaPlayer {
                gpu,
                shared: Arc::new(Mutex::new(Shared {
                    renderer,
                    texture: None,
                    area: Rect::new(0.0, 0.0, 0.0, 0.0),
                    fill: false,
                })),
                core: None,
                audio: None,
                url: String::new(),
                host: String::new(),
                opening: false,
                video: true,
                paused: false,
                ended: false,
                started: Instant::now(),
                last_progress: Instant::now(),
                bound: None,
                underruns: 0,
                reported_path: false,
                probe: None,
                wake: crate::wake::WakeSlot::new(),
                variants: Vec::new(),
                muted: false,
                volume: 100,
                null_audio: std::env::var_os("ZAP_GLASS_NULL_AUDIO").is_some(),
                looped: false,
                seeking: None,
                rewound: false,
                frames: 0,
            })
        }

        pub fn rebind(&mut self, gpu: Arc<Gpu>) -> Result<(), String> {
            note_opened(&gpu.adapter, &gpu.device, &gpu.queue);
            let renderer =
                VideoRenderer::new(&gpu.device, SCENE_FORMAT).map_err(|e| e.to_string())?;
            let frame = self.core.as_mut().and_then(|c| c.poll_frame());
            let texture = frame.and_then(|f| {
                renderer
                    .import_frame(&gpu.device, &gpu.queue, &f.frame, None)
                    .inspect_err(
                        |e| tracing::error!(host = %self.host, reason = %e, "frame import failed"),
                    )
                    .ok()
            });
            let mut s = self.shared.lock().map_err(|e| e.to_string())?;
            s.renderer = renderer;
            s.texture = texture;
            self.gpu = gpu;
            Ok(())
        }

        pub fn set_null_audio(&mut self, on: bool) {
            self.null_audio = on;
        }

        pub fn layer(&self) -> Arc<dyn VideoLayer + Send + Sync> {
            Arc::new(Layer {
                gpu: self.gpu.clone(),
                shared: self.shared.clone(),
            })
        }

        pub fn set_area(&self, area: Rect) {
            if let Ok(mut s) = self.shared.lock() {
                s.area = area;
            }
        }

        pub fn set_fill(&self, fill: bool) {
            if let Ok(mut s) = self.shared.lock() {
                s.fill = fill;
            }
        }

        pub fn has_picture(&self) -> bool {
            self.shared.lock().is_ok_and(|s| s.texture.is_some())
        }

        pub fn longest_side(&self) -> u32 {
            self.gpu.device.limits().max_texture_dimension_2d
        }

        pub fn seeking(&self) -> bool {
            self.seeking.is_some()
        }

        pub fn set_looped(&mut self, on: bool) {
            self.looped = on;
        }

        fn seek(&mut self, to: Duration) {
            let Some(core) = self.core.as_mut() else {
                return;
            };
            core.seek(to);
            if !self.paused {
                core.play();
            }
            self.ended = false;
            self.seeking = Some(Instant::now());
            self.rewound = false;
            self.last_progress = Instant::now();
        }

        pub fn close(&mut self) {
            let core = self.core.take();
            let audio = self.audio.take();
            if core.is_some() || audio.is_some() {
                tracing::info!(host = %self.host, frames = self.frames, "player closed");
                std::thread::spawn(move || {
                    if let Some(mut c) = core {
                        c.stop_and_join_threads();
                    }
                    if let Some(mut a) = audio {
                        a.stop_and_join();
                    }
                });
            }
            if let Ok(mut s) = self.shared.lock() {
                s.texture = None;
            }
            self.opening = false;
        }

        pub fn open(&mut self, url: &str, variant_height: Option<u32>) {
            self.close();
            self.url = url.to_string();
            self.host = host_of(url);
            tracing::info!(host = %self.host, variant_height = ?variant_height, "stream open");
            set_null_output(self.null_audio);
            let mut core = CorePlayer::new(url.to_string());
            core.set_variant_height(variant_height);
            core.init_decoder();
            self.core = Some(core);
            self.opening = true;
            self.seeking = None;
            self.frames = 0;
            self.video = true;
            self.paused = false;
            self.ended = false;
            self.started = Instant::now();
            self.last_progress = Instant::now();
            self.bound = None;
            self.underruns = 0;
            self.reported_path = false;
            let (tx, rx) = channel();
            let probe_url = url.to_string();
            let wake = self.wake.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Probe {
                    variants: fetch_variants(&probe_url),
                    target_duration: live_target_duration_secs(&probe_url),
                });
                wake.wake();
            });
            self.probe = Some(rx);
        }

        fn ladder(&self) -> Vec<Quality> {
            self.variants.iter().map(quality_of).collect()
        }

        fn height_of(&self, index: u32) -> Option<u32> {
            self.variants
                .iter()
                .find(|v| v.index == index)
                .and_then(|v| v.height)
        }

        pub fn wake_slot(&self) -> crate::wake::WakeSlot {
            self.wake.clone()
        }

        pub fn apply(&mut self, fx: Vec<Effect>) {
            for f in fx {
                match f {
                    Effect::OpenSource => {}
                    Effect::Seek(to) => {
                        tracing::info!(host = %self.host, to_s = to.as_secs_f64(), "seek");
                        self.seek(to);
                    }
                    Effect::SetSpeed(speed) => {
                        if let Some(c) = self.core.as_mut() {
                            c.set_speed(speed);
                        }
                    }
                    Effect::Reopen { reason } => {
                        tracing::warn!(host = %self.host, %reason, "stream reopen");
                        let url = self.url.clone();
                        self.open(&url, None);
                    }
                    Effect::SetQuality(q) => {
                        let height = q.and_then(|i| self.height_of(i));
                        tracing::info!(host = %self.host, variant_height = ?height, "variant chosen");
                        let url = self.url.clone();
                        self.open(&url, height);
                    }
                    Effect::ApplyAudio { muted, volume } => {
                        self.muted = muted;
                        self.volume = volume;
                        if let Some(c) = self.core.as_mut() {
                            c.set_volume(volume);
                            c.set_muted(muted);
                        }
                        if let Some(a) = &self.audio {
                            a.handle().set_volume(volume);
                            a.handle().set_muted(muted);
                        }
                    }
                }
            }
        }

        pub fn set_paused(&mut self, paused: bool) {
            self.paused = paused;
            if let Some(c) = self.core.as_mut() {
                if paused {
                    c.pause();
                } else {
                    c.play();
                }
            }
            if let Some(a) = &self.audio {
                if paused {
                    a.pause();
                } else {
                    a.play();
                }
            }
            if !paused {
                self.last_progress = Instant::now();
            }
        }

        pub fn needs_tick(&self) -> bool {
            self.opening
                || self.probe.is_some()
                || self.seeking.is_some()
                || (self.core.is_some() && self.frames == 0)
                || (!self.paused && (self.core.is_some() || self.audio.is_some()))
        }

        fn start_audio_only(&mut self) -> bool {
            let Some(thread) = AudioThread::on_timeline(
                &self.url,
                VideoTimeline {
                    start_time: None,
                    origin: None,
                },
                None,
                Default::default(),
                None,
                lumina_video_core::audio_buffer::AudioBufferPolicy::from_environment(),
            ) else {
                return false;
            };
            thread.handle().set_volume(self.volume);
            thread.handle().set_muted(self.muted);
            thread.play();
            self.audio = Some(thread);
            true
        }

        pub fn tick(&mut self) -> Vec<Event> {
            let mut out = Vec::new();
            if let Some(rx) = &self.probe
                && let Ok(p) = rx.try_recv()
            {
                self.bound = stall_bound(p.target_duration);
                self.variants = p.variants;
                self.probe = None;
                tracing::info!(
                    host = %self.host,
                    variants = self.variants.len(),
                    stall_bound_s = ?self.bound.map(|b| b.as_secs_f64()),
                    "playlist read"
                );
                out.push(Event::Ladder(self.ladder()));
            }
            if self.opening {
                self.finish_open(&mut out);
                return out;
            }
            if self.audio.is_some() {
                self.tick_audio(&mut out);
                return out;
            }
            self.tick_video(&mut out);
            out
        }

        fn finish_open(&mut self, out: &mut Vec<Event>) {
            let Some(core) = self.core.as_mut() else {
                self.opening = false;
                return;
            };
            if !core.check_init_complete() {
                if self.started.elapsed() >= REQUEST_DEADLINE {
                    let reason = format!(
                        "stream did not open within {} s",
                        REQUEST_DEADLINE.as_secs()
                    );
                    tracing::error!(host = %self.host, %reason, "stream open failed");
                    self.close();
                    out.push(Event::Failed(reason));
                }
                return;
            }
            self.opening = false;
            if let VideoState::Error(e) = core.state().clone() {
                let no_video = e.to_string().contains("No video stream");
                if no_video && self.start_audio_only() {
                    self.core = None;
                    self.video = false;
                    tracing::info!(host = %self.host, "no video stream, audio only");
                    out.push(Event::Opened {
                        video: false,
                        qualities: Vec::new(),
                    });
                    return;
                }
                tracing::error!(host = %self.host, reason = %e, "stream open failed");
                out.push(Event::Failed(crate::play::strip_query(&e.to_string())));
                return;
            }
            if !core.attach_audio() {
                tracing::info!(host = %self.host, "no audio track");
            }
            core.set_volume(self.volume);
            core.set_muted(self.muted);
            if !self.paused {
                core.play();
            }
            let path = core.decode_path();
            tracing::info!(
                host = %self.host,
                ms = self.started.elapsed().as_millis() as u64,
                decoder = ?path.as_ref().map(|p| &p.path),
                reason = ?path.as_ref().map(|p| &p.reason),
                size = ?core.dimensions(),
                fps = ?core.frame_rate(),
                "stream opened"
            );
            self.last_progress = Instant::now();
            out.push(Event::Opened {
                video: true,
                qualities: self.ladder(),
            });
        }

        fn tick_audio(&mut self, out: &mut Vec<Event>) {
            let Some(a) = &self.audio else { return };
            let status = a.handle().status();
            if let Some(e) = status.error {
                out.push(Event::Failed(crate::play::strip_query(&e)));
                return;
            }
            if status.codec.is_some() {
                self.last_progress = Instant::now();
                out.push(Event::Frame);
            }
            if status.ended || a.exited() {
                out.push(Event::EndOfStream);
            }
        }

        fn tick_video(&mut self, out: &mut Vec<Event>) {
            let Some(core) = self.core.as_mut() else {
                return;
            };
            let frame = core.poll_new_frame();
            core.sync_metadata_from_decode_thread();
            if let Some(frame) = frame {
                let reuse = self.shared.lock().ok().and_then(|mut s| s.texture.take());
                let imported = {
                    let Ok(s) = self.shared.lock() else { return };
                    s.renderer
                        .import_frame(&self.gpu.device, &self.gpu.queue, &frame.frame, reuse)
                };
                match imported {
                    Ok(t) => {
                        if !self.reported_path {
                            self.reported_path = true;
                            tracing::info!(
                                host = %self.host,
                                zero_copy = t.is_zero_copy(),
                                size = ?t.dimensions(),
                                format = ?t.format(),
                                "first frame imported"
                            );
                        }
                        if let Ok(mut s) = self.shared.lock() {
                            s.texture = Some(t);
                        }
                        self.last_progress = Instant::now();
                        self.seeking = None;
                        self.frames += 1;
                        out.push(Event::Frame);
                    }
                    Err(e) => {
                        tracing::error!(host = %self.host, reason = %e, "frame import failed");
                        out.push(Event::Failed(format!("frame import: {e}")));
                        return;
                    }
                }
            }
            if self.seeking.is_none() {
                out.push(Event::Position {
                    at: core.position(),
                    total: core.duration().filter(|d| !d.is_zero()),
                });
            }
            let underruns = core.sync_metrics_snapshot().underrun_count;
            let finishing = core.is_eos();
            if finishing {
                self.underruns = underruns;
            } else if underruns > self.underruns {
                self.underruns = underruns;
                tracing::warn!(host = %self.host, underruns, "underrun");
                out.push(Event::Underrun);
            }
            if let VideoState::Error(e) = core.state() {
                out.push(Event::Failed(crate::play::strip_query(&e.to_string())));
                return;
            }
            self.rewound |= !core.is_eos();
            let rewinding = !self.rewound
                && self
                    .seeking
                    .is_some_and(|since| since.elapsed() < REQUEST_DEADLINE);
            if core.is_eos() && core.is_queue_empty() && !self.ended && !rewinding {
                if self.looped && (self.seeking.is_none() || self.rewound) {
                    tracing::info!(host = %self.host, frames = self.frames, "loop");
                    self.seek(Duration::ZERO);
                    return;
                }
                self.seeking = None;
                self.ended = true;
                tracing::info!(host = %self.host, "end of stream");
                out.push(Event::EndOfStream);
                return;
            }
            if !self.paused
                && !self.ended
                && let Some(bound) = self.bound
            {
                let waited = self.last_progress.elapsed();
                if waited > bound {
                    tracing::warn!(
                        host = %self.host,
                        waited_s = waited.as_secs_f64(),
                        bound_s = bound.as_secs_f64(),
                        "stall"
                    );
                    self.last_progress = Instant::now();
                    out.push(Event::Stalled { waited, bound });
                }
            }
        }
    }

    impl Drop for LuminaPlayer {
        fn drop(&mut self) {
            self.close();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_open_that_never_finishes_fails_at_the_request_deadline() {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/live.m3u8", server.local_addr().unwrap());
            let (gpu, _) = crate::gpu::open(true).unwrap();
            let mut player = LuminaPlayer::new(gpu).unwrap();
            player.set_null_audio(true);
            player.open(&url, None);
            assert!(player.tick().is_empty());
            assert!(player.needs_tick());

            player.started -= REQUEST_DEADLINE;
            let events = player.tick();

            assert!(
                events.iter().any(|e| matches!(e, Event::Failed(_))),
                "{events:?}"
            );
            assert!(player.core.is_none());
            assert!(!player.opening);
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub use desktop::{Layers, LuminaPlayer, decodes};

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub struct Layers(pub Vec<std::sync::Arc<dyn glass_bench::render::VideoLayer + Send + Sync>>);

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
impl glass_bench::render::VideoLayer for Layers {
    fn draw(&self, _pass: &mut wgpu::RenderPass<'_>, _width: f32, _height: f32) {}
    fn active(&self) -> bool {
        false
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn decodes() -> Vec<&'static str> {
    crate::sources::CODECS.to_vec()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub struct LuminaPlayer;

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
impl LuminaPlayer {
    pub fn new(_gpu: std::sync::Arc<glass_bench::render::Gpu>) -> Result<Self, String> {
        Err("this build has no lumina-video player yet".to_string())
    }
    pub fn layer(&self) -> std::sync::Arc<dyn glass_bench::render::VideoLayer + Send + Sync> {
        unreachable!()
    }
    pub fn set_area(&self, _area: glass_bench::Rect) {}
    pub fn set_fill(&self, _fill: bool) {}
    pub fn seeking(&self) -> bool {
        false
    }
    pub fn set_looped(&mut self, _on: bool) {}
    pub fn longest_side(&self) -> u32 {
        0
    }
    pub fn set_null_audio(&mut self, _on: bool) {}
    pub fn has_picture(&self) -> bool {
        false
    }
    pub fn rebind(&mut self, _gpu: std::sync::Arc<glass_bench::render::Gpu>) -> Result<(), String> {
        Ok(())
    }
    pub fn close(&mut self) {}
    pub fn open(&mut self, _url: &str, _variant_height: Option<u32>) {}
    pub fn apply(&mut self, _fx: Vec<Effect>) {}
    pub fn set_paused(&mut self, _paused: bool) {}
    pub fn wake_slot(&self) -> crate::wake::WakeSlot {
        crate::wake::WakeSlot::new()
    }
    pub fn needs_tick(&self) -> bool {
        false
    }
    pub fn tick(&mut self) -> Vec<Event> {
        Vec::new()
    }
}
