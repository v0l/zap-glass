use glasswork::core::flow::{Inset, Justify};
use glasswork::widgets::{Align, Id, Tree};

use crate::browse::{Video, compact_sats};
use crate::chat_screen::ChatScreen;
use crate::comments;
use crate::home::{SM_DP, side_width};
use crate::player_state::Phase;
use crate::screen::{Page, Thumb, View};
use crate::stream_page::{self, Watch, can_pay};

const ASPECT: f32 = 9.0 / 16.0;
const TOP_DP: f32 = 8.0;
const GAP_DP: f32 = 16.0;
const PEEK_DP: f32 = 16.0;
const ACTIONS_DP: f32 = 60.0;
const NAV_DP: f32 = 104.0;
const PANEL_DP: f32 = 434.0;
const PANEL_LEAST_DP: f32 = 300.0;
const BESIDE_LEAST_DP: f32 = 1000.0;
const SHEET_SHARE: f32 = 0.7;
const FLASH_SECS: f32 = 0.6;
const CAPTION_LETTER_DP: f32 = 7.0;
const CAPTION_LINES: f32 = 2.0;
const OVERLAY_PAD_DP: f32 = 16.0;
const PHONE_ACTIONS_DP: f32 = 64.0;

const fn inset(
    left: Option<f32>,
    top: Option<f32>,
    right: Option<f32>,
    bottom: Option<f32>,
) -> Inset {
    Inset {
        left,
        top,
        right,
        bottom,
    }
}

