use glasswork::core::flow::{Inset, Justify};
use glasswork::widgets::{Align, Id, Space, Tree};

use crate::browse::compact_sats;
use crate::chat_screen::{ChatScreen, has_links, paragraphs};
use crate::home::{game, has_side};
use crate::model::{Status, Stream};
use crate::player_state::{
    MAX_SPEED, MIN_SPEED, Phase, PlayerState, Quality, SPEED_STEP, speed_presets,
};
use crate::screen::{View, age_no, age_yes, list};

const WIDE_BUTTONS_DP: f32 = 1280.0;
const SPEED_MENU_DP: f32 = 272.0;
pub const CHAT_WIDTH_DP: f32 = 400.0;
pub const CHAT_WIDTH_WIDE_DP: f32 = 440.0;
pub const TAILWIND_2XL_MIN_DP: f32 = 1536.0;
pub const VIDEO_ASPECT: f32 = 16.0 / 9.0;
pub const MAX_XL_VIDEO_MAX_H_30_DVH: f32 = 0.30;
pub const XL_VIDEO_MAX_H_72_DVH: f32 = 0.72;
pub const XL_P_6_GAP_6_DP: f32 = 24.0;
const TITLE_VW: f32 = 0.024;
const TITLE_MIN_PX: f32 = 22.0;
const TITLE_MAX_PX: f32 = 34.0;
const SUMMARY_CUT_CHARS: usize = 100;
const SUMMARY_CUT_LINES: usize = 3;
const CONTROLS_IDLE_SECS: f32 = 2.0;
const CLIP_TIME_DP: f32 = 66.2;
const CLIP_TIME_LETTERS: usize = "0:00 / 0:00".len();

const OVER_LINE: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: None,
    bottom: Some(0.0),
};
const OVER_TOP: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: None,
};
const OVER_BOTTOM: Inset = Inset {
    left: Some(0.0),
    top: None,
    right: Some(0.0),
    bottom: Some(0.0),
};
const OVER_ALL: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
};
const OVER_BAR: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(44.0),
};
const OVER_CORNER: Inset = Inset {
    left: None,
    top: None,
    right: Some(0.0),
    bottom: Some(44.0),
};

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
pub fn quality_list() -> Id {
    Id::new("stream-quality-list")
}

pub fn quality_option(i: usize) -> Id {
    Id::new("stream-quality-option").index(i as u32)
}
pub fn theatre() -> Id {
    Id::new("stream-theatre")
}
pub fn retry() -> Id {
    Id::new("stream-retry")
}
pub fn follow() -> Id {
    Id::new("stream-follow")
}
pub fn go_live() -> Id {
    Id::new("stream-live")
}

pub fn seek() -> Id {
    Id::new("stream-seek")
}
pub fn speed() -> Id {
    Id::new("stream-speed")
}
pub fn speed_list() -> Id {
    Id::new("stream-speed-menu")
}
pub fn speed_slider() -> Id {
    Id::new("stream-speed-slider")
}
pub fn speed_down() -> Id {
    Id::new("stream-speed-down")
}
pub fn speed_up() -> Id {
    Id::new("stream-speed-up")
}
pub fn speed_preset(i: usize) -> Id {
    Id::new("stream-speed-preset").child(&i.to_string())
}
pub fn wide() -> Id {
    Id::new("stream-wide")
}

pub fn sliders() -> [Id; 3] {
    [volume(), seek(), speed_slider()]
}

