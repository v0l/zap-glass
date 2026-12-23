use glass_bench::core::SizeClass;
use glass_bench::widgets::{Align, Id, Space, Tree};

use crate::chat_screen::ChatScreen;
use crate::model::{Status, Stream};
use crate::player_state::{Phase, PlayerState};
use crate::screen::list;

pub const CHAT_WIDTH_DP: f32 = 400.0;
pub const CHAT_WIDTH_WIDE_DP: f32 = 440.0;
pub const TAILWIND_2XL_MIN_DP: f32 = 1536.0;
pub const COMPACT_TITLE_PX: f32 = 18.0;
pub const COMPACT_TITLE_ROW_DP: f32 = 56.0;
pub const VIDEO_ASPECT: f32 = 16.0 / 9.0;
pub const MAX_XL_VIDEO_MAX_H_30_DVH: f32 = 0.30;
pub const XL_VIDEO_MAX_H_72_DVH: f32 = 0.72;
pub const XL_P_6_GAP_6_DP: f32 = 24.0;

pub fn video_area() -> Id {
    Id::new("stream-video")
}
pub fn play() -> Id {
    Id::new("stream-play")
}
pub fn mute() -> Id {
    Id::new("stream-mute")
}
pub fn volume() -> Id {
    Id::new("stream-volume")
}
pub fn quality() -> Id {
    Id::new("stream-quality")
}
pub fn theatre() -> Id {
    Id::new("stream-theatre")
}
pub fn back() -> Id {
    Id::new("stream-back")
}
pub fn retry() -> Id {
    Id::new("stream-retry")
}
pub fn follow() -> Id {
    Id::new("stream-follow")
}
pub fn controls_id() -> Id {
    Id::new("stream-controls")
}
pub fn chat() -> Id {
    Id::new("stream-chat")
}

#[derive(Clone, Debug)]
pub struct Watch {
    pub id: String,
    pub state: PlayerState,
    pub theatre: bool,
    pub canned: bool,
    pub opened: bool,
}

impl Watch {
    pub fn new(id: &str) -> Watch {
        Watch {
            id: id.to_string(),
            state: PlayerState::default(),
            theatre: false,
            canned: false,
            opened: false,
        }
    }
}

pub fn chat_width(width_dp: f32) -> f32 {
    if width_dp >= TAILWIND_2XL_MIN_DP {
        CHAT_WIDTH_WIDE_DP
    } else {
        CHAT_WIDTH_DP
    }
}

pub fn video_height(class: SizeClass, size_dp: (f32, f32), rail_dp: f32) -> f32 {
    if class.side_nav() {
        let w = size_dp.0 - rail_dp - chat_width(size_dp.0) - XL_P_6_GAP_6_DP * 3.0;
        (w / VIDEO_ASPECT).min(size_dp.1 * XL_VIDEO_MAX_H_72_DVH)
    } else {
        (size_dp.0 / VIDEO_ASPECT).min(size_dp.1 * MAX_XL_VIDEO_MAX_H_30_DVH)
    }
}

pub fn host_avatar() -> Id {
    Id::new("host-avatar")
}

pub struct Layout {
    pub class: SizeClass,
    pub size_dp: (f32, f32),
    pub keyboard_dp: Option<f32>,
    pub rail_dp: f32,
    pub avatar_dp: f32,
}

pub fn build(
    t: &mut Tree,
    l: &Layout,
    stream: Option<&Stream>,
    host: &str,
    watch: Option<&Watch>,
    chat: Option<&ChatScreen>,
) {
    let Some(s) = stream else {
        t.col().pad(Space::Md);
        t.label("Stream not found").dim();
        t.end();
        return;
    };
    let default = Watch::new(&s.id);
    let w = watch.unwrap_or(&default);
    let side = l.class.side_nav() && !w.theatre;
    if w.theatre {
        t.col().expand().gap(Space::Sm).align(Align::Stretch);
        video(t, None, w);
        controls(t, w);
        t.end();
        return;
    }
    let typing = l.keyboard_dp.filter(|_| !l.class.side_nav());
    let room = (l.size_dp.0, l.size_dp.1 - typing.unwrap_or(0.0));
    let h = video_height(l.class, room, l.rail_dp);
    if side {
        t.row()
            .expand()
            .pad(Space::Md)
            .gap(Space::Md)
            .align(Align::Stretch);
        t.col().expand().gap(Space::Sm).align(Align::Stretch);
        video(t, Some(h), w);
        controls(t, w);
        t.scroll(list()).expand();
        t.col()
            .gap(Space::Md)
            .pad_xy(Space::None, Space::Sm)
            .align(Align::Stretch);
        info(t, s, host, l.avatar_dp);
        t.end();
        t.end();
        t.end();
        chat_panel(t, chat, Some(chat_width(l.size_dp.0)));
        t.end();
    } else {
        t.col().expand().align(Align::Stretch);
        video(t, Some(h), w);
        if typing.is_none() {
            t.col().pad(Space::Sm).align(Align::Stretch);
            controls(t, w);
            t.end();
            t.scroll(list()).h(COMPACT_TITLE_ROW_DP);
            t.col().pad_xy(Space::Sm, Space::None).align(Align::Stretch);
            t.label(s.display_title())
                .text_size(COMPACT_TITLE_PX)
                .wrap_lines(2);
            t.end();
            t.end();
        }
        t.col().expand().pad(Space::Sm).align(Align::Stretch);
        chat_panel(t, chat, None);
        t.end();
        t.end();
    }
}

