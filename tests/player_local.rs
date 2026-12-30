#![cfg(target_os = "linux")]

mod common;

use common::{need, need_file};

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use zap_glass::lumina::LuminaPlayer;
use zap_glass::player_state::{Phase, PlayerState, Sound};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";

fn need_player_tools() {
    need_file(SOFTWARE_ICD, "a software Vulkan driver");
    need("ffmpeg");
    lumina_video_core::decode_open::force_software(true);
}

fn make_hls(dir: &Path, video: bool) {
    make_playlist(dir, video, true);
}

fn make_playlist(dir: &Path, video: bool, live: bool) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-loglevel", "error", "-y"]);
    if video {
        cmd.args(["-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25"]);
    }
    cmd.args(["-f", "lavfi", "-i", "sine"]);
    if video {
        cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "50",
            "-sc_threshold",
            "0",
        ]);
    } else {
        cmd.arg("-vn");
    }
    cmd.args([
        "-t",
        "14",
        "-c:a",
        "aac",
        "-f",
        "hls",
        "-hls_time",
        "2",
        "-hls_list_size",
        "0",
    ]);
    if live {
        cmd.args(["-hls_flags", "omit_endlist"]);
    }
    cmd.arg(dir.join("live.m3u8"));
    assert!(cmd.status().unwrap().success());
}

struct Server {
    port: u16,
    stall: Arc<AtomicBool>,
    segments: Arc<AtomicUsize>,
}

fn serve(dir: PathBuf, stall_after_segments: usize) -> Server {
    serve_with(dir, stall_after_segments, true)
}

fn serve_with(dir: PathBuf, stall_after_segments: usize, ranges: bool) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stall = Arc::new(AtomicBool::new(false));
    let segments = Arc::new(AtomicUsize::new(0));
    let (s, n) = (stall.clone(), segments.clone());
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { continue };
            let (dir, s, n) = (dir.clone(), s.clone(), n.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 2048];
                let got = c.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..got]).to_string();
                let path = head
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/');
                let path = path.split('?').next().unwrap_or("").to_string();
                if s.load(Ordering::SeqCst) {
                    let _ = write!(
                        c,
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    return;
                }
                if (path.ends_with(".ts") || path.ends_with(".aac") || path.ends_with(".m4s"))
                    && n.fetch_add(1, Ordering::SeqCst) >= stall_after_segments
                {
                    s.store(true, Ordering::SeqCst);
                    let _ = write!(
                        c,
                        "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    return;
                }
                match std::fs::read(dir.join(&path)) {
                    Ok(body) => {
                        let ct = if path.ends_with(".m3u8") {
                            "application/vnd.apple.mpegurl"
                        } else {
                            "video/mp2t"
                        };
                        let from = ranges
                            .then(|| {
                                head.to_lowercase()
                                    .split("range: bytes=")
                                    .nth(1)
                                    .and_then(|r| r.split('-').next()?.parse::<usize>().ok())
                            })
                            .flatten()
                            .filter(|_| path.ends_with(".mp4"))
                            .map(|f| f.min(body.len()));
                        let status = match from {
                            Some(f) => format!(
                                "206 Partial Content\r\nContent-Range: bytes {f}-{}/{}",
                                body.len() - 1,
                                body.len()
                            ),
                            None if ranges => "200 OK\r\nAccept-Ranges: bytes".to_string(),
                            None => "200 OK".to_string(),
                        };
                        let body = &body[from.unwrap_or(0)..];
                        let _ = write!(
                            c,
                            "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = c.write_all(body);
                    }
                    Err(_) => {
                        let _ = write!(
                            c,
                            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                    }
                }
            });
        }
    });
    Server {
        port,
        stall,
        segments,
    }
}

fn player() -> LuminaPlayer {
    let gpu = Arc::new(glasswork::Gpu::software().unwrap());
    let mut p = LuminaPlayer::new(gpu).unwrap();
    p.set_null_audio(true);
    p
}