pub fn buttons() -> [Id; 7] {
    [
        play(),
        mute(),
        quality(),
        theatre(),
        speed(),
        wide(),
        go_live(),
    ]
}
pub fn surface() -> Id {
    Id::new("stream-surface")
}
pub fn share() -> Id {
    Id::new("stream-share")
}
pub fn zap() -> Id {
    Id::new("stream-zap")
}
pub fn owner_links() -> [Id; 2] {
    [Id::new("stream-owner"), Id::new("stream-bar-owner")]
}
pub fn about() -> Id {
    Id::new("stream-about")
}
pub fn tag_chip(i: usize) -> Id {
    Id::new("stream-tag").index(i as u32)
}
pub(crate) fn chip_tags(s: &Stream) -> impl Iterator<Item = &String> {
    s.tags.iter().filter(|t| !t.contains(':'))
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
    pub qualities_open: bool,
    pub speed_open: bool,
    pub summary_open: bool,
    pub canned: bool,
    pub opened: bool,
    pub idle_secs: f32,
    pub touched: bool,
    pub source: usize,
    pub wide: bool,
    pub scrub: Option<Scrub>,
    pub urls: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scrub {
    pub share: f32,
    pub quiet: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeline {
    Live,
    Replay,
    Clip { sizes: bool },
}

pub struct Stage<'a> {
    pub height: Option<f32>,
    pub rounded: bool,
    pub title: Option<&'a str>,
    pub poster: Option<&'a str>,
    pub timeline: Timeline,
}

impl Watch {
    pub fn new(id: &str) -> Watch {
        Watch {
            id: id.to_string(),
            state: PlayerState::default(),
            theatre: false,
            qualities_open: false,
            speed_open: false,
            summary_open: false,
            canned: false,
            opened: false,
            idle_secs: 0.0,
            touched: false,
            source: 0,
            wide: false,
            scrub: None,
            urls: Vec::new(),
        }
    }

    pub fn progress(&self) -> f32 {
        self.scrub
            .map_or_else(|| self.state.progress(), |s| s.share)
    }

    pub fn quality_menu_open(&self) -> bool {
        self.qualities_open && !self.state.qualities.is_empty()
    }

    pub fn controls_shown(&self) -> bool {
        self.state.phase != Phase::Playing
            || self.qualities_open
            || self.speed_open
            || self.idle_secs < CONTROLS_IDLE_SECS
    }
}

pub fn chat_width(width_dp: f32) -> f32 {
    if width_dp >= TAILWIND_2XL_MIN_DP {
        CHAT_WIDTH_WIDE_DP
    } else {
        CHAT_WIDTH_DP
    }
}

pub fn video_height(size_dp: (f32, f32), rail_dp: f32) -> f32 {
    if has_side(size_dp.0) {
        let w = size_dp.0 - rail_dp - chat_width(size_dp.0) - XL_P_6_GAP_6_DP * 3.0;
        (w / VIDEO_ASPECT).min(size_dp.1 * XL_VIDEO_MAX_H_72_DVH)
    } else {
        (size_dp.0 / VIDEO_ASPECT).min(size_dp.1 * MAX_XL_VIDEO_MAX_H_30_DVH)
    }
}

pub fn build(
    t: &mut Tree,
    view: &View,
    rail_dp: f32,
    s: &Stream,
    watch: Option<&Watch>,
    chat: Option<&ChatScreen>,
) {
    let default = Watch::new(&s.id);
    let w = watch.unwrap_or(&default);
    let h = video_height(view.size_dp, rail_dp);
    if w.theatre {
        t.col().expand().align(Align::Stretch);
        video(t, None, false, s, w);
        t.end();
    } else if has_side(view.size_dp.0) {
        t.row().part("stream_page").expand().align(Align::Stretch);
        t.col().part("stream_column").expand().align(Align::Stretch);
        video(t, Some(h), true, s, w);
        t.scroll(list()).expand();
        info(t, view, s, w);
        t.end();
        t.end();
        chat_panel(t, chat, Some(chat_width(view.size_dp.0)));
        t.end();
    } else {
        t.col().expand().align(Align::Stretch);
        video(t, Some(h), false, s, w);
        phone_bar(t, view, s);
        chat_panel(t, chat, None);
        t.end();
    }
}

pub fn loading(t: &mut Tree, view: &View, rail_dp: f32) {
    let h = video_height(view.size_dp, rail_dp);
    let side = has_side(view.size_dp.0);
    if side {
        t.row().part("stream_page").expand().align(Align::Stretch);
        t.col().part("stream_column").expand().align(Align::Stretch);
    } else {
        t.col().expand().align(Align::Stretch);
    }
    player_box(t, h, side);
    t.end();
    t.end();
    if side {
        t.stack().w(chat_width(view.size_dp.0));
        t.end();
        t.end();
    }
}

fn player_box(t: &mut Tree, h: f32, rounded: bool) {
    let part = if rounded {
        "stream_player"
    } else {
        "stream_player_flush"
    };
    t.stack().part(part).align(Align::Stretch).named("player");
    t.custom(video_area(), 0.0, h).w(-1.0);
}

fn video(t: &mut Tree, h: Option<f32>, rounded: bool, s: &Stream, w: &Watch) {
    let timeline = if s.status == Status::Ended {
        Timeline::Replay
    } else {
        Timeline::Live
    };
    let stage = Stage {
        height: h,
        rounded,
        title: Some(s.display_title()),
        poster: None,
        timeline,
    };
    player(t, &stage, w);
}

pub fn problem(t: &mut Tree, w: &Watch) {
    t.label(&w.state.status_line()).wrap_lines(3);
    t.button(retry(), "Try again");
}

pub fn age_gate(t: &mut Tree, root: Id, width: f32) {
    let size = if width < WIDE_BUTTONS_DP {
        "_small"
    } else {
        ""
    };
    t.col()
        .id(root)
        .part("age_gate")
        .align_self(Align::Stretch, Align::Stretch)
        .align(Align::Center)
        .justify(Justify::Center)
        .named("age");
    t.svg("age_logo", "logo").named("age.logo");
    t.text("age_title", "Sexually explicit material ahead!")
        .max_w(width)
        .wrap_lines(3)
        .named("age.title");
    t.text("age_heading", "Confirm your age")
        .named("age.heading");
    t.row().part("age_buttons");
    for (id, name, part, label) in [
        (age_yes(), "age.yes", "age_yes", "Yes, I am over 18"),
        (age_no(), "age.no", "age_no", "No, I am under 18"),
    ] {
        t.row()
            .part(&format!("{part}{size}"))
            .align(Align::Center)
            .id(id)
            .focusable()
            .named(name);
        t.text(&format!("age_button{size}_text"), label);
        t.end();
    }
    t.end();
    t.end();
}

pub fn player(t: &mut Tree, stage: &Stage, w: &Watch) {
    let clip = matches!(stage.timeline, Timeline::Clip { .. });
    match stage.height {
        Some(h) => player_box(t, h, stage.rounded),
        None => {
            t.stack()
                .part("stream_player_flush")
                .expand()
                .align(Align::Stretch)
                .named("player");
            t.custom(video_area(), 0.0, 0.0).size(-1.0, -1.0);
        }
    }
    let failed = matches!(w.state.phase, Phase::Failed { .. });
    if !w.state.shows_picture() && !w.canned && !failed && stage.poster.is_some() {
        t.picture("clip_poster", stage.poster).inset(OVER_ALL);
    }
    if !failed {
        t.stack().id(surface()).focusable().inset(OVER_BAR);
        t.end();
    }
    let stopped = failed || (w.state.phase == Phase::Ended && !clip);
    if !w.state.shows_picture() || w.state.busy() || stopped {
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
        if stopped {
            problem(t, w);
        } else if !clip {
            t.label(&w.state.status_line()).wrap_lines(3);
        }
        t.end();
    }
    let alpha = if w.controls_shown() { 1.0 } else { 0.0 };
    if let Some(title) = stage.title {
        t.col()
            .part("stream_player_title")
            .inset(OVER_TOP)
            .alpha(alpha)
            .named("player.title");
        t.text("stream_player_title_text", title)
            .named("player.title.text");
        t.end();
    }
    controls(t, w, alpha, stage.timeline);
    if w.quality_menu_open() {
        quality_menu(t, &w.state);
    }
    if w.speed_open && stage.timeline != Timeline::Live {
        speed_menu(t, w.state.speed);
    }
    t.end();
}

fn icon_control(t: &mut Tree, part: &str, id: Id, i: usize, icon: &str) {
    t.row()
        .part(part)
        .id(id)
        .focusable()
        .align(Align::Center)
        .named(&format!("player.control.{i}"))
        .shrinks();
    t.svg(&format!("{part}_icon"), icon).shrinks();
    t.end();
}

fn controls(t: &mut Tree, w: &Watch, alpha: f32, timeline: Timeline) {
    let st = &w.state;
    let playing = matches!(
        st.phase,
        Phase::Playing | Phase::Buffering { .. } | Phase::Opening
    );
    t.row()
        .part("stream_bar")
        .id(controls_id())
        .inset(OVER_BOTTOM)
        .alpha(alpha)
        .align(Align::Stretch)
        .named("player.bar");
    icon_control(
        t,
        "stream_button",
        play(),
        0,
        if playing { "pause" } else { "play" },
    );
    let after_range = if timeline == Timeline::Live {
        live_edge(t);
        live_gap(t);
        3
    } else {
        let (rate, time) = match timeline {
            Timeline::Clip { .. } => ("clip_rate", "clip_time"),
            _ => ("stream_rate", "stream_time"),
        };
        readout(t, rate, 1, &format!("{}x", st.speed), Some(speed()));
        t.row()
            .part("stream_seek")
            .flex(1.0)
            .align(Align::Center)
            .named("player.control.2")
            .shrinks();
        t.slider(seek(), w.progress(), 0.0, 1.0, 0.0)
            .part("stream_seek_track")
            .flex(1.0)
            .shrinks();
        t.end();
        let total = st.total.unwrap_or_default().as_secs();
        let shown = format!("{} / {}", short_clock(st.at.as_secs()), short_clock(total));
        readout(t, time, 3, &shown, None);
        4
    };
    icon_control(
        t,
        "stream_button",
        mute(),
        after_range,
        if st.muted {
            "volume-off"
        } else {
            "volume-high"
        },
    );
    let level = if st.muted { 0.0 } else { st.volume as f32 };
    t.slider(volume(), level, 0.0, 100.0, 1.0)
        .part("stream_volume")
        .named(&format!("player.control.{}", after_range + 1))
        .shrinks();
    if timeline == Timeline::Live {
        rendition(t, st);
    }
    t.row().part("stream_pip").shrinks();
    t.end();
    icon_control(
        t,
        "stream_fullscreen",
        theatre(),
        7,
        if w.theatre {
            "fullscreen-exit"
        } else {
            "fullscreen"
        },
    );
    if timeline == (Timeline::Clip { sizes: true }) && !w.theatre {
        icon_control(t, "stream_button", wide(), 8, "video-size");
    }
    t.end();
}

fn live_edge(t: &mut Tree) {
    t.row()
        .part("stream_live_edge")
        .id(go_live())
        .focusable()
        .align(Align::Center)
        .named("player.control.1");
    t.stack().part("stream_edge_dot");
    t.end();
    t.text("stream_edge_text", "LIVE");
    t.end();
}

fn live_gap(t: &mut Tree) {
    t.row().part("stream_range").flex(1.0);
    t.end();
}

fn short_clock(secs: u64) -> String {
    let full = clock(secs);
    let short = full.trim_start_matches(['0', ':']);
    full[full.len() - short.len().max("0:00".len())..].to_string()
}

fn readout(t: &mut Tree, part: &str, i: usize, text: &str, id: Option<Id>) {
    let mut row = t
        .row()
        .part(part)
        .align(Align::Center)
        .justify(Justify::Center)
        .named(&format!("player.control.{i}"));
    if part == "clip_time" {
        let letters = text.chars().count().max(CLIP_TIME_LETTERS);
        row = row.w(CLIP_TIME_DP * letters as f32 / CLIP_TIME_LETTERS as f32);
    }
    if let Some(id) = id {
        row.id(id).focusable();
    }
    t.text(&format!("{part}_text"), text);
    t.end();
}

fn rendition(t: &mut Tree, st: &PlayerState) {
    if st.qualities.is_empty() {
        t.row()
            .part("stream_rendition_idle")
            .align(Align::Center)
            .named("player.control.5");
        t.svg("stream_button_icon", "rendition");
        t.end();
    } else {
        icon_control(t, "stream_button", quality(), 5, "rendition");
    }
}

fn quality_menu(t: &mut Tree, st: &PlayerState) {
    t.col()
        .part("stream_menu")
        .id(quality_list())
        .inset(OVER_CORNER)
        .align(Align::Stretch);
    let chosen = st
        .quality
        .and_then(|i| st.qualities.iter().position(|q| q.index == i))
        .map_or(0, |p| p + 1);
    let names = std::iter::once("Auto".to_string()).chain(st.qualities.iter().map(Quality::label));
    for (i, name) in names.enumerate() {
        t.row()
            .part("stream_option")
            .id(quality_option(i))
            .focusable()
            .selected(i == chosen)
            .align(Align::Center);
        t.text("stream_option_text", &name);
        t.end();
    }
    t.end();
}

fn speed_menu(t: &mut Tree, speed: f32) {
    t.col()
        .part("stream_menu")
        .id(speed_list())
        .inset(OVER_CORNER)
        .w(SPEED_MENU_DP)
        .align(Align::Stretch)
        .named("speed.menu");
    t.row().justify(Justify::Center);
    t.text("stream_speed_value", &format!("{speed:.2}x"))
        .named("speed.value");
    t.end();
    t.row().align(Align::Center);
    speed_step(t, speed_down(), "\u{2212}", "speed.down");
    t.slider(speed_slider(), speed, MIN_SPEED, MAX_SPEED, SPEED_STEP)
        .part("stream_speed_track")
        .flex(1.0)
        .shrinks()
        .named("speed.slider");
    speed_step(t, speed_up(), "+", "speed.up");
    t.end();
    t.row();
    for (i, preset) in speed_presets().enumerate() {
        t.col().flex(1.0).align(Align::Center);
        t.row()
            .part("stream_speed_preset")
            .id(speed_preset(i))
            .focusable()
            .named(&format!("speed.preset.{i}"))
            .selected(preset == speed)
            .align(Align::Center)
            .justify(Justify::Center);
        let label = if preset.fract() == 0.0 {
            format!("{preset:.1}")
        } else {
            preset.to_string()
        };
        let text = if preset == speed {
            "stream_speed_chosen_text"
        } else {
            "stream_option_text"
        };
        t.text(text, &label);
        t.end();
        if preset == 1.0 {
            t.row().justify(Justify::Center);
            t.text("stream_speed_normal", "Normal");
            t.end();
        }
        t.end();
    }
    t.end();
    t.end();
}

fn speed_step(t: &mut Tree, id: Id, sign: &str, name: &str) {
    t.row()
        .part("stream_speed_step")
        .id(id)
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center)
        .named(name)
        .shrinks();
    t.text("stream_speed_sign", sign);
    t.end();
}