fn video(t: &mut Tree, h: Option<f32>, w: &Watch) {
    match h {
        Some(h) => {
            t.stack().align(Align::Stretch);
            t.custom(video_area(), 0.0, h).w(-1.0);
        }
        None => {
            t.stack().expand().align(Align::Stretch);
            t.custom(video_area(), 0.0, 0.0).size(-1.0, -1.0);
        }
    }
    if !w.state.shows_picture() || w.state.busy() || matches!(w.state.phase, Phase::Failed { .. }) {
        t.col()
            .pad(Space::Md)
            .gap(Space::Sm)
            .align_self(Align::Center, Align::Center);
        if w.state.busy() || w.state.phase == Phase::Opening {
            t.busy();
        }
        if w.state.audio_only() {
            t.label("Audio only").text_size(20.0);
        }
        t.label(&w.state.status_line()).wrap_lines(3);
        if matches!(w.state.phase, Phase::Failed { .. } | Phase::Ended) {
            t.button(retry(), "Try again");
        }
        t.end();
    }
    t.end();
}

fn controls(t: &mut Tree, w: &Watch) {
    let st = &w.state;
    t.wrap()
        .id(controls_id())
        .gap(Space::Sm)
        .align(Align::Center);
    let playing = matches!(
        st.phase,
        Phase::Playing | Phase::Buffering { .. } | Phase::Opening
    );
    t.button(play(), if playing { "Pause" } else { "Play" });
    t.button(mute(), if st.muted { "Unmute" } else { "Mute" });
    t.slider(
        volume(),
        if st.muted { 0.0 } else { st.volume as f32 },
        0.0,
        100.0,
        1.0,
    )
    .w(140.0);
    if !st.qualities.is_empty() {
        let mut options = vec!["Auto".to_string()];
        options.extend(st.qualities.iter().map(|q| q.label()));
        let selected = st
            .quality
            .and_then(|i| st.qualities.iter().position(|q| q.index == i))
            .map_or(0, |p| p + 1);
        t.segmented_options(quality(), &options, selected);
    }
    t.button(
        theatre(),
        if w.theatre {
            "Exit full window"
        } else {
            "Full window"
        },
    );
    t.button(back(), "Back");
    t.end();
}

fn status_text(s: &Stream) -> &'static str {
    match s.status {
        Status::Live => "Live",
        Status::Planned => "Planned",
        Status::Ended => "Ended",
        Status::Unknown => "Stream",
    }
}

fn info(t: &mut Tree, s: &Stream, host: &str, avatar_dp: f32) {
    t.label(s.display_title()).text_size(28.0).wrap_lines(3);
    t.row().gap(Space::Sm).align(Align::Center);
    t.badge(status_text(s));
    if let Some(n) = s.watching.filter(|_| s.status == Status::Live) {
        t.label(&format!("{n} watching")).dim();
    }
    if s.status == Status::Ended {
        t.label(if s.recording.is_some() {
            "Recording available"
        } else {
            "No recording"
        })
        .dim();
    }
    t.end();
    t.row().gap(Space::Sm).align(Align::Center);
    t.custom(host_avatar(), avatar_dp, avatar_dp);
    t.label(host).wrap_lines(1).expand();
    t.button(follow(), "Follow").disabled(true);
    t.end();
    if !s.summary.is_empty() {
        t.label(&s.summary).wrap_lines(8);
    }
    if !s.tags.is_empty() {
        t.wrap().gap(Space::Xs);
        for tag in s.tags.iter().take(12) {
            t.badge(&format!("#{tag}"));
        }
        t.end();
    }
}

fn chat_panel(t: &mut Tree, chat: Option<&ChatScreen>, width: Option<f32>) {
    match chat {
        Some(c) => c.build(t, width),
        None => ChatScreen::default().build(t, width),
    }
}
