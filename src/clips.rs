use std::sync::Arc;
use std::time::Duration;

use glasswork::core::input::{Event, KeyName};
use glasswork::render::Gpu;
use glasswork::widgets::Id;

use crate::app::App;
use crate::browse::Video;
use crate::chat_screen::{self, ChatIntent, ChatScreen, ZapState};
use crate::comments::{self, ACTS, Act};
use crate::deck::{self, Deck};
use crate::history;
use crate::login_screen::Step;
use crate::lumina::LuminaPlayer;
use crate::player_state::{Effect, Event as PlayEvent};
use crate::screen::{Page, list};
use crate::shorts_page::{self, Reel};
use crate::sources::Device;

const SEEK_STEP: Duration = Duration::from_secs(10);
const VOLUME_STEP: i32 = 3;
const UNMUTE_VOLUME: u32 = 25;
use crate::listing::ListFilter;
use crate::stream_page::{self, Scrub};
use crate::talk::Subject;
use crate::video_page;

const SCRUB_QUIET_SECS: f32 = 0.12;
const LIKE: &str = "+";

pub fn scroll_of(page: &Page) -> Id {
    match page {
        Page::Video(_) => video_page::scroll(),
        _ => list(),
    }
}

impl App {
    pub fn clip(&self) -> Option<&Video> {
        self.view.video(self.shell.page.clip()?)
    }

    fn covered_clip(&self) -> bool {
        self.ui.text.typing()
            || self.shell.flyout
            || self.shell.account_menu
            || self.shell.create_menu
            || self.shell.language_menu
            || self.account.login.open
            || self.chat.zap.open
            || self.share.menu
            || self.share.compose
            || self.chat.emoji.open
    }

    fn sheet_open(&self) -> bool {
        self.reel.as_ref().is_some_and(|r| r.comments)
            && self.ui.tree.find(shorts_page::sheet()).is_some()
    }

    pub(crate) fn talk_beside(&self) -> bool {
        self.reel.as_ref().is_some_and(|r| r.comments) && !self.sheet_open()
    }

    pub(crate) fn take_player_keys(&mut self, events: Vec<Event>) -> Vec<Event> {
        let live = matches!(self.shell.page, Page::Stream(_));
        let watching = live
            || self.shell.page.clip().is_some()
            || (self.shell.page == Page::Live && self.watch.is_some());
        let live = live || self.shell.page == Page::Live;
        if !watching || self.covered_clip() || self.sheet_open() {
            return events;
        }
        let reel = matches!(self.shell.page, Page::Short(_));
        events
            .into_iter()
            .filter(|e| {
                let Event::Key {
                    key,
                    down,
                    mods,
                    repeat,
                } = e
                else {
                    return true;
                };
                if mods.ctrl || mods.alt {
                    return true;
                }
                let pressed = *down && !*repeat;
                let focus = self.ui.focus();
                let surface = focus == Some(stream_page::surface());
                let button = focus.is_some_and(|id| stream_page::buttons().contains(&id));
                let slider = focus.is_some_and(|id| stream_page::sliders().contains(&id));
                let within = surface || button || slider;
                if !reel && !within && (live || focus.is_some()) {
                    return true;
                }
                let arrow = matches!(
                    key,
                    KeyName::Left | KeyName::Right | KeyName::Up | KeyName::Down
                );
                if slider && arrow {
                    return true;
                }
                match key {
                    KeyName::Up | KeyName::PageUp if reel => self.turn(-1, pressed),
                    KeyName::Down | KeyName::PageDown if reel => self.turn(1, pressed),
                    KeyName::Space | KeyName::Char(' ') if button => return true,
                    KeyName::Space | KeyName::Char('k' | ' ') => {
                        if pressed {
                            self.toggle_playing();
                        }
                    }
                    KeyName::Char('m') => {
                        if pressed {
                            self.toggle_muted();
                        }
                    }
                    KeyName::Char('f') => {
                        if pressed && let Some(w) = self.watch.as_mut() {
                            w.full_screen = !w.full_screen;
                        }
                    }
                    KeyName::Left | KeyName::Char('j') if !reel && within => {
                        if *down {
                            self.skip(false);
                        }
                    }
                    KeyName::Right | KeyName::Char('l') if !reel && within => {
                        if *down {
                            self.skip(true);
                        }
                    }
                    KeyName::Up if within => {
                        if *down {
                            self.nudge_volume(VOLUME_STEP);
                        }
                    }
                    KeyName::Down if within => {
                        if *down {
                            self.nudge_volume(-VOLUME_STEP);
                        }
                    }
                    _ => return true,
                }
                false
            })
            .collect()
    }

