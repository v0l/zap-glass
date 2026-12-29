use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quality {
    pub index: u32,
    pub height: Option<u32>,
    pub bitrate: u64,
}

impl Quality {
    pub fn label(&self) -> String {
        match self.height {
            Some(h) => format!("{h}p"),
            None => format!("{} kbps", self.bitrate / 1000),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Opening,
    Buffering { reason: String },
    Playing,
    Paused,
    Ended,
    Failed { reason: String },
}

impl Phase {
    pub fn name(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Opening => "opening",
            Phase::Buffering { .. } => "buffering",
            Phase::Playing => "playing",
            Phase::Paused => "paused",
            Phase::Ended => "ended",
            Phase::Failed { .. } => "failed",
        }
    }

    pub fn samples() -> Vec<Phase> {
        vec![
            Phase::Idle,
            Phase::Opening,
            Phase::Buffering {
                reason: "the network is not keeping up".to_string(),
            },
            Phase::Playing,
            Phase::Paused,
            Phase::Ended,
            Phase::Failed {
                reason: "open: 404".to_string(),
            },
        ]
    }
}

pub const PHASE_NAMES: [&str; 7] = [
    "idle",
    "opening",
    "buffering",
    "playing",
    "paused",
    "ended",
    "failed",
];

pub use lumina_video_core::media_info::{MAX_SPEED, MIN_SPEED};

const SPEED_STEPS_PER_UNIT: f32 = 20.0;
pub const SPEED_STEP: f32 = 1.0 / SPEED_STEPS_PER_UNIT;
const SPEED_PRESETS: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];

pub fn speed_presets() -> impl Iterator<Item = f32> {
    SPEED_PRESETS
        .into_iter()
        .filter(|s| (MIN_SPEED..=MAX_SPEED).contains(s))
}