fn drive(
    p: &mut LuminaPlayer,
    s: &mut PlayerState,
    secs: u64,
    until: impl Fn(&PlayerState) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end && !until(s) {
        for e in p.tick() {
            eprintln!("event {e:?} phase {:?}", s.phase);
            let fx = s.apply(e);
            p.apply(fx);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_paused_picture_survives_a_new_graphics_device() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    make_hls(dir.path(), true);
    let srv = serve(dir.path().to_path_buf(), usize::MAX);
    let mut p = player();
    let mut s = PlayerState::default();
    p.open(&format!("http://127.0.0.1:{}/live.m3u8", srv.port), None);
    let fx = s.apply(zap_glass::player_state::Event::Open);
    p.apply(fx);
    drive(&mut p, &mut s, 20, |s| s.frames > 0);
    assert!(p.has_picture(), "never played: {:?}", s.phase);
    p.set_paused(true);
    p.rebind(Arc::new(glasswork::Gpu::software().unwrap()))
        .unwrap();
    assert!(p.has_picture());
}

fn pump_until(
    w: &mut zap_glass::stream_page::Watch,
    p: &mut LuminaPlayer,
    secs: u64,
    done: impl Fn(&PlayerState) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end && !done(&w.state) {
        zap_glass::deck::pump(w, p);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_dead_file_falls_back_to_the_next_then_seeks_and_loops() {
    dead_file_then_seek_and_loop(true);
}

#[test]
fn a_dead_file_falls_back_to_the_next_then_seeks_and_loops_without_range() {
    dead_file_then_seek_and_loop(false);
}

fn dead_file_then_seek_and_loop(ranges: bool) {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    let made = std::process::Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=180x320:rate=30")
        .args(["-t", "3", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .args(["-g", "15", "-movflags", "+faststart"])
        .arg(dir.path().join("clip.mp4"))
        .status()
        .unwrap();
    assert!(made.success());
    let srv = serve_with(dir.path().to_path_buf(), usize::MAX, ranges);
    let at = |name: &str| format!("http://127.0.0.1:{}/{name}", srv.port);
    let mut p = player();
    p.set_looped(true);
    let mut w = zap_glass::stream_page::Watch::new("clip");
    w.urls = vec![at("gone.mp4"), at("clip.mp4")];
    zap_glass::deck::start(&mut w, &mut p);
    pump_until(&mut w, &mut p, 30, |s| s.frames > 5 && s.total.is_some());
    assert_eq!((w.source, &w.state.phase), (1, &Phase::Playing));
    let near_end = Duration::from_millis(2500);
    let fx = w
        .state
        .apply(zap_glass::player_state::Event::Seek(near_end));
    p.apply(fx);
    pump_until(&mut w, &mut p, 1, |_| false);
    let before = w.state.frames;
    pump_until(&mut w, &mut p, 20, |s| {
        s.frames > before + 20 && s.at < Duration::from_secs(2)
    });
    assert!(w.state.frames > before + 20, "{:?}", w.state);
    assert!(w.state.at < Duration::from_secs(2), "{:?}", w.state.at);
    assert_ne!(w.state.phase, Phase::Ended);

    let mut gone = zap_glass::stream_page::Watch::new("gone");
    gone.urls = vec![at("gone.mp4"), at("gone2.mp4")];
    zap_glass::deck::start(&mut gone, &mut p);
    let failed = |s: &PlayerState| matches!(s.phase, Phase::Failed { .. });
    pump_until(&mut gone, &mut p, 30, failed);
    assert!(failed(&gone.state), "{:?}", gone.state.phase);
}

#[test]
fn a_profile_clip_plays_in_the_shared_preview_player() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    let made = std::process::Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=320x180:rate=25")
        .args(["-t", "3", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .args(["-g", "25", "-movflags", "+faststart"])
        .arg(dir.path().join("clip.mp4"))
        .status()
        .unwrap();
    assert!(made.success());
    let srv = serve(dir.path().to_path_buf(), usize::MAX);
    let url = format!("http://127.0.0.1:{}/clip.mp4", srv.port);
    let (gpu, _) = zap_glass::gpu::open(true).unwrap();
    let mut preview = zap_glass::preview::Preview::default();
    preview.follow(Some(&url), &gpu, None, false, Sound::default());
    assert_eq!(preview.opens(), 1);
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end && !preview.has_picture() {
        preview.follow(Some(&url), &gpu, None, false, Sound::default());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(preview.has_picture(), "the clip never showed a picture");
    preview.set_paused(true);
    preview.follow(None, &gpu, None, false, Sound::default());
    assert!(!preview.has_picture());
}

#[test]
fn a_finished_recording_stays_ended() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    make_playlist(dir.path(), true, false);
    let srv = serve(dir.path().to_path_buf(), usize::MAX);
    let mut p = player();
    let mut s = PlayerState::default();
    p.open(&format!("http://127.0.0.1:{}/live.m3u8", srv.port), None);
    let fx = s.apply(zap_glass::player_state::Event::Open);
    p.apply(fx);
    drive(&mut p, &mut s, 60, |s| s.phase == Phase::Ended);
    assert_eq!(s.phase, Phase::Ended);
    drive(&mut p, &mut s, 12, |_| false);
    assert_eq!((s.reopens, &s.phase), (0, &Phase::Ended));
}

#[test]
fn a_player_that_wants_sound_leaves_another_players_null_audio_alone() {
    need_player_tools();
    player().open("http://127.0.0.1:9/a.m3u8", None);
    let gpu = Arc::new(glasswork::Gpu::software().unwrap());
    LuminaPlayer::new(gpu)
        .unwrap()
        .open("http://127.0.0.1:9/b.m3u8", None);
    assert!(lumina_video_core::audio_output::null_output());
}

#[test]
fn a_source_with_no_video_track_is_the_audio_only_state() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    make_hls(dir.path(), false);
    let srv = serve(dir.path().to_path_buf(), usize::MAX);
    let mut p = player();
    let mut s = PlayerState::default();
    p.open(&format!("http://127.0.0.1:{}/live.m3u8", srv.port), None);
    let fx = s.apply(zap_glass::player_state::Event::Open);
    p.apply(fx);
    drive(&mut p, &mut s, 30, |s| {
        s.audio_only() && s.phase == Phase::Playing
    });
    assert!(!s.video, "{:?}", s.phase);
    assert!(s.audio_only(), "{:?}", s.phase);
    assert_eq!(s.status_line(), "Playing audio only");
}

#[test]
fn a_source_that_stops_serving_segments_stalls_then_retry_reopens() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    make_hls(dir.path(), true);
    let srv = serve(dir.path().to_path_buf(), 2);
    let mut p = player();
    let mut s = PlayerState::default();
    p.open(&format!("http://127.0.0.1:{}/live.m3u8", srv.port), None);
    let fx = s.apply(zap_glass::player_state::Event::Open);
    p.apply(fx);
    drive(&mut p, &mut s, 20, |s| s.frames > 0);
    assert!(s.frames > 0, "never played: {:?}", s.phase);
    drive(&mut p, &mut s, 60, |s| {
        s.reopens > 0 || matches!(s.phase, Phase::Failed { .. } | Phase::Ended)
    });
    assert!(srv.stall.load(Ordering::SeqCst), "the server never stalled");
    assert!(
        s.reopens > 0 || matches!(s.phase, Phase::Failed { .. } | Phase::Ended),
        "no reopen or end after a stall, phase {:?}",
        s.phase
    );
    drive(&mut p, &mut s, 60, |s| {
        matches!(s.phase, Phase::Failed { .. } | Phase::Ended)
    });
    assert!(
        matches!(s.phase, Phase::Failed { .. } | Phase::Ended),
        "never reached a terminal state: {:?}",
        s.phase
    );
    assert!(!s.status_line().contains('?'), "query string leaked");
    let before = srv.segments.load(Ordering::SeqCst);
    assert!(before >= 2);
    let reopens = s.reopens;
    let fx = s.apply(zap_glass::player_state::Event::Retry);
    assert_eq!(s.phase, Phase::Opening);
    assert_eq!(s.reopens, reopens + 1);
    assert_eq!(fx.len(), 1);
    p.apply(fx);
    drive(&mut p, &mut s, 30, |s| s.phase != Phase::Opening);
    assert!(
        srv.segments.load(Ordering::SeqCst) > before || matches!(s.phase, Phase::Failed { .. }),
        "retry did not reach the source"
    );
}

#[test]
fn a_quality_change_on_a_paused_stream_asks_for_frames_and_draws() {
    need_player_tools();
    let dir = tempfile::tempdir().unwrap();
    make_hls(dir.path(), true);
    let srv = serve(dir.path().to_path_buf(), usize::MAX);
    let mut p = player();
    let mut s = PlayerState::default();
    p.open(&format!("http://127.0.0.1:{}/live.m3u8", srv.port), None);
    let fx = s.apply(zap_glass::player_state::Event::Open);
    p.apply(fx);
    drive(&mut p, &mut s, 20, |s| s.frames > 0);
    assert!(
        s.frames > 0 && p.has_picture(),
        "never played: {:?}",
        s.phase
    );
    let pause = s.apply(zap_glass::player_state::Event::Pause);
    p.apply(pause);
    p.set_paused(true);
    assert_eq!(s.phase, Phase::Paused);
    let until = Instant::now() + Duration::from_secs(10);
    while p.needs_tick() && Instant::now() < until {
        for e in p.tick() {
            let fx = s.apply(e);
            p.apply(fx);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !p.needs_tick(),
        "a paused picture with nothing happening should rest"
    );
    let before = s.frames;
    let fx = s.apply(zap_glass::player_state::Event::Ladder(vec![
        zap_glass::player_state::Quality {
            index: 0,
            height: Some(180),
            bitrate: 400_000,
        },
    ]));
    p.apply(fx);
    let fx = s.apply(zap_glass::player_state::Event::SelectQuality(Some(0)));
    assert!(
        matches!(
            fx.as_slice(),
            [zap_glass::player_state::Effect::SetQuality(Some(0))]
        ),
        "{fx:?}"
    );
    p.apply(fx);
    assert!(
        p.needs_tick(),
        "a quality change on a paused stream must ask the window for frames"
    );
    drive(&mut p, &mut s, 30, |s| s.frames > before);
    assert!(s.frames > before, "the new frame never arrived");
    assert!(p.has_picture());
}