    fn turn(&mut self, pages: i32, pressed: bool) {
        if pressed {
            self.ui.page_by(shorts_page::reel(), pages);
        }
    }

    fn toggle_muted(&mut self) {
        let Some(w) = &self.watch else { return };
        let e = match (w.state.muted, w.state.volume) {
            (_, 0) => PlayEvent::SetVolume(UNMUTE_VOLUME),
            (muted, _) => PlayEvent::SetMuted(!muted),
        };
        self.send(e);
    }

    fn nudge_volume(&mut self, by: i32) {
        let Some(w) = &self.watch else { return };
        let volume = w.state.volume.saturating_add_signed(by);
        self.send(PlayEvent::SetVolume(volume));
    }

    fn skip(&mut self, forward: bool) {
        let Some(w) = &self.watch else { return };
        let to = if forward {
            w.state.at + SEEK_STEP
        } else {
            w.state.at.saturating_sub(SEEK_STEP)
        };
        self.send(PlayEvent::Seek(to));
    }

    pub(crate) fn toggle_playing(&mut self) {
        let Some(w) = self.watch.as_mut() else {
            return;
        };
        let play = !w.state.active();
        deck::set_playing(w, self.player.as_mut(), play);
        if let Some(reel) = self.reel.as_mut() {
            reel.flash(play);
        }
    }

    pub(crate) fn follow_reel(&mut self) {
        let Page::Short(key) = &self.shell.page else {
            self.reel = None;
            self.spare = None;
            return;
        };
        let filter = &self.shell.lists.shorts;
        let narrowed = filter.apply(&self.view.social, true);
        let everything = ListFilter {
            all: true,
            sort: filter.sort,
            ..ListFilter::default()
        }
        .apply(&self.view.social, true);
        if self.reel.is_none() {
            let mut reel = Reel::starting(&narrowed, key);
            reel.narrowed = narrowed.iter().any(|v| &v.key == key);
            let pitch = shorts_page::room(&self.view, false, false).pitch;
            self.ui
                .start_scroll(shorts_page::reel(), reel.at as f32 * pitch);
            self.reel = Some(reel);
        }
        if let Some(reel) = self.reel.as_mut() {
            let list = if reel.narrowed {
                &narrowed
            } else {
                &everything
            };
            if reel.keys.len() < list.len() {
                reel.grow(list);
            }
        }
    }

    pub(crate) fn follow_turn(&mut self) {
        let Some(at) = self.ui.page(shorts_page::reel()) else {
            return;
        };
        let Some(reel) = self.reel.as_mut().filter(|r| r.at != at) else {
            return;
        };
        let Some(key) = reel.turn_to(at).map(str::to_string) else {
            return;
        };
        tracing::info!(at, "short turned");
        let page = Page::Short(key.clone());
        history::turn(&mut self.nav, &page);
        self.shell.page = page.clone();
        self.view.page = page;
        self.swap_decks(&key);
        self.forget_talk();
    }