fn status_text(s: &Stream) -> &'static str {
    match s.status {
        Status::Live => "Live now",
        Status::Planned => "Planned",
        Status::Ended => "Ended",
        Status::Unknown => "Stream",
    }
}

pub(crate) fn clock(secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn meta(t: &mut Tree, view: &View, s: &Stream) {
    let live = s.status == Status::Live;
    let mut item = 0;
    let mut next = || {
        item += 1;
        format!("meta.item.{}", item - 1)
    };
    t.row()
        .part("stream_meta")
        .align(Align::Center)
        .named("meta");
    let name = next();
    t.row()
        .part("stream_status")
        .align(Align::Center)
        .named(&name);
    if live {
        t.stack().part("stream_status_dot");
        t.end();
    }
    t.text("stream_status_text", status_text(s))
        .named(&format!("{name}.text"));
    t.end();
    if let Some(n) = s.watching {
        let name = next();
        t.row()
            .part("stream_watching")
            .align(Align::Center)
            .named(&name);
        t.svg("stream_watching_icon", "user");
        t.text(
            "stream_watching_text",
            &format!("{} watching", compact_sats(n)),
        )
        .named(&format!("{name}.text"));
        t.end();
    }
    if live {
        let started = if s.starts == 0 { view.now } else { s.starts };
        t.text("stream_clock", &clock(view.now.saturating_sub(started)))
            .named(&next());
    }
    if let Some(name) = game(s) {
        t.text("stream_clock", name).named(&next());
    }
    t.end();
}

pub(crate) fn pill(t: &mut Tree, part: &str, id: Id, name: &str, icon: &str, label: &str) {
    t.row()
        .part(part)
        .id(id)
        .focusable()
        .align(Align::Center)
        .named(name);
    if !icon.is_empty() {
        t.svg(&format!("{part}_icon"), icon);
    }
    t.text(&format!("{part}_text"), label)
        .named(&format!("{name}.text"));
    t.end();
}

fn host_row(t: &mut Tree, view: &View, s: &Stream) {
    t.row().align(Align::Center);
    t.row().part("stream_owner").flex(1.0).align(Align::Center);
    t.row()
        .part("stream_host")
        .align(Align::Center)
        .named("host");
    let [owner, _] = owner_links();
    t.row()
        .part("stream_identity")
        .align(Align::Center)
        .id(owner)
        .focusable();
    t.picture("stream_host_picture", Some(&view.social.face(&s.host)))
        .named("host.picture")
        .named("bar.picture");
    t.text("stream_host_name", &view.social.name(&s.host))
        .shrinks()
        .named("host.name");
    t.end();
    if view.signed_in && !view.social.follows.contains(&s.host) {
        pill(t, "stream_follow", follow(), "follow", "plus", "Follow");
    }
    t.end();
    t.end();
    t.row().part("stream_actions").align(Align::Center);
    pill(t, "stream_share", share(), "action.0", "share", "Share");
    if payable(view, s) {
        pill(t, "stream_zap", zap(), "action.1", "zap-filled", "Zap");
    }
    t.end();
    t.end();
}

pub(crate) fn summary_head(summary: &str) -> &str {
    let lines = summary
        .match_indices('\n')
        .take(SUMMARY_CUT_LINES)
        .last()
        .map_or(summary.len(), |(at, _)| at);
    let chars = summary
        .char_indices()
        .nth(SUMMARY_CUT_CHARS)
        .map_or(summary.len(), |(at, _)| at);
    &summary[..lines.min(chars)]
}

fn about_card(t: &mut Tree, view: &View, s: &Stream, open: bool) {
    let tags: Vec<&String> = chip_tags(s).collect();
    if s.summary.is_empty() && tags.is_empty() {
        return;
    }
    let card = t.col().part("stream_about").named("about");
    let head = summary_head(&s.summary);
    let cut = head.len() < s.summary.len();
    if cut {
        card.id(about()).focusable();
    }
    if !s.summary.is_empty() {
        t.col().named("about.text");
        let name = |key: &str| view.social.name(key);
        if open && cut {
            paragraphs(
                t,
                "stream_summary_open",
                &s.summary,
                &name,
                &view.links,
                Some("about.text.text"),
            );
            t.text("stream_more", "Hide");
        } else {
            let lines: Vec<&str> = head.split('\n').collect();
            for (i, line) in lines.iter().enumerate() {
                t.stack().part("stream_summary_line");
                t.row().inset(OVER_LINE);
                let named = (i == 0).then_some("about.text.text");
                if !cut && has_links(line) {
                    paragraphs(t, "stream_summary", line, &name, &view.links, named);
                } else {
                    let text = t.text("stream_summary", line);
                    if let Some(named) = named {
                        text.named(named);
                    }
                }
                if cut && i + 1 == lines.len() {
                    t.text("stream_more", "...more");
                }
                t.end();
                t.end();
            }
        }
        t.end();
    }
    t.wrap().part("stream_tags");
    for (i, tag) in tags.iter().enumerate() {
        let name = format!("about.tag.{i}");
        t.row()
            .part("stream_tag")
            .id(tag_chip(i))
            .focusable()
            .named(&name);
        t.text("stream_tag_text", tag)
            .named(&format!("{name}.text"));
        t.end();
    }
    t.end();
    t.end();
}

fn title_px(width_dp: f32) -> f32 {
    let px = (width_dp * TITLE_VW).clamp(TITLE_MIN_PX, TITLE_MAX_PX);
    (px * 100.0).round() / 100.0
}

fn info(t: &mut Tree, view: &View, s: &Stream, w: &Watch) {
    t.col().part("stream_info").align(Align::Stretch);
    t.col().part("stream_heading").align(Align::Stretch);
    meta(t, view, s);
    t.text("stream_title", s.display_title())
        .text_size(title_px(view.size_dp.0))
        .named("title");
    t.end();
    host_row(t, view, s);
    about_card(t, view, s, w.summary_open);
    t.end();
}

fn payable(view: &View, s: &Stream) -> bool {
    can_pay(view, &s.host)
}

pub(crate) fn can_pay(view: &View, host: &str) -> bool {
    view.social
        .people
        .get(host)
        .is_some_and(|p| p.lud16.is_some())
}

fn phone_bar(t: &mut Tree, view: &View, s: &Stream) {
    t.row()
        .part("stream_bar_row")
        .align(Align::Center)
        .named("bar");
    let [_, bar_owner] = owner_links();
    t.picture("stream_bar_picture", Some(&view.social.face(&s.host)))
        .id(bar_owner)
        .focusable()
        .named("bar.picture");
    t.col().flex(1.0).align(Align::Stretch);
    t.text("stream_bar_title", s.display_title())
        .named("bar.title");
    t.text("stream_bar_sub", &phone_sub(view, s))
        .named("bar.sub");
    t.end();
    if payable(view, s) {
        pill(t, "stream_bar_zap", zap(), "bar.zap", "zap-filled", "Zap");
    }
    t.end();
}

fn phone_sub(view: &View, s: &Stream) -> String {
    let host = view.social.name(&s.host);
    match s.watching {
        Some(n) => format!("{host}, {} watching", compact_sats(n)),
        None => host,
    }
}

fn chat_panel(t: &mut Tree, chat: Option<&ChatScreen>, width: Option<f32>) {
    match chat {
        Some(c) => c.build(t, width),
        None => ChatScreen::default().build(t, width),
    }
}