pub fn snap_speed(speed: f32) -> f32 {
    ((speed * SPEED_STEPS_PER_UNIT).round() / SPEED_STEPS_PER_UNIT).clamp(MIN_SPEED, MAX_SPEED)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Open,
    Opened {
        video: bool,
        qualities: Vec<Quality>,
    },
    Ladder(Vec<Quality>),
    Frame,
    Underrun,
    Stalled {
        waited: Duration,
        bound: Duration,
    },
    Failed(String),
    EndOfStream,
    Position {
        at: Duration,
        total: Option<Duration>,
    },
    Seek(Duration),
    SetSpeed(f32),
    Play,
    Pause,
    SetMuted(bool),
    SetVolume(u32),
    SelectQuality(Option<u32>),
    Retry,
    GoLive,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    OpenSource,
    Seek(Duration),
    SetSpeed(f32),
    Reopen { reason: String },
    SetQuality(Option<u32>),
    ApplyAudio { muted: bool, volume: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub muted: bool,
    pub volume: u32,
}

impl Default for Sound {
    fn default() -> Self {
        Sound::of(&PlayerState::default())
    }
}

impl Sound {
    pub fn of(state: &PlayerState) -> Sound {
        Sound {
            muted: state.muted,
            volume: state.volume,
        }
    }

    pub fn give(self, state: &mut PlayerState) {
        state.muted = self.muted;
        state.volume = self.volume;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    pub phase: Phase,
    pub video: bool,
    pub muted: bool,
    pub volume: u32,
    pub qualities: Vec<Quality>,
    pub quality: Option<u32>,
    pub reopens: u32,
    pub frames: u64,
    pub wants_play: bool,
    pub at: Duration,
    pub total: Option<Duration>,
    pub speed: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        PlayerState {
            phase: Phase::Idle,
            video: true,
            muted: false,
            volume: 100,
            qualities: Vec::new(),
            quality: None,
            reopens: 0,
            frames: 0,
            wants_play: true,
            at: Duration::ZERO,
            total: None,
            speed: 1.0,
        }
    }
}

impl PlayerState {
    pub fn status_line(&self) -> String {
        match &self.phase {
            Phase::Idle => "Not started".to_string(),
            Phase::Opening => "Opening the stream".to_string(),
            Phase::Buffering { reason } => format!("Buffering: {reason}"),
            Phase::Playing if self.video => "Playing".to_string(),
            Phase::Playing => "Playing audio only".to_string(),
            Phase::Paused => "Paused".to_string(),
            Phase::Ended => "The stream ended".to_string(),
            Phase::Failed { reason } => format!("Cannot play: {reason}"),
        }
    }

    pub fn shows_picture(&self) -> bool {
        self.video && self.frames > 0 && !matches!(self.phase, Phase::Failed { .. } | Phase::Idle)
    }

    pub fn audio_only(&self) -> bool {
        !self.video
            && matches!(
                self.phase,
                Phase::Playing | Phase::Paused | Phase::Buffering { .. }
            )
    }

    pub fn busy(&self) -> bool {
        matches!(self.phase, Phase::Opening | Phase::Buffering { .. })
    }

    pub fn progress(&self) -> f32 {
        self.total
            .filter(|t| !t.is_zero())
            .map_or(0.0, |t| (self.at.as_secs_f32() / t.as_secs_f32()).min(1.0))
    }

    pub fn active(&self) -> bool {
        matches!(
            self.phase,
            Phase::Opening | Phase::Buffering { .. } | Phase::Playing
        )
    }

    fn resumed(&self) -> Phase {
        if !self.wants_play {
            Phase::Paused
        } else if self.frames > 0 || !self.video {
            Phase::Playing
        } else {
            Phase::Buffering {
                reason: "waiting for the first frame".to_string(),
            }
        }
    }

    pub fn apply(&mut self, e: Event) -> Vec<Effect> {
        let mut fx = Vec::new();
        match e {
            Event::Open => {
                self.phase = Phase::Opening;
                self.frames = 0;
                self.at = Duration::ZERO;
                self.total = None;
                fx.push(Effect::OpenSource);
            }
            Event::Opened { video, qualities } => {
                if matches!(self.phase, Phase::Opening) {
                    self.video = video;
                    if self
                        .quality
                        .is_some_and(|q| !qualities.iter().any(|x| x.index == q))
                    {
                        self.quality = None;
                    }
                    self.qualities = qualities;
                    self.phase = if self.wants_play {
                        Phase::Buffering {
                            reason: if video {
                                "waiting for the first frame".to_string()
                            } else {
                                "waiting for audio".to_string()
                            },
                        }
                    } else {
                        Phase::Paused
                    };
                    fx.push(Effect::ApplyAudio {
                        muted: self.muted,
                        volume: self.volume,
                    });
                    if self.speed != 1.0 {
                        fx.push(Effect::SetSpeed(self.speed));
                    }
                }
            }
            Event::Ladder(qualities) => {
                if self
                    .quality
                    .is_some_and(|q| !qualities.iter().any(|x| x.index == q))
                {
                    self.quality = None;
                }
                self.qualities = qualities;
            }
            Event::Frame => {
                if matches!(self.phase, Phase::Idle) {
                    return fx;
                }
                self.frames += 1;
                if matches!(self.phase, Phase::Buffering { .. }) {
                    self.phase = Phase::Playing;
                }
            }
            Event::Underrun => {
                if matches!(self.phase, Phase::Playing) {
                    self.phase = Phase::Buffering {
                        reason: "the network is not keeping up".to_string(),
                    };
                }
            }
            Event::Stalled { waited, bound } => {
                let reopen = self.wants_play
                    && !matches!(
                        self.phase,
                        Phase::Idle | Phase::Ended | Phase::Failed { .. }
                    );
                tracing::warn!(
                    phase = self.phase.name(),
                    wants_play = self.wants_play,
                    frames = self.frames,
                    reopen,
                    "stall in phase"
                );
                if reopen {
                    let reason = format!(
                        "no new media for {:.1} s, past the {:.1} s playlist bound",
                        waited.as_secs_f64(),
                        bound.as_secs_f64()
                    );
                    self.reopens += 1;
                    self.phase = Phase::Opening;
                    fx.push(Effect::Reopen { reason });
                }
            }
            Event::Failed(reason) => {
                if !matches!(self.phase, Phase::Idle) {
                    self.phase = Phase::Failed { reason };
                }
            }
            Event::EndOfStream => {
                if !matches!(self.phase, Phase::Idle | Phase::Failed { .. }) {
                    self.phase = Phase::Ended;
                }
            }
            Event::Position { at, total } => {
                self.at = total.map_or(at, |t| at.min(t));
                self.total = total;
            }
            Event::Seek(to) => {
                let Some(total) = self.total else {
                    return fx;
                };
                if matches!(
                    self.phase,
                    Phase::Idle | Phase::Opening | Phase::Failed { .. }
                ) {
                    return fx;
                }
                self.at = to.min(total);
                if self.phase == Phase::Ended {
                    self.phase = self.resumed();
                }
                fx.push(Effect::Seek(self.at));
            }
            Event::SetSpeed(speed) => {
                self.speed = speed;
                fx.push(Effect::SetSpeed(speed));
            }
            Event::Play => {
                self.wants_play = true;
                if self.phase == Phase::Ended && self.total.is_some() {
                    return self.apply(Event::Seek(Duration::ZERO));
                }
                if matches!(self.phase, Phase::Paused) {
                    self.phase = self.resumed();
                }
            }
            Event::Pause => {
                self.wants_play = false;
                if matches!(self.phase, Phase::Playing | Phase::Buffering { .. }) {
                    self.phase = Phase::Paused;
                }
            }
            Event::SetMuted(m) => {
                self.muted = m;
                fx.push(Effect::ApplyAudio {
                    muted: self.muted,
                    volume: self.volume,
                });
            }
            Event::SetVolume(v) => {
                self.volume = v.min(100);
                if self.volume > 0 {
                    self.muted = false;
                }
                fx.push(Effect::ApplyAudio {
                    muted: self.muted,
                    volume: self.volume,
                });
            }
            Event::SelectQuality(q) => {
                let known = q.is_none_or(|i| self.qualities.iter().any(|x| x.index == i));
                if known && q != self.quality {
                    self.quality = q;
                    fx.push(Effect::SetQuality(q));
                }
            }
            Event::GoLive => {
                if !matches!(self.phase, Phase::Idle | Phase::Opening) {
                    self.wants_play = true;
                    self.phase = Phase::Opening;
                    self.frames = 0;
                    self.reopens += 1;
                    fx.push(Effect::Reopen {
                        reason: "back to the live edge".to_string(),
                    });
                }
            }
            Event::Retry => {
                if matches!(self.phase, Phase::Failed { .. } | Phase::Ended) {
                    self.phase = Phase::Opening;
                    self.frames = 0;
                    self.reopens += 1;
                    fx.push(Effect::Reopen {
                        reason: "retry requested".to_string(),
                    });
                }
            }
        }
        fx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ladder() -> Vec<Quality> {
        [1080u32, 720, 480]
            .iter()
            .enumerate()
            .map(|(i, h)| Quality {
                index: i as u32,
                height: Some(*h),
                bitrate: *h as u64 * 4000,
            })
            .collect()
    }

    fn events() -> Vec<Event> {
        vec![
            Event::Open,
            Event::Opened {
                video: true,
                qualities: ladder(),
            },
            Event::Opened {
                video: false,
                qualities: Vec::new(),
            },
            Event::Frame,
            Event::Underrun,
            Event::Stalled {
                waited: Duration::from_secs(9),
                bound: Duration::from_secs(5),
            },
            Event::Failed("network".to_string()),
            Event::EndOfStream,
            Event::Play,
            Event::Pause,
            Event::SetMuted(true),
            Event::SetMuted(false),
            Event::SetVolume(0),
            Event::SetVolume(250),
            Event::SelectQuality(Some(1)),
            Event::SelectQuality(Some(99)),
            Event::SelectQuality(None),
            Event::Ladder(ladder()),
            Event::Retry,
            Event::GoLive,
            Event::Position {
                at: Duration::from_secs(3),
                total: Some(Duration::from_secs(60)),
            },
            Event::Position {
                at: Duration::from_secs(3),
                total: None,
            },
            Event::Seek(Duration::from_secs(90)),
            Event::SetSpeed(1.5),
        ]
    }

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize
        }
    }

    fn check(s: &PlayerState) {
        assert!(s.volume <= 100);
        if let Some(q) = s.quality {
            assert!(
                s.qualities.iter().any(|x| x.index == q),
                "quality {q} not in ladder"
            );
        }
        if s.volume > 0 && s.muted {
            return;
        }
        if matches!(s.phase, Phase::Idle) {
            assert_eq!(s.frames, 0);
        }
        assert!((0.0..=1.0).contains(&s.progress()));
        if matches!(s.phase, Phase::Playing) && s.video {
            assert!(s.frames > 0, "playing video with no frame shown");
        }
    }

    #[test]
    fn generated_sequences_keep_the_invariants() {
        let all = events();
        for seed in 0..400u64 {
            let mut rng = Lcg(seed + 1);
            let mut s = PlayerState::default();
            for _ in 0..60 {
                let e = all[rng.next() % all.len()].clone();
                let before = s.phase.clone();
                let fx = s.apply(e.clone());
                check(&s);
                if matches!(before, Phase::Idle) && !matches!(e, Event::Open) {
                    assert_eq!(s.phase, Phase::Idle, "{e:?} left idle");
                }
                if matches!(before, Phase::Failed { .. }) {
                    assert!(
                        matches!(s.phase, Phase::Failed { .. } | Phase::Opening),
                        "{e:?} left failed for {:?}",
                        s.phase
                    );
                }
                for f in fx {
                    if let Effect::Reopen { reason } = f {
                        assert!(!reason.is_empty());
                        assert_eq!(s.phase, Phase::Opening);
                    }
                }
            }
        }
    }

    #[test]
    fn a_stall_past_the_bound_reopens_and_counts() {
        let mut s = PlayerState::default();
        s.apply(Event::Open);
        s.apply(Event::Opened {
            video: true,
            qualities: ladder(),
        });
        s.apply(Event::Frame);
        assert_eq!(s.phase, Phase::Playing);
        let fx = s.apply(Event::Stalled {
            waited: Duration::from_secs(8),
            bound: Duration::from_secs_f64(7.5),
        });
        assert_eq!(s.reopens, 1);
        assert!(matches!(&fx[0], Effect::Reopen { reason } if reason.contains("7.5")));
        assert_eq!(s.phase, Phase::Opening);
    }

    #[test]
    fn an_ended_clip_plays_again_from_the_start_and_a_live_stream_cannot_seek() {
        let minute = Some(Duration::from_secs(60));
        let mut s = PlayerState::default();
        s.apply(Event::Open);
        s.apply(Event::Opened {
            video: true,
            qualities: Vec::new(),
        });
        s.apply(Event::Frame);
        assert!(s.apply(Event::Seek(Duration::from_secs(5))).is_empty());
        s.apply(Event::Position {
            at: Duration::from_secs(60),
            total: minute,
        });
        s.apply(Event::EndOfStream);
        assert_eq!(s.phase, Phase::Ended);
        assert_eq!(s.apply(Event::Play), vec![Effect::Seek(Duration::ZERO)]);
        assert_eq!((s.phase.clone(), s.progress()), (Phase::Playing, 0.0));
        assert_eq!(
            s.apply(Event::Seek(Duration::from_secs(90))),
            vec![Effect::Seek(Duration::from_secs(60))]
        );
    }

    #[test]
    fn no_video_is_an_honest_audio_only_state() {
        let mut s = PlayerState::default();
        s.apply(Event::Open);
        s.apply(Event::Opened {
            video: false,
            qualities: Vec::new(),
        });
        assert!(s.audio_only());
        assert!(!s.shows_picture());
        s.apply(Event::Frame);
        assert_eq!(s.status_line(), "Playing audio only");
    }

    #[test]
    fn an_error_shows_its_reason_and_retry_reopens() {
        let mut s = PlayerState::default();
        s.apply(Event::Open);
        s.apply(Event::Failed("open: 404".to_string()));
        assert_eq!(s.status_line(), "Cannot play: open: 404");
        let fx = s.apply(Event::Retry);
        assert_eq!(s.phase, Phase::Opening);
        assert_eq!(fx.len(), 1);
    }

    #[test]
    fn a_stall_recovers_every_phase_the_user_has_not_paused() {
        for phase in Phase::samples() {
            for wants_play in [true, false] {
                let mut s = PlayerState {
                    phase: phase.clone(),
                    frames: 3,
                    wants_play,
                    ..PlayerState::default()
                };
                let fx = s.apply(Event::Stalled {
                    waited: Duration::from_secs(9),
                    bound: Duration::from_secs(5),
                });
                let recovers = wants_play
                    && !matches!(phase, Phase::Idle | Phase::Ended | Phase::Failed { .. });
                if recovers {
                    assert!(
                        matches!(fx.as_slice(), [Effect::Reopen { .. }]),
                        "{phase:?} stayed frozen"
                    );
                    assert_eq!(s.phase, Phase::Opening, "{phase:?}");
                } else {
                    assert!(fx.is_empty(), "{phase:?} wants_play={wants_play}: {fx:?}");
                    assert_eq!(s.phase, phase);
                }
            }
        }
    }

    #[test]
    fn unknown_quality_is_refused_and_known_is_applied() {
        let mut s = PlayerState::default();
        s.apply(Event::Open);
        s.apply(Event::Opened {
            video: true,
            qualities: ladder(),
        });
        assert!(s.apply(Event::SelectQuality(Some(7))).is_empty());
        assert_eq!(
            s.apply(Event::SelectQuality(Some(2))),
            vec![Effect::SetQuality(Some(2))]
        );
        assert_eq!(ladder()[2].label(), "480p");
    }
}