    fn swap_decks(&mut self, key: &str) {
        let full_screen = self.watch.as_ref().is_some_and(|w| w.full_screen);
        let left = self.watch.take().zip(self.player.take());
        let mut watch = self.new_watch(key);
        let ready = self.spare.take().is_some_and(|d| {
            let ready = d.watch.id == key;
            let mut player = d.player;
            if ready {
                watch = d.watch;
            } else {
                player.close();
            }
            self.player = Some(player);
            ready
        });
        if let Some((mut old, mut player)) = left {
            deck::set_playing(&mut old, Some(&mut player), false);
            self.spare = Some(Deck { watch: old, player });
        }
        if ready {
            self.sound.give(&mut watch.state);
            if let Some(p) = self.player.as_mut() {
                p.apply(vec![Effect::ApplyAudio {
                    muted: watch.state.muted,
                    volume: watch.state.volume,
                }]);
            }
            deck::set_playing(&mut watch, self.player.as_mut(), true);
            tracing::info!(frames = watch.state.frames, "short was ready");
        }
        watch.full_screen = full_screen;
        self.watch = Some(watch);
    }

    fn device_of(player: Option<&LuminaPlayer>) -> Option<u32> {
        player.map(LuminaPlayer::longest_side)
    }

    pub(crate) fn clip_addresses(&self, key: &str) -> Option<Result<Vec<String>, String>> {
        let video = self.view.video(key)?;
        let device = Device {
            longest_side: App::device_of(self.player.as_ref()),
            decodes: &self.decodes,
        };
        Some(deck::addresses(&video.sources, &device))
    }

    pub(crate) fn preload(&mut self, gpu: &Arc<Gpu>) {
        if let Some(d) = self.spare.as_mut() {
            deck::pump(&mut d.watch, &mut d.player);
        }
        let sliding = self
            .ui
            .scroller(shorts_page::reel())
            .is_none_or(|s| s.is_moving());
        let playing = self.watch.as_ref().is_some_and(|w| w.state.frames > 0);
        if sliding || !playing {
            return;
        }
        let Some(next) = self
            .reel
            .as_ref()
            .and_then(|r| r.next())
            .map(str::to_string)
        else {
            return;
        };
        if self.spare.as_ref().is_some_and(|d| d.watch.id == next) {
            return;
        }
        let Some(Ok(urls)) = self.clip_addresses(&next) else {
            return;
        };
        let player = match self.spare.take() {
            Some(d) => Some(d.player),
            None => self.new_player(gpu).ok(),
        };
        let Some(mut player) = player else { return };
        player.set_looped(true);
        let mut watch = self.new_watch(&next);
        watch.urls = urls;
        watch.state.wants_play = false;
        tracing::info!("preloading the next short");
        deck::start(&mut watch, &mut player);
        self.spare = Some(Deck { watch, player });
    }

    pub(crate) fn forget_talk(&mut self) {
        let signed_in = self.chat.signed_in;
        self.chat = ChatScreen {
            signed_in,
            ..ChatScreen::default()
        };
    }

    pub(crate) fn drive_scrub(&mut self, dt: f32) {
        let r = &self.ui.responses;
        let seek = r.get(stream_page::seek());
        let Some(w) = self.watch.as_mut() else {
            return;
        };
        if seek.changed {
            w.scrub = Some(Scrub {
                share: seek.value,
                quiet: 0.0,
            });
            return;
        }
        let Some(s) = w.scrub.as_mut() else { return };
        s.quiet += dt;
        if seek.pressed || s.quiet < SCRUB_QUIET_SECS {
            return;
        }
        let share = s.share;
        w.scrub = None;
        let total = w.state.total.unwrap_or(Duration::ZERO);
        self.send(PlayEvent::Seek(total.mul_f32(share)));
    }