const ALL: Inset = inset(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
const FOOT: Inset = inset(Some(0.0), None, Some(0.0), Some(0.0));

pub fn reel() -> Id {
    Id::new("reel")
}
pub fn video(i: usize) -> Id {
    Id::new("reel-video").index(i as u32)
}
pub fn surface(k: u32) -> Id {
    Id::new("reel-surface").index(k)
}
pub fn back() -> Id {
    Id::new("reel-back")
}
pub fn like() -> Id {
    Id::new("reel-like")
}
pub fn talk() -> Id {
    Id::new("reel-comments")
}
pub fn close() -> Id {
    Id::new("reel-comments-close")
}
pub fn sheet() -> Id {
    Id::new("reel-comments-sheet")
}
pub fn caption() -> Id {
    Id::new("reel-caption")
}
pub fn owner() -> Id {
    Id::new("reel-owner")
}
pub fn turn(down: bool) -> Id {
    Id::new("reel-turn").index(u32::from(down))
}
fn talk_scroll() -> Id {
    Id::new("reel-comments-list")
}

#[derive(Clone, Debug, Default)]
pub struct Reel {
    pub keys: Vec<String>,
    pub at: usize,
    pub comments: bool,
    pub caption: bool,
    pub flash: Option<(bool, f32)>,
    pub narrowed: bool,
}

impl Reel {
    pub fn starting(shown: &[&Video], key: &str) -> Reel {
        let mut keys: Vec<String> = shown.iter().map(|v| v.key.clone()).collect();
        if !keys.iter().any(|k| k == key) {
            keys = vec![key.to_string()];
        }
        let at = keys.iter().position(|k| k == key).unwrap_or(0);
        Reel {
            keys,
            at,
            ..Reel::default()
        }
    }

    pub fn grow(&mut self, videos: &[&Video]) {
        for v in videos {
            if !self.keys.contains(&v.key) {
                self.keys.push(v.key.clone());
            }
        }
    }

    pub fn turn_to(&mut self, at: usize) -> Option<&str> {
        let key = self.keys.get(at)?;
        self.at = at;
        self.caption = false;
        self.flash = None;
        Some(key)
    }

    pub fn next(&self) -> Option<&str> {
        self.keys.get(self.at + 1).map(String::as_str)
    }

    pub fn window(&self) -> std::ops::Range<usize> {
        self.at.saturating_sub(1)..(self.at + 2).min(self.keys.len())
    }

    pub fn tick(&mut self, dt: f32) {
        self.flash = self
            .flash
            .map(|(playing, left)| (playing, left - dt))
            .filter(|(_, left)| *left > 0.0);
    }

    pub fn flash(&mut self, playing: bool) {
        self.flash = Some((playing, FLASH_SECS));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub phone: bool,
    pub video: (f32, f32),
    pub pitch: f32,
    pub panel: Option<f32>,
}

pub fn is_phone(width: f32) -> bool {
    width < SM_DP
}

pub fn room(view: &View, comments: bool, full_screen: bool) -> Room {
    let (w, h) = view.size_dp;
    if full_screen || is_phone(w) {
        return Room {
            phone: true,
            video: (w, h),
            pitch: h,
            panel: None,
        };
    }
    let bar = view.theme.parts.get("app_bar").and_then(|p| p.height);
    let main = w - side_width(view);
    let beside = main >= BESIDE_LEAST_DP;
    let tall = (h - bar.unwrap_or(0.0) - TOP_DP - GAP_DP - PEEK_DP).max(1.0);
    let free = main - NAV_DP - ACTIONS_DP * 2.0;
    let held = if beside && comments {
        PANEL_LEAST_DP
    } else {
        0.0
    };
    let wide = (tall * ASPECT).min(free - held).max(1.0);
    Room {
        phone: false,
        video: (wide, tall),
        pitch: tall + GAP_DP,
        panel: (beside && comments).then(|| (free - wide).min(PANEL_DP)),
    }
}

pub struct Shown<'a> {
    pub view: &'a View,
    pub reel: &'a Reel,
    pub watch: Option<&'a Watch>,
    pub waiting: Option<&'a Watch>,
    pub chat: Option<&'a ChatScreen>,
}

impl Shown<'_> {
    fn full_screen(&self) -> bool {
        self.watch.is_some_and(|w| w.full_screen)
    }

    fn video(&self, i: usize) -> Option<&Video> {
        self.view.video(self.reel.keys.get(i)?)
    }

    pub fn build(&self, t: &mut Tree, thumbs: &mut Vec<Thumb>) {
        let room = room(self.view, self.reel.comments, self.full_screen());
        let window = self.reel.window();
        t.row().expand().align(Align::Stretch);
        t.scroll(reel()).expand().paged(room.pitch);
        t.col().align(Align::Stretch);
        t.stack().h(window.start as f32 * room.pitch);
        t.end();
        for i in window.clone() {
            if room.phone {
                self.phone(t, i, &room, thumbs);
            } else {
                self.desk(t, i, &room, thumbs);
            }
        }
        t.stack()
            .h((self.reel.keys.len() - window.end) as f32 * room.pitch);
        t.end();
        t.end();
        t.end();
        if let Some(width) = room.panel {
            self.panel(t, width, room.video.1, thumbs);
        }
        if !room.phone {
            self.turns(t);
        }
        t.end();
    }

    pub fn overlay(&self, t: &mut Tree, thumbs: &mut Vec<Thumb>) {
        let room = room(self.view, self.reel.comments, self.full_screen());
        if !self.reel.comments || room.panel.is_some() {
            return;
        }
        let Some(v) = self.video(self.reel.at) else {
            return;
        };
        let (w, h) = self.view.size_dp;
        t.dialog(sheet()).dismissable().scrim(0.3);
        t.col()
            .part("reel_sheet")
            .w(w.min(SM_DP))
            .h(h * SHEET_SHARE)
            .align_self(Align::Center, Align::End)
            .align(Align::Stretch)
            .named("reel.comments");
        t.row().justify(Justify::Center);
        t.stack().part("reel_grip");
        t.end();
        t.end();
        self.talk_head(t, v);
        t.stack().part("reel_rule");
        t.end();
        t.col().part("reel_talk_input").align(Align::Stretch);
        comments::input(t, self.chat, "Add a comment...");
        t.end();
        t.stack().part("reel_rule");
        t.end();
        self.talk_list(t, v, thumbs);
        t.end();
        t.end();
    }

    fn panel(&self, t: &mut Tree, width: f32, height: f32, thumbs: &mut Vec<Thumb>) {
        let Some(v) = self.video(self.reel.at) else {
            return;
        };
        t.col()
            .part("reel_panel")
            .w(width)
            .h(height)
            .align_self(Align::Start, Align::Start)
            .align(Align::Stretch)
            .named("reel.comments");
        self.talk_head(t, v);
        t.stack().part("reel_rule");
        t.end();
        self.talk_list(t, v, thumbs);
        t.stack().part("reel_rule");
        t.end();
        t.col().part("reel_talk_input").align(Align::Stretch);
        comments::input(t, self.chat, "Add a comment...");
        t.end();
        t.end();
    }

    fn talk_head(&self, t: &mut Tree, v: &Video) {
        t.row().part("reel_talk_head").align(Align::Center);
        t.text("reel_talk_title", "Comments");
        t.text(
            "reel_talk_count",
            &comments::of(self.view, v).len().to_string(),
        );
        t.spacer();
        t.icon_button("reel_talk_close", close(), "reel.comments.close", "x");
        t.end();
    }

    fn talk_list(&self, t: &mut Tree, v: &Video, thumbs: &mut Vec<Thumb>) {
        t.scroll(talk_scroll()).expand();
        t.col().align(Align::Stretch);
        if let Some(note) = self.chat.map(|c| &c.notice).filter(|n| !n.is_empty()) {
            t.text("notice", note);
        }
        comments::list(t, self.view, "reel_comment", v, thumbs);
        t.end();
        t.end();
    }

    fn turns(&self, t: &mut Tree) {
        t.col()
            .part("reel_turns")
            .w(NAV_DP)
            .align(Align::Center)
            .justify(Justify::Center);
        for (down, icon) in [(false, "arrow-up"), (true, "arrow-down")] {
            let shown = if down {
                self.reel.next().is_some()
            } else {
                self.reel.at > 0
            };
            if shown {
                let name = format!("reel.turn.{}", u32::from(down));
                t.icon_button("reel_turn", turn(down), &name, icon);
            } else {
                t.stack().part("reel_turn_gap");
                t.end();
            }
        }
        t.end();
    }

    fn desk(&self, t: &mut Tree, i: usize, room: &Room, thumbs: &mut Vec<Thumb>) {
        let h = room.video.1;
        t.row()
            .part("reel_slot")
            .h(room.pitch)
            .align(Align::Start)
            .justify(Justify::Center);
        t.stack().w(ACTIONS_DP);
        t.end();
        self.stage(t, i, room, thumbs);
        t.col()
            .part("reel_actions")
            .w(ACTIONS_DP)
            .h(h)
            .align(Align::Stretch)
            .justify(Justify::End);
        self.actions(t, i, "reel_action");
        t.end();
        t.end();
    }

    fn phone(&self, t: &mut Tree, i: usize, room: &Room, thumbs: &mut Vec<Thumb>) {
        t.stack().h(room.pitch).align(Align::Stretch);
        self.stage(t, i, room, thumbs);
        t.end();
    }

    fn stage(&self, t: &mut Tree, i: usize, room: &Room, thumbs: &mut Vec<Thumb>) {
        let (w, h) = room.video;
        let now = i == self.reel.at;
        let v = self.video(i);
        let watch = self.watch.filter(|_| now);
        let stage = t
            .stack()
            .part(if room.phone {
                "reel_stage_phone"
            } else {
                "reel_stage"
            })
            .size(w, h)
            .align(Align::Stretch);
        if now {
            stage.named("reel.video");
        }
        t.custom(video(i), w, h);
        if room.phone {
            t.stack().part("reel_shade").inset(FOOT);
            t.end();
        }
        let loaded = [self.watch, self.waiting]
            .into_iter()
            .flatten()
            .find(|x| Some(&x.id) == self.reel.keys.get(i));
        let picture = loaded.is_some_and(|w| w.canned || w.state.shows_picture());
        let failed = now && self.failed();
        if let Some(image) = v
            .and_then(|v| v.image.as_deref())
            .filter(|_| !picture && !failed)
        {
            let bars = ((h - w / ASPECT) / 2.0).max(0.0);
            t.picture("reel_poster", Some(image)).inset(inset(
                Some(0.0),
                Some(bars),
                Some(0.0),
                Some(bars),
            ));
        }
        if room.phone {
            t.row().inset(ALL).align(Align::Stretch);
            t.col().flex(1.0).align(Align::Stretch);
            self.layers(t, i, v, room, thumbs);
            t.end();
            t.col()
                .part("reel_actions_phone")
                .w(PHONE_ACTIONS_DP)
                .align(Align::Stretch);
            self.tap(t, 1, now);
            self.actions(t, i, "reel_action_phone");
            t.end();
            t.end();
        } else {
            t.col().inset(ALL).align(Align::Stretch);
            self.layers(t, i, v, room, thumbs);
            t.end();
        }
        if let Some(watch) = watch {
            self.centre(t, watch);
            let seek = t
                .slider(stream_page::seek(), watch.progress(), 0.0, 1.0, 0.0)
                .part("reel_seek")
                .named("reel.progress");
            if room.phone {
                seek.inset(FOOT);
            } else {
                seek.inset(inset(Some(8.0), None, Some(8.0), Some(0.0)));
            }
        }
        t.end();
    }

    fn failed(&self) -> bool {
        self.watch
            .is_some_and(|w| matches!(w.state.phase, Phase::Failed { .. }))
    }

    fn tap(&self, t: &mut Tree, k: u32, now: bool) {
        let free = t.stack().flex(1.0);
        if now && !self.failed() {
            free.id(surface(k)).focusable();
        }
        t.end();
    }

    fn layers(
        &self,
        t: &mut Tree,
        i: usize,
        v: Option<&Video>,
        room: &Room,
        thumbs: &mut Vec<Thumb>,
    ) {
        let now = i == self.reel.at;
        self.controls(t, room, now);
        self.tap(t, 0, now);
        if let Some(v) = v {
            self.words(t, i, v, room, thumbs);
        }
    }

    fn controls(&self, t: &mut Tree, room: &Room, now: bool) {
        t.row().part("reel_top").align(Align::Center);
        if !now {
            t.end();
            return;
        }
        if room.phone {
            t.icon_button("reel_button", back(), "reel.back", "chevron-left");
        }
        let muted = self.watch.is_some_and(|w| w.state.muted);
        let icon = if muted { "volume-off" } else { "volume-high" };
        t.icon_button("reel_button", stream_page::mute(), "reel.mute", icon);
        let icon = if self.watch.is_some_and(|w| w.full_screen) {
            "fullscreen-exit"
        } else {
            "fullscreen"
        };
        let full = stream_page::fullscreen();
        t.icon_button("reel_button", full, "reel.fullscreen", icon);
        t.end();
    }

    fn centre(&self, t: &mut Tree, w: &Watch) {
        let failed = self.failed();
        if failed || w.state.busy() {
            t.col()
                .part("reel_centre")
                .align(Align::Center)
                .align_self(Align::Center, Align::Center);
            if failed {
                stream_page::problem(t, w);
            } else {
                t.busy();
            }
            t.end();
        } else if let Some((playing, left)) = self.reel.flash {
            t.stack()
                .part("reel_flash")
                .align_self(Align::Center, Align::Center)
                .alpha((left / FLASH_SECS).clamp(0.0, 1.0))
                .named("reel.flash");
            t.svg("reel_flash_icon", if playing { "play" } else { "pause" })
                .align_self(Align::Center, Align::Center);
            t.end();
        }
    }

    fn actions(&self, t: &mut Tree, i: usize, part: &str) {
        let Some(v) = self.video(i) else {
            return;
        };
        let now = i == self.reel.at;
        let id = |own: Id| {
            if now { own } else { own.index(i as u32) }
        };
        let echo = self.view.social.talk.echo(&v.names());
        let liked = self
            .view
            .social
            .viewer
            .as_ref()
            .is_some_and(|me| echo.likes.contains(me));
        let replies = comments::of(self.view, v).len() as u64;
        let word = |n: u64, none: &str| {
            if n > 0 {
                compact_sats(n)
            } else {
                none.to_string()
            }
        };
        let heart = if liked { "heart-solid" } else { "heart" };
        let mut shown = Vec::new();
        if can_pay(self.view, &v.host) {
            shown.push((
                stream_page::zap(),
                "zap-filled",
                word(echo.sats(), "Zap"),
                false,
            ));
        }
        shown.push((like(), heart, word(echo.likes.len() as u64, "Like"), liked));
        shown.push((talk(), "message-circle", word(replies, "0"), false));
        shown.push((stream_page::share(), "share", "Share".to_string(), false));
        for (k, (own, icon, label, lit)) in shown.into_iter().enumerate() {
            let button = if lit {
                format!("{part}_lit")
            } else {
                part.to_string()
            };
            let item = t.col().part(&format!("{part}_item")).align(Align::Center);
            if now {
                item.named(&format!("reel.action.{k}"));
            }
            t.stack().part(&button).id(id(own)).focusable();
            t.svg(&format!("{part}_icon"), icon)
                .align_self(Align::Center, Align::Center);
            t.end();
            t.text(&format!("{part}_text"), &label);
            t.end();
        }
    }

    fn words(&self, t: &mut Tree, i: usize, v: &Video, room: &Room, thumbs: &mut Vec<Thumb>) {
        let now = i == self.reel.at;
        let id = |own: Id| {
            if now { own } else { own.index(i as u32) }
        };
        let person = self.view.social.people.get(&v.host);
        let taken = if room.phone { PHONE_ACTIONS_DP } else { 0.0 };
        let width = (room.video.0 - OVERLAY_PAD_DP * 2.0 - taken).max(1.0);
        t.col()
            .part(if room.phone {
                "reel_words_phone"
            } else {
                "reel_words"
            })
            .align(Align::Stretch);
        let who = t.row().part("reel_who").w(width).align(Align::Center);
        if now {
            who.named("reel.author");
        }
        t.row()
            .part("reel_owner")
            .id(id(owner()))
            .focusable()
            .align(Align::Center)
            .shrinks();
        thumbs.push(Thumb::link(id(owner()), Page::Profile(v.host.clone())));
        let picture = crate::chat::picture_of(person, &v.host);
        t.picture("reel_picture", Some(&picture));
        t.text("reel_name", &self.view.social.name(&v.host))
            .shrinks();
        t.end();
        let own = self.view.social.viewer.as_ref() == Some(&v.host);
        if !own {
            let (part, label) = if self.view.social.follows.contains(&v.host) {
                ("reel_followed", "Following")
            } else {
                ("reel_follow", "Follow")
            };
            let name = if now {
                "reel.follow"
            } else {
                "reel.follow.other"
            };
            t.action_button(part, id(stream_page::follow()), name, None, label);
        }
        t.end();
        let (short, full) = captions(v);
        if !short.is_empty() {
            let open = now && self.reel.caption;
            let fits = width / CAPTION_LETTER_DP * CAPTION_LINES;
            let more = full != short || short.chars().count() as f32 > fits;
            let mut words = t
                .col()
                .part("reel_caption_box")
                .w(width)
                .align(Align::Stretch);
            if more {
                words = words.id(id(caption())).focusable();
            }
            if now {
                words.named("reel.caption");
            }
            let (part, text) = if open {
                ("reel_caption_open", full.as_str())
            } else {
                ("reel_caption", short.as_str())
            };
            t.text(part, text);
            if more {
                t.text("reel_more", if open { "less" } else { "more" });
            }
            t.end();
        }
        t.end();
    }
}

fn captions(v: &Video) -> (String, String) {
    let (title, rest) = (v.title.trim(), v.summary.trim());
    if title.is_empty() {
        return (rest.to_string(), rest.to_string());
    }
    let more = rest.strip_prefix(title).unwrap_or(rest).trim();
    let full = if more.is_empty() {
        title.to_string()
    } else {
        format!("{title}\n\n{more}")
    };
    (title.to_string(), full)
}