    pub(crate) fn drive_clip(&mut self, dt: f32) {
        if let Some(reel) = self.reel.as_mut() {
            reel.tick(dt);
        }
        self.drive_follow();
        let Some(video) = self.clip().cloned() else {
            return;
        };
        let r = &self.ui.responses;
        let hit = |id: Id| r.acted(id);
        let surface = hit(shorts_page::surface(0)) || hit(shorts_page::surface(1));
        let doubled = [0, 1].map(|k| r.double_clicked(shorts_page::surface(k)));
        let turns = [false, true].map(|down| hit(shorts_page::turn(down)));
        let leave = hit(shorts_page::back());
        let like = hit(shorts_page::like());
        let wants_in = hit(chat_screen::emoji_button()) && !self.chat.signed_in;
        let toggles = [
            hit(shorts_page::talk()),
            hit(shorts_page::close()) || r.cancelled(shorts_page::sheet()),
            hit(shorts_page::caption()),
        ];
        let acts: Vec<(Act, Subject)> = comments::of(&self.view, &video)
            .into_iter()
            .enumerate()
            .flat_map(|(i, e)| ACTS.map(|act| (i, act, e)))
            .filter(|(i, act, _)| hit(comments::act(*i, *act)))
            .map(|(_, act, e)| (act, Subject::of(e)))
            .collect();
        if let Some(reel) = self.reel.as_mut() {
            reel.comments = (reel.comments ^ toggles[0]) && !toggles[1];
            reel.caption ^= toggles[2];
        }
        if surface {
            self.toggle_playing();
        }
        if let Some(w) = self.watch.as_mut() {
            w.full_screen ^= doubled.contains(&true) && !w.touched;
        }
        if turns[0] || turns[1] {
            self.turn(if turns[1] { 1 } else { -1 }, true);
        }
        if like {
            self.like(&Subject::video(&video));
        }
        for (act, about) in acts {
            match act {
                Act::Zap => {
                    self.chat.zap.to = Some(about);
                    self.chat.zap.open = true;
                    self.chat.zap.state = ZapState::Choose;
                }
                Act::Like => self.like(&about),
                Act::Repost => self.act_signed_in(ChatIntent::Repost {
                    id: about.id,
                    author: about.author,
                }),
            }
        }
        if wants_in {
            self.ask_sign_in();
        }
        if leave {
            self.leave_reel();
        }
    }

    fn drive_follow(&mut self) {
        if !self.ui.responses.acted(stream_page::follow()) {
            return;
        }
        let host = match &self.shell.page {
            Page::Stream(id) => self
                .view
                .streams
                .iter()
                .find(|s| &s.id == id)
                .map(|s| s.host.clone()),
            _ => self.clip().map(|v| v.host.clone()),
        };
        let Some(key) = host else { return };
        let follows = &self.view.social.follows;
        let intent = ChatIntent::Follow {
            on: !follows.contains(&key),
            known: follows.len(),
            key,
        };
        self.act_signed_in(intent);
    }

    fn like(&mut self, about: &Subject) {
        let me = self.view.social.viewer.clone();
        let echo = self.view.social.talk.echo(&[&about.id, &about.key]);
        if me.is_some_and(|me| echo.likes.contains(&me)) {
            return;
        }
        self.act_signed_in(ChatIntent::React {
            id: about.id.clone(),
            author: about.author.clone(),
            content: LIKE.to_string(),
        });
    }

    fn act_signed_in(&mut self, intent: ChatIntent) {
        if self.chat.signed_in {
            self.chat.intents.push(intent);
        } else {
            self.ask_sign_in();
        }
    }

    pub(crate) fn ask_sign_in(&mut self) {
        self.account.notice.clear();
        self.account.login.show(Step::Welcome);
    }

    pub(crate) fn hold_unsigned_comment(&mut self) {
        if self.shell.page.clip().is_none() || self.chat.signed_in {
            return;
        }
        let held = self.chat.intents.len();
        self.chat
            .intents
            .retain(|i| !matches!(i, ChatIntent::Send(_)));
        if self.chat.intents.len() < held {
            self.chat.clear_composer = false;
            self.ask_sign_in();
        }
    }

    fn leave_reel(&mut self) {
        if self.nav.pop() {
            self.show_previous();
        } else {
            self.open(Page::Shorts);
        }
    }
}
