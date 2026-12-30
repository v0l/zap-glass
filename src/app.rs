use std::path::Path;
use std::sync::{Arc, Weak};

use anyhow::Result;
use glasswork::core::SizeClass;
use glasswork::core::input::{Event, KeyName, Point};
use glasswork::core::nav::NavStack;
use glasswork::core::text_field::TextState;
use glasswork::core::text_field::{Edit, TextField};
use glasswork::core::text_focus::{KeyboardHint, KeyboardRequest};
use glasswork::render::image_out::write_png;
use glasswork::widgets::{
    BackKind, FrameInfo, Id, Kind, Look, Measurer, Query, Responses, Tree, Ui, replay_ops_with,
};
use glasswork::{Color, Gpu, Painter, Rect, Renderer, Scale};

use crate::account_screen::{
    ABOUT_FIELD, AccountScreen, CHECKED_FIELDS, PROFILE_LIMITS, profile_field, profile_texts,
};
use crate::arrival::{Arrival, Report};
use crate::artwork::{Artwork, Paints, load_fonts};
use crate::chat::{ChatLog, Scope};
use crate::chat_net::ChatFeed;
use crate::chat_screen::{self, ChatIntent, ChatScreen};
use crate::clips::scroll_of;
use crate::config::{
    AGE_SETTING, ConfigStore, LANGUAGE_SETTING, LIST_SETTINGS, MUTED_SETTING, SPEED_SETTING,
    VOLUME_SETTING,
};
use crate::deck::{self, Deck};
use crate::emoji_picker;
use crate::history;
use crate::i18n::{Translator, msg};
use crate::images::ImageStore;
use crate::list_controls::list_search;
use crate::listing::ListFilter;
use crate::loader::{Loader, Need, Setup};
use crate::login_screen::{Step, bunker_field, name_field, nsec_field};
use crate::lumina::LuminaPlayer;
use crate::model::{RawEvent, Stream};
use crate::player_state::{Event as PlayEvent, SPEED_STEP, Sound, snap_speed, speed_presets};
use crate::preview::{self, Preview};
use crate::profile_check::FieldError;
use crate::screen::{Page, Pane, Shell, Thumb, ThumbLayer, ThumbSource, View, list};
use crate::session::{ChatContext, Controller};
use crate::share::{self, Share, ShareIntent};
use crate::shorts_page::{self, Reel};
use crate::stream_page::{self, Watch};
use crate::talk::Subject;
use formatjs_intl::MessageDescriptor;
use glasswork::ui::{ToastConfig, ToastStack};

pub fn scale_for(width_px: f32, height_px: f32, factor: f32) -> Scale {
    let factor = if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    };
    Scale {
        factor,
        width_dp: width_px.max(1.0) / factor,
        height_dp: height_px.max(1.0) / factor,
    }
}

pub fn look_named(theme: &str) -> Look {
    match theme {
        "daylight" => Look::flat(),
        "cinema" => Look::cinema(),
        _ => crate::theme::app_look(),
    }
}

pub type UrlOpener = Box<dyn FnMut(&str) -> anyhow::Result<()>>;

pub struct App {
    pub ui: Ui,
    pub nav: NavStack<Page>,
    leave: bool,
    full_screen_asked: bool,
    pointer: Option<glasswork::core::input::Point>,
    artwork: Artwork,
    preview: Preview,
    clip_paused: bool,
    pub shell: Shell,
    pub view: View,
    pub thumbs: Vec<Thumb>,
    pub images: Option<ImageStore>,
    pub account: AccountScreen,
    pub settings: Option<std::rc::Rc<dyn ConfigStore>>,
    profile_shown: bool,
    age_saved: bool,
    pub(crate) sound: Sound,
    saved_sound: Sound,
    saved_lists: [ListFilter; 2],
    speed: f32,
    saved_speed: f32,
    pub live: crate::live_screen::LiveScreen,
    pub providers: crate::providers_page::ProvidersScreen,
    pub open_url: UrlOpener,
    toasts: ToastStack,
    pub controller: Option<Controller>,
    pub watch: Option<Watch>,
    pub chat: ChatScreen,
    pub share: Share,
    pub chat_feed: Option<ChatFeed>,
    chat_stream: Option<String>,
    pub player: Option<LuminaPlayer>,
    pub reel: Option<Reel>,
    pub spare: Option<Deck>,
    pub(crate) decodes: Vec<&'static str>,
    pub loader: Option<Loader>,
    image_cache: Option<(std::path::PathBuf, std::time::Duration)>,
    sources: Option<(std::time::Duration, crate::event_cache::EventCache)>,
    player_failed: bool,
    gpu: Option<Weak<Gpu>>,
    pub canned: Option<Canned>,
    canned_tex: Option<(glasswork::render::TextureId, (u32, u32))>,
    wake: Option<crate::wake::Wake>,
    arrival: Option<Arrival>,
    arrived: Option<Report>,
    built: Option<Page>,
}

struct Screen<'a> {
    area: Rect,
    seen: Rect,
    player: Option<&'a LuminaPlayer>,
}

pub struct Canned {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Canned {
    pub fn gradient(w: u32, h: u32) -> Canned {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.extend([
                    (x * 255 / w.max(1)) as u8,
                    (y * 255 / h.max(1)) as u8,
                    160,
                    255,
                ]);
            }
        }
        Canned { w, h, rgba }
    }
}

fn open_in_browser(url: &str) -> anyhow::Result<()> {
    webbrowser::open(url)?;
    tracing::info!(url, "link opened");
    Ok(())
}

impl App {
    pub fn new(look: Look, scale: Scale) -> App {
        App::with_view(look, scale, Page::Home, Vec::new(), 0)
    }

    pub fn with_view(look: Look, scale: Scale, page: Page, streams: Vec<Stream>, now: u64) -> App {
        let mut view = View::new(page.clone(), streams, now);
        view.theme = look.theme;
        let mut app = App {
            ui: Ui::new(look, scale),
            nav: history::start(&page),
            leave: false,
            full_screen_asked: false,
            pointer: None,
            artwork: Artwork::default(),
            preview: Preview::default(),
            clip_paused: false,
            shell: Shell::new(page),
            view,
            thumbs: Vec::new(),
            images: None,
            account: AccountScreen::default(),
            settings: None,
            profile_shown: false,
            age_saved: false,
            sound: Sound::default(),
            saved_sound: Sound::default(),
            saved_lists: Default::default(),
            speed: 1.0,
            saved_speed: 1.0,
            live: crate::live_screen::LiveScreen::default(),
            providers: Default::default(),
            open_url: Box::new(open_in_browser),
            toasts: ToastStack::new(&look.theme, ToastConfig::default()),
            controller: None,
            watch: None,
            chat: ChatScreen::default(),
            share: Share::default(),
            chat_feed: None,
            chat_stream: None,
            player: None,
            reel: None,
            spare: None,
            decodes: crate::lumina::decodes(),
            loader: None,
            image_cache: None,
            sources: None,
            player_failed: false,
            gpu: None,
            canned: None,
            canned_tex: None,
            wake: None,
            arrival: None,
            arrived: None,
            built: None,
        };
        app.show_search_term();
        app
    }

    fn show_search_term(&mut self) {
        if let Page::Search(term) = &self.shell.page {
            for id in [crate::screen::search_field(), crate::screen::page_search()] {
                self.ui.field_mut(id).set_text(term);
            }
        }
    }

    pub fn attach(&mut self, controller: Controller) {
        self.account.session = controller.session_view();
        self.account.wallet = controller.has_wallet();
        if self.account.session.is_some() {
            self.account
                .intents
                .push(crate::account_screen::Intent::Reload);
        }
        self.sources
            .get_or_insert((controller.relay_wait(), controller.cache.clone()));
        self.controller = Some(controller);
    }

    pub fn show_qr(&mut self, text: &str) {
        self.account.login.qr = Some(text.to_string());
    }

    fn forget_login_fields(&mut self) {
        if self.account.login.open {
            return;
        }
        for id in [nsec_field(), bunker_field(), name_field()] {
            if !self.ui.field_text(id).is_empty() {
                self.ui.field_mut(id).set_text("");
            }
        }
    }

    fn follow_qr(&mut self) {
        let wanted = self.account.login.wants_qr() && self.account.session.is_none();
        let Some(c) = &self.controller else { return };
        let login = &mut self.account.login;
        if wanted && login.qr.is_none() && !login.qr_dismissed {
            login.qr = c.start_qr();
            login.qr_dismissed = login.qr.is_none();
        } else if !wanted && login.qr.is_some() {
            c.cancel_qr();
            login.qr = None;
        } else if !wanted {
            login.qr_dismissed = false;
        }
    }

    fn viewer_key(&self) -> Option<String> {
        self.account
            .session
            .as_ref()
            .and_then(|s| nostr::key::PublicKey::parse(&s.npub).ok())
            .map(|k| k.to_hex())
    }

    pub fn use_settings(&mut self, store: std::rc::Rc<dyn ConfigStore>) -> anyhow::Result<()> {
        let speed = crate::config::get_effective(store.as_ref(), SPEED_SETTING)?;
        self.speed = crate::config::parse_speed(&speed)?;
        self.saved_speed = self.speed;
        let answer = crate::config::get_effective(store.as_ref(), AGE_SETTING)?;
        self.view.grown_up = answer == "true";
        self.age_saved = self.view.grown_up;
        let wanted = crate::config::get_effective(store.as_ref(), LANGUAGE_SETTING)?;
        self.sound = Sound {
            muted: crate::config::get_effective(store.as_ref(), MUTED_SETTING)? == "true",
            volume: crate::config::get_effective(store.as_ref(), VOLUME_SETTING)?.parse()?,
        };
        self.saved_sound = self.sound;
        for (shorts, key) in [false, true].into_iter().zip(LIST_SETTINGS) {
            let Some(text) = store.get(key)? else {
                continue;
            };
            let filter = ListFilter::parse(&text).unwrap_or_else(|e| {
                tracing::error!("reading {key}: {e}");
                ListFilter::default()
            });
            self.ui
                .field_mut(list_search(shorts))
                .set_text(&filter.search);
            *self.shell.lists.of_mut(shorts) = filter.clone();
            self.saved_lists[usize::from(shorts)] = filter;
        }
        self.settings = Some(store);
        if wanted == crate::i18n::SYSTEM {
            let system = crate::i18n::system_code();
            let found = crate::i18n::find(&system).map_or(crate::i18n::DEFAULT, |l| l.code);
            tracing::info!(system, chosen = found, "language from the system");
            self.set_language(found);
        } else {
            self.set_language(&wanted);
        }
        Ok(())
    }

    pub fn language(&self) -> &'static str {
        self.view.tr.language.code
    }

    pub fn set_translator(&mut self, translator: Translator) {
        tracing::info!(language = translator.language.code, "language set");
        self.view.tr = translator;
    }

    pub fn set_language(&mut self, code: &str) {
        match Translator::new(code) {
            Ok(translator) => self.set_translator(translator),
            Err(e) => {
                tracing::error!("language not changed: {e:#}");
                self.say_failed(msg::LANGUAGE_NOT_CHANGED, &e);
            }
        }
    }

    fn say_failed(&mut self, what: MessageDescriptor, why: &dyn std::fmt::Display) {
        let why = format!("{why:#}");
        let said = self.view.tr.with(what, &[("e", &why)]);
        self.toasts.say(said);
    }

    fn open_outside(&mut self, url: &str) {
        if let Err(e) = (self.open_url)(url) {
            tracing::error!(url, "link not opened: {e:#}");
            self.say_failed(msg::BROWSER_NOT_OPENED, &e);
        }
    }

    fn pick_language(&mut self) {
        let Some(code) = self.shell.language_pick.take() else {
            return;
        };
        self.set_language(code);
        if let Some(store) = &self.settings
            && let Err(e) = store.set(LANGUAGE_SETTING, code)
        {
            tracing::error!("saving the language: {e:#}");
            self.say_failed(msg::LANGUAGE_NOT_SAVED, &e);
        }
    }

    fn save_speed(&mut self) {
        if self.speed == self.saved_speed {
            return;
        }
        self.saved_speed = self.speed;
        if let Some(store) = &self.settings
            && let Err(e) = store.set(SPEED_SETTING, &self.speed.to_string())
        {
            tracing::error!("saving the playback speed: {e:#}");
        }
        tracing::info!(speed = self.speed, "playback speed picked");
    }

    fn save_age_answer(&mut self) {
        if !self.view.grown_up || self.age_saved {
            return;
        }
        self.age_saved = true;
        if let Some(store) = &self.settings
            && let Err(e) = store.set(AGE_SETTING, "true")
        {
            tracing::error!("saving the content warning answer: {e:#}");
        }
    }

    fn save_sound(&mut self) {
        if self.sound == self.saved_sound || self.ui.responses.get(stream_page::volume()).pressed {
            return;
        }
        self.saved_sound = self.sound;
        let Sound { muted, volume } = self.sound;
        let Some(store) = &self.settings else { return };
        let saved = store
            .set(MUTED_SETTING, &muted.to_string())
            .and_then(|()| store.set(VOLUME_SETTING, &volume.to_string()));
        match saved {
            Ok(()) => tracing::info!(muted, volume, "player sound saved"),
            Err(e) => tracing::error!("saving the player sound: {e:#}"),
        }
    }

    pub(crate) fn new_watch(&self, id: &str) -> Watch {
        let mut watch = Watch::new(id);
        self.sound.give(&mut watch.state);
        watch
    }

    fn save_lists(&mut self) {
        for (shorts, key) in [false, true].into_iter().zip(LIST_SETTINGS) {
            let filter = self.shell.lists.of(shorts);
            if *filter == self.saved_lists[usize::from(shorts)] {
                continue;
            }
            self.saved_lists[usize::from(shorts)] = filter.clone();
            if let Some(store) = &self.settings
                && let Err(e) = store.set(key, &filter.to_text())
            {
                tracing::error!("saving {key}: {e:#}");
            }
        }
    }

    fn own_picture(&self) -> Option<String> {
        let set = &self.account.profile.picture;
        if crate::chat::safe_image_url(set) {
            return Some(set.clone());
        }
        let key = self
            .viewer_key()
            .or_else(|| self.view.social.viewer.clone())?;
        Some(self.view.social.face(&key))
    }

    fn sync_account(&mut self) {
        if std::mem::take(&mut self.account.accent_picked) {
            let accent = self.account.accent.clone();
            self.set_accent(&accent);
            tracing::info!(accent, "accent colour picked");
            if let Some(store) = &self.settings
                && let Err(e) = store.set("ui.accent", &accent)
            {
                tracing::error!("saving the accent colour: {e:#}");
                self.account.notice = format!("Could not save the colour: {e:#}");
            }
        }
        self.fill_signup_fields();
        let shown = self.shell.page == Page::AccountProfile && self.account.session.is_some();
        let fill = self.account.fill.take().is_some();
        if shown && (fill || !self.profile_shown) {
            let texts = profile_texts(&self.account.profile);
            for (i, (text, limit)) in texts.into_iter().zip(PROFILE_LIMITS).enumerate() {
                let field = self.ui.field_mut(profile_field(i));
                *field = TextField::new(limit);
                field.set_multiline(i == ABOUT_FIELD);
                field.set_text(text);
            }
        }
        self.profile_shown = shown;
        if shown {
            for (field, at) in CHECKED_FIELDS {
                let text = self.lowercase_field(profile_field(at));
                self.account.watch(field, &text);
            }
        } else {
            self.account.unwatch();
        }
    }

    fn fill_signup_fields(&mut self) {
        let login = &self.account.login;
        if !login.open {
            self.account.login.filled = None;
            return;
        }
        let step = login.step;
        if login.filled == Some(step) {
            return;
        }
        match step {
            Step::Signup => {
                let name = self.account.profile.name.clone();
                self.ui.field_mut(name_field()).set_text(&name);
            }
            Step::Wallet => {
                let address = match login.address.clone() {
                    Some(address) => address,
                    None => {
                        let Some(session) = &self.account.session else {
                            return;
                        };
                        let key = match nostr::key::PublicKey::parse(&session.npub) {
                            Ok(key) => key.to_hex(),
                            Err(e) => {
                                tracing::error!("reading the new public key: {e}");
                                return;
                            }
                        };
                        self.account
                            .intents
                            .push(crate::account_screen::Intent::SignupBalance);
                        format!("{key}@{}", crate::share::web_host())
                    }
                };
                self.ui
                    .field_mut(crate::login_screen::address_field())
                    .set_text(&address);
                self.account.login.address = Some(address);
            }
            _ => {}
        }
        self.account.login.filled = Some(step);
    }

    fn lowercase_field(&mut self, id: Id) -> String {
        let text = self.ui.field_text(id).to_string();
        let lower = text.to_lowercase();
        if lower != text {
            let field = self.ui.field_mut(id);
            let index = field.caret();
            field.set_text(&lower);
            field.apply(Edit::Caret {
                index,
                extend: false,
            });
        }
        lower
    }

    pub fn sign_in_still(&mut self, viewer: Option<&str>) {
        let signs_in = matches!(
            self.shell.page,
            Page::Account | Page::AccountProfile | Page::Widgets | Page::Live | Page::Upload
        );
        if signs_in && let Some(key) = viewer.and_then(|v| nostr::key::PublicKey::parse(v).ok()) {
            if self.shell.page == Page::Live {
                self.live.show_new_account();
            }
            self.account.session = Some(crate::account_screen::SessionView {
                method: "local".to_string(),
                npub: crate::auth::npub(&key),
            });
        }
    }

    pub fn set_accent(&mut self, accent: &str) {
        match crate::theme::accented_look(accent) {
            Ok(look) => {
                self.account.accent = accent.to_string();
                self.ui.look = look;
            }
            Err(e) => tracing::error!(accent, "accent colour not applied: {e}"),
        }
    }

    pub fn preview_opens(&self) -> usize {
        self.preview.opens()
    }

    pub fn clip_paused(&self) -> bool {
        self.clip_paused
    }

    pub fn page(&self) -> &Page {
        &self.shell.page
    }

    pub fn open(&mut self, page: Page) {
        let left = self.scrolled();
        let moved = self.nav.current() != &page;
        history::visit(&mut self.nav, &page, left);
        let at = if moved {
            history::left_at(&self.nav)
        } else {
            0.0
        };
        self.ui.start_scroll(scroll_of(&page), at);
        self.shell.page = page.clone();
        self.view.page = page;
        self.arrival = Some(Arrival::start(self.view.page.name(), "open"));
    }

    pub fn take_arrival(&mut self) -> Option<Report> {
        self.arrived.take()
    }

    pub fn pending_arrival(&self) -> Option<Report> {
        self.arrival.as_ref().map(Arrival::so_far)
    }

    pub fn offset(&self) -> f32 {
        self.scrolled()
    }

    pub fn scroll_down(&mut self, by: f32) {
        let to = self.scrolled() + by;
        self.ui.start_scroll(scroll_of(&self.shell.page), to);
    }

    pub fn first_video(&self, short: bool) -> Option<String> {
        self.view
            .social
            .videos
            .iter()
            .find(|v| v.short == short)
            .map(|v| v.key.clone())
    }

    pub fn texture_bytes(&self) -> usize {
        self.images.as_ref().map_or(0, |i| i.bytes())
    }

    fn scrolled(&self) -> f32 {
        self.ui.offset(scroll_of(&self.shell.page))
    }

    fn full_screen(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| w.full_screen)
    }

    pub fn take_fullscreen(&mut self) -> Option<bool> {
        let want = self.full_screen();
        if want == self.full_screen_asked {
            return None;
        }
        self.full_screen_asked = want;
        tracing::info!(full_screen = want, "asking the window");
        Some(want)
    }

    pub fn fullscreen_changed(&mut self, on: bool) {
        if on || !self.full_screen_asked {
            return;
        }
        tracing::info!("the system left full screen");
        self.full_screen_asked = false;
        if let Some(w) = self.watch.as_mut() {
            w.full_screen = false;
        }
    }

    pub fn take_leave(&mut self) -> bool {
        std::mem::take(&mut self.leave)
    }

    pub fn set_wake(&mut self, wake: crate::wake::Wake) {
        if let Some(f) = &self.chat_feed {
            f.set_wake(wake.clone());
        }
        if let Some(l) = &self.loader {
            l.set_wake(wake.clone());
        }
        if let Some(i) = &self.images
            && let Some(slot) = i.wake_slot()
        {
            slot.set(wake.clone());
        }
        if let Some(p) = &self.player {
            p.wake_slot().set(wake.clone());
        }
        if let Some(c) = &self.controller {
            c.set_wake(wake.clone());
        }
        self.wake = Some(wake);
    }

    pub fn needs_redraw(&self) -> bool {
        if self.ui.needs_redraw() || !self.toasts.is_empty() {
            return true;
        }
        if self.built.as_ref().is_some_and(|p| p != &self.shell.page) {
            return true;
        }
        if self.view.grown_up && self.ui.hovered() != self.view.hovered {
            return true;
        }
        if self.watch.as_ref().is_some_and(|w| w.state.active()) {
            return true;
        }
        if self.watch.as_ref().is_some_and(|w| w.scrub.is_some())
            || self.reel.as_ref().is_some_and(|r| r.flash.is_some())
            || self.spare.as_ref().is_some_and(|d| d.player.needs_tick())
        {
            return true;
        }
        if self.preview.needs_tick() {
            return true;
        }
        if self.shell.page == Page::Live
            && self.live.status == crate::model::Status::Live
            && crate::loader::unix_now() != self.view.now
        {
            return true;
        }
        self.player.as_ref().is_some_and(|p| p.needs_tick())
    }

    pub(crate) fn show_previous(&mut self) {
        self.nav.drain_events();
        let page = self.nav.current().clone();
        tracing::info!(page = page.name(), depth = self.nav.depth(), "back");
        self.ui
            .start_scroll(scroll_of(&page), history::left_at(&self.nav));
        self.shell.page = page.clone();
        self.view.page = page;
        self.show_search_term();
        self.arrival = Some(Arrival::start(self.view.page.name(), "back"));
    }

    fn follow_history(&mut self, back: Option<BackKind>, left: f32) {
        match back {
            Some(BackKind::Popped) => return self.show_previous(),
            Some(BackKind::Exit) => {
                tracing::info!(page = self.shell.page.name(), "back leaves the app");
                self.leave = true;
            }
            _ => {}
        }
        if self.nav.current() != &self.shell.page {
            history::visit(&mut self.nav, &self.shell.page, left);
            self.ui
                .start_scroll(scroll_of(&self.shell.page), history::left_at(&self.nav));
            self.arrival = Some(Arrival::start(self.shell.page.name(), "tap"));
        }
    }

    fn dismiss_player_menus(&mut self, events: Vec<Event>) -> Vec<Event> {
        let at = events.iter().fold(self.pointer, |at, e| match e {
            Event::PointerMoved(p) => Some(*p),
            _ => at,
        });
        self.pointer = at;
        let Some(w) = self
            .watch
            .as_mut()
            .filter(|w| w.quality_menu_open() || w.speed_open)
        else {
            return events;
        };
        let parts = if w.speed_open {
            [stream_page::speed_list(), stream_page::speed()]
        } else {
            [stream_page::quality_list(), stream_page::quality()]
        };
        let inside = at.is_some_and(|p| {
            parts
                .iter()
                .any(|id| self.ui.responses.get(*id).rect.contains(p.x, p.y))
        });
        let escape = |e: &Event| {
            matches!(
                e,
                Event::Key {
                    key: KeyName::Escape,
                    ..
                }
            )
        };
        let escaped = events
            .iter()
            .any(|e| escape(e) && matches!(e, Event::Key { down: true, .. }));
        let pressed_outside = !inside
            && events
                .iter()
                .any(|e| matches!(e, Event::PointerButton { down: true, .. }));
        if escaped || pressed_outside {
            w.qualities_open = false;
            w.speed_open = false;
        }
        events
            .into_iter()
            .filter(|e| !(escaped && escape(e)))
            .collect()
    }

    fn take_in_page_back(&mut self, events: Vec<Event>) -> Vec<Event> {
        let covered = self.ui.text.keyboard_visible()
            || self.shell.flyout
            || self.chat.zap.open
            || self.share.menu
            || self.share.compose
            || self.chat.emoji.open
            || (self.shell.page == Page::Live && self.live.covered());
        let picker = matches!(self.shell.page, Page::Stream(_)) && self.chat.picker.is_some();
        let step = self.shell.page == Page::Live && self.live.step.previous() != self.live.step;
        let full_screen = self.watch.as_ref().is_some_and(|w| w.full_screen);
        let talk = self.talk_beside();
        if covered || !(picker || step || full_screen || talk) {
            return events;
        }
        let back = |e: &Event| {
            matches!(
                e,
                Event::Key {
                    key: KeyName::Escape,
                    ..
                }
            )
        };
        if events
            .iter()
            .any(|e| back(e) && matches!(e, Event::Key { down: true, .. }))
        {
            if picker {
                self.chat.picker = None;
            } else if let Some(w) = self.watch.as_mut().filter(|w| w.full_screen) {
                w.full_screen = false;
            } else if let Some(reel) = self.reel.as_mut().filter(|r| r.comments) {
                reel.comments = false;
            } else {
                self.live.go(self.live.step.previous());
            }
        }
        events.into_iter().filter(|e| !back(e)).collect()
    }

    pub fn resize(&mut self, scale: Scale) {
        self.ui.scale = scale;
    }

    pub fn keyboard_requests(&mut self) -> Vec<KeyboardRequest> {
        self.ui.text.drain_requests()
    }

    pub fn text_input(&self) -> Option<(KeyboardHint, TextState)> {
        self.ui.text_input()
    }

    pub fn set_safe_area(&mut self, insets_dp: [f32; 4]) {
        if self.ui.safe != insets_dp {
            tracing::info!(
                left = insets_dp[0],
                top = insets_dp[1],
                right = insets_dp[2],
                bottom = insets_dp[3],
                "safe area"
            );
        }
        self.ui.safe = insets_dp;
    }

    pub fn class(&self) -> SizeClass {
        self.ui.scale.size_class()
    }

    pub fn set_streams(&mut self, mut streams: Vec<Stream>) {
        let held: std::collections::BTreeMap<(&str, &str), &str> = self
            .view
            .streams
            .iter()
            .map(|s| ((s.author.as_str(), s.d.as_str()), s.id.as_str()))
            .collect();
        let opened = match &self.shell.page {
            Page::Stream(id) | Page::Summary(id) | Page::Popout(id) => Some(id.as_str()),
            _ => None,
        };
        for s in &mut streams {
            if opened != Some(s.id.as_str())
                && let Some(id) = held.get(&(s.author.as_str(), s.d.as_str()))
            {
                s.id = id.to_string();
            }
        }
        self.view.streams = streams;
        self.view.loading = false;
    }

    pub fn load(&mut self, setup: Setup, image_cache: std::path::PathBuf) -> Result<()> {
        self.image_cache = Some((image_cache, setup.wait));
        self.sources = Some((setup.wait, setup.cache.clone()));
        let loader = Loader::start(setup)?;
        if let Some(w) = &self.wake {
            loader.set_wake(w.clone());
        }
        self.loader = Some(loader);
        self.view.loading = true;
        Ok(())
    }

    pub fn drive(&mut self, events: &[Event], dt: f32, r: &mut Renderer) -> FrameInfo {
        self.adopt_gpu(r);
        load_fonts(&mut r.text);
        self.ensure_player(&r.gpu);
        if self.images.is_none()
            && let Some((dir, wait)) = &self.image_cache
        {
            self.images = Some(ImageStore::fetching(dir, r, *wait));
            if let Some(w) = &self.wake
                && let Some(slot) = self.images.as_ref().and_then(|i| i.wake_slot())
            {
                slot.set(w.clone());
            }
        }
        let info = self.frame(events, dt, r);
        self.preload(&r.gpu);
        self.follow_preview(&r.gpu);
        info
    }

    fn follow_preview(&mut self, gpu: &Arc<Gpu>) {
        let hero = matches!(self.shell.page, Page::Home | Page::Streams);
        let featured = self.view.featured().and_then(|s| s.streaming);
        let ambient = hero || self.shell.page == Page::Upload;
        let url = if self.shell.page == Page::Upload {
            self.shell.upload.video_url().map(str::to_string)
        } else {
            let mut url = preview::wanted(featured.as_deref(), hero, self.ui.reduced);
            let open = self.preview.url().map(str::to_string);
            if self.view.settling && url.is_some() {
                url = open.as_deref();
            }
            url.map(str::to_string)
                .or_else(|| self.playing_clip().map(|c| c.url.clone()))
        };
        self.preview
            .follow(url.as_deref(), gpu, self.wake.as_ref(), ambient, self.sound);
        if !ambient {
            self.preview.set_paused(self.clip_paused);
        }
    }

    fn playing_clip(&self) -> Option<&crate::browse::Clip> {
        let Page::Profile(who) = &self.shell.page else {
            return None;
        };
        let tab = if self.shell.profile_tab.0 == *who {
            self.shell.profile_tab.1
        } else {
            0
        };
        (tab == 2)
            .then(|| {
                self.view
                    .clip_playing
                    .and_then(|i| self.view.social.clips_of(who).nth(i))
            })
            .flatten()
    }

    fn preview_px(&self) -> Option<(Rect, Rect)> {
        if !self.preview.has_picture() {
            return None;
        }
        let id = match self.view.page {
            Page::Home | Page::Streams => crate::screen::featured(),
            Page::Upload => crate::upload_page::drop_box(),
            _ => crate::profile_page::clip_card(self.view.clip_playing?),
        };
        let area = self.node_px(id);
        if area.w <= 0.0 {
            return None;
        }
        let card = Rect::new(
            area.x.round(),
            area.y.round(),
            area.w.round(),
            area.h.round(),
        );
        let seen = card.intersect(&self.clip_px(list()).intersect(&self.node_px(list()))?)?;
        Some((card, seen))
    }

    fn node_px(&self, id: Id) -> Rect {
        let c = self.node_rect(id);
        let k = self.ui.scale.factor;
        Rect::new(c.x * k, c.y * k, c.w * k, c.h * k)
    }

    fn adopt_gpu(&mut self, r: &Renderer) {
        let held = self.gpu.replace(Arc::downgrade(&r.gpu));
        if held.is_none_or(|g| g.as_ptr() == Arc::as_ptr(&r.gpu)) {
            return;
        }
        tracing::info!("new graphics device, uploading textures again");
        if let Some(images) = self.images.as_mut() {
            images.rebind(r);
        }
        self.canned_tex = None;
        self.artwork = Artwork::default();
        self.preview.rebind();
        self.player_failed = false;
        self.spare = None;
        if let Some(p) = self.player.as_mut()
            && let Err(e) = p.rebind(r.gpu.clone())
        {
            tracing::error!(reason = %e, "player unavailable on the new device");
            self.player = None;
            self.player_failed = true;
        }
    }

    fn drive_loader(&mut self) {
        let viewer = self.viewer_key();
        let need = if self.shows_providers() {
            Need::Providers
        } else {
            Need::of(&self.shell.page)
        };
        let Some(loader) = self.loader.as_mut() else {
            return;
        };
        loader.set_viewer(viewer);
        loader.need(need.clone());
        if let Some(s) = loader.poll().cloned() {
            self.view.now = s.now;
            self.set_streams(s.streams);
            self.set_social(s.social);
        }
        if matches!(self.shell.page, Page::Stream(_) | Page::Live) {
            self.view.now = crate::loader::unix_now();
        }
        if let Some(loader) = &self.loader {
            let s = loader.latest();
            self.view.loading = s.loading(&need);
            self.view.settling = s.featured_settling();
            self.view.failures = s.failures(&need);
            self.view.unreachable = s.all_failed(&need);
        }
    }

    pub fn set_social(&mut self, social: crate::browse::Social) {
        self.view.social = social;
    }

    pub fn tile_width_dp(&self) -> f32 {
        let class = self.class();
        let w = self.ui.scale.width_dp;
        let rail = crate::home::side_width(&self.view);
        let content = (w - rail).min(crate::screen::CONTENT_MAX_DP);
        let pad = 2.0 * 16.0;
        let gap = 12.0;
        let cols = class.columns() as f32;
        ((content - pad - gap * (cols - 1.0)) / cols).max(60.0)
    }

    pub fn frame(&mut self, events: &[Event], dt: f32, meas: &mut dyn Measurer) -> FrameInfo {
        if let Some(w) = self.watch.as_mut() {
            let pointed = events.iter().any(|e| {
                matches!(
                    e,
                    Event::PointerMoved(_) | Event::PointerButton { .. } | Event::Touch { .. }
                )
            });
            for e in events {
                match e {
                    Event::Touch { .. } => w.touched = true,
                    Event::PointerButton { .. } | Event::Key { .. } => w.touched = false,
                    _ => {}
                }
            }
            w.idle_secs = if pointed { 0.0 } else { w.idle_secs + dt };
        }
        let events = self.take_suggestion_keys(events);
        let events = self.dismiss_player_menus(events);
        let events = self.take_player_keys(events);
        let left = self.scrolled();
        let events = &self.take_in_page_back(events);
        let class = self.class();
        let safe = self.ui.safe;
        self.view.size_dp = (
            (self.ui.scale.width_dp - safe[0] - safe[2]).max(0.0),
            (self.ui.scale.height_dp - safe[1] - safe[3]).max(0.0),
        );
        self.view.tile_w = self.tile_width_dp();
        self.view.keyboard_dp = self.ui.keyboard_raised().then_some(self.ui.safe[3]);
        self.drive_loader();
        self.follow_stream();
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
            if self.shell.page == Page::Live {
                c.pump_live(&mut self.live);
            }
            if self.shell.page == Page::Upload {
                let me = self.account.session.as_ref().map(|s| s.npub.as_str());
                c.pump_upload(&mut self.shell.upload, me);
            }
        }
        if let Some(key) = self.shell.upload.published.take() {
            self.open(Page::Video(key));
        }
        self.follow_qr();
        self.forget_login_fields();
        self.view.theme = self.ui.look.theme;
        self.chat.avatar_dp = self.view.theme.avatar_metrics().size;
        self.sync_account();
        for (id, text) in std::mem::take(&mut self.live.fill) {
            crate::dashboard_editor::fill_field(self.ui.field_mut(id), id, &text);
        }
        self.view.signed_in = self.view.social.signed_in || self.account.session.is_some();
        self.view.page = self.shell.page.clone();
        self.view.hovered = self.ui.hovered();
        self.view.avatar = self.own_picture();
        self.view.previewing = self.preview.has_picture();
        self.toasts.step(dt);
        self.view.toasts = self.toasts.views();
        let was = self.view.page.clone();
        let shell = &mut self.shell;
        let view = &mut self.view;
        let thumbs = &mut self.thumbs;
        let account = &mut self.account;
        let live = &mut self.live;
        let providers = &mut self.providers;
        let watch = self.watch.as_ref();
        let chat = &self.chat;
        let share = &self.share;
        let reel = self.reel.as_ref();
        let waiting = self.spare.as_ref().map(|d| &d.watch);
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            let mut pane = Pane {
                thumbs,
                account,
                live,
                providers,
                watch,
                chat: Some(chat),
                share: Some(share),
                reel,
                waiting,
            };
            shell.build(t, (r, q), class, view, &mut pane)
        };
        if let Some(a) = self.arrival.as_mut() {
            a.build();
        }
        self.built = Some(was.clone());
        let info = self.ui.frame(&mut self.nav, events, dt, meas, &mut build);
        self.save_age_answer();
        self.save_sound();
        self.save_lists();
        if self.shell.page != was {
            self.show_search_term();
        }
        self.follow_history(info.back, left);
        self.follow_turn();
        self.drive_providers();
        if let Some(page) = self.live.goto.take() {
            self.open(page);
        }
        self.pick_language();
        if let Some(link) = self.shell.open_link.take() {
            self.open_outside(&link);
        }
        if self.shell.page == Page::Live {
            if was != Page::Live {
                self.live.requested = false;
                self.live.modal = None;
            }
            self.live.tick(dt);
        }
        if let Some(link) = self.live.open_link.take() {
            self.open_outside(&link);
        }
        if let Some(event) = self.live.open_stream.take()
            && let Some(stream) = Stream::from_event(&event)
        {
            let id = stream.id.clone();
            self.view.streams.retain(|s| s.id != id);
            self.view.streams.push(stream);
            self.open(Page::Stream(id));
        }
        if std::mem::take(&mut self.live.leave) {
            self.open(Page::Home);
        }
        self.drive_clip(dt);
        self.drive_chat();
        self.drive_lists();
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.view.page = self.shell.page.clone();
        self.drive_scrub(dt);
        self.drive_player();
        info
    }

    fn drive_providers(&mut self) {
        if !self.shows_providers() {
            return;
        }
        self.providers.take();
        if let Some(url) = self.providers.chosen.take() {
            self.use_provider(&url);
        }
        if let Some(c) = &self.controller {
            c.pump_providers(&mut self.providers, &self.view.social.providers);
        }
        for coordinate in std::mem::take(&mut self.providers.intents) {
            self.providers.info.insert(
                coordinate,
                crate::providers_page::Info::Failed(crate::providers_page::NO_SIGNER.to_string()),
            );
        }
    }

    fn shows_providers(&self) -> bool {
        self.shell.page == Page::Providers
            || (self.shell.page == Page::Live && self.live.shows_providers())
    }

    fn use_provider(&mut self, url: &str) {
        let base = crate::providers_page::api_base(url);
        let base = match crate::config::parse_api_url(base) {
            Ok(base) => base,
            Err(e) => {
                tracing::warn!("provider not used: {e:#}");
                return;
            }
        };
        if let Some(store) = &self.settings
            && let Err(e) = store.set("live.api_url", &base)
        {
            tracing::error!("saving the stream provider: {e:#}");
        }
        if let Some(c) = &self.controller {
            c.use_live_api(&base);
        }
        tracing::info!(api = base, "stream provider picked");
        self.live.forget_account();
        self.providers.info.clear();
    }

    fn take_suggestion_keys(&mut self, events: &[Event]) -> Vec<Event> {
        let id = chat_screen::composer();
        let typing = self.ui.focus() == Some(id);
        let mut kept = Vec::with_capacity(events.len());
        for e in events {
            if typing
                && let Event::Key {
                    key, down, mods, ..
                } = e
                && !mods.ctrl
                && !mods.alt
                && !self.chat.suggest.items.is_empty()
                && matches!(
                    key,
                    KeyName::Up | KeyName::Down | KeyName::Enter | KeyName::Escape
                )
            {
                if *down {
                    let text = self.ui.field_text(id).to_string();
                    self.chat.suggestion_key(*key, &text);
                }
                continue;
            }
            kept.push(e.clone());
        }
        kept
    }

    fn drive_suggestions(&mut self) {
        let id = chat_screen::composer();
        if let Some(i) = self.chat.accept.take()
            && let Some((text, caret)) = self.chat.suggest.apply(self.ui.field_text(id), i)
        {
            let field = self.ui.field_mut(id);
            field.set_text(&text);
            field.apply(Edit::Caret {
                index: caret,
                extend: false,
            });
            self.ui.set_focus(id);
            self.ui.text.focus(id.0 as u64, KeyboardHint::Text);
        }
        let text = self.ui.field_text(id).to_string();
        let caret = if text.is_empty() {
            0
        } else {
            self.ui.field_mut(id).caret()
        };
        self.chat.offer(&text, caret);
    }

    fn drive_lists(&mut self) {
        let viewer = self.view.social.viewer.clone();
        let entered = self.view.lists.adopt(viewer.as_deref());
        if let (true, Some(c), Some(v)) = (entered, &self.controller, &viewer) {
            c.read_lists(v.clone());
        }
        if let Some(c) = &self.controller {
            for reply in c.list_replies() {
                if let crate::relations::Reply::Changed {
                    result: Ok(crate::lists::ListResult::Published { event, .. }),
                    ..
                } = &reply
                    && let Some(loader) = &self.loader
                {
                    loader.hold(crate::fetch::raw(event));
                }
                self.view.lists.take(reply);
            }
        }
        if self.chat.log.own_mutes != self.view.lists.mutes {
            self.chat.log.own_mutes = self.view.lists.mutes.clone();
        }
        if self.shell.page == Page::Live {
            self.drive_live_lists(viewer);
            return;
        }
        let Page::Profile(who) = &self.shell.page else {
            self.view.lists.problem = None;
            self.view.clip_playing = None;
            return;
        };
        if self.playing_clip().is_none() {
            self.view.clip_playing = None;
            self.clip_paused = false;
        }
        let clip = self
            .view
            .social
            .clips_of(who)
            .enumerate()
            .find(|(i, _)| {
                self.ui
                    .responses
                    .clicked(crate::profile_page::clip_card(*i))
            })
            .map(|(i, _)| i);
        if let Some(i) = clip {
            if self.view.clip_playing == Some(i) {
                self.clip_paused = !self.clip_paused;
                self.preview.set_paused(self.clip_paused);
            } else {
                self.view.clip_playing = Some(i);
                self.clip_paused = false;
            }
        }
        let loaded = &self.view.social.follows;
        let change = self.view.lists.clicked(&self.ui.responses, who, loaded);
        if let (Some(change), Some(c), Some(viewer)) = (change, &self.controller, viewer) {
            c.change_list(viewer, change);
        }
    }

    fn drive_live_lists(&mut self, viewer: Option<String>) {
        let r = &self.ui.responses;
        let clicked = crate::dashboard_live::chatters(&self.chat.log)
            .into_iter()
            .enumerate()
            .find(|(i, _)| r.clicked(crate::dashboard_live::mute_chatter(*i)));
        let change = match clicked {
            Some((_, who)) => self.view.lists.toggle_mute(&who),
            None => self.view.lists.clicked(r, "", &self.view.social.follows),
        };
        if let (Some(change), Some(c), Some(viewer)) = (change, &self.controller, viewer) {
            c.change_list(viewer, change);
        }
    }

    fn chat_context(&self, zap: bool) -> Option<ChatContext> {
        if let Page::Profile(key) = &self.shell.page {
            return Some(self.profile_context(key));
        }
        if let Some(video) = self.clip() {
            let about = match &self.chat.zap.to {
                Some(to) if zap => to.clone(),
                _ => Subject::video(video),
            };
            return Some(ChatContext {
                about: Some(about.clone()),
                emoji: self.chat.log.emoji_pool(),
                ..self.profile_context(&about.author)
            });
        }
        let id = self.chat_page()?;
        let s = self.stream_of(&id)?;
        let scope = Scope::of(s);
        let relays = self.chat_relays(s);
        let lud16 = self.chat.log.person(&s.host).and_then(|p| p.lud16.clone());
        Some(ChatContext {
            scope,
            relays,
            lud16,
            emoji: self.chat.log.emoji_pool(),
            about: None,
        })
    }

    fn profile_context(&self, key: &str) -> ChatContext {
        let live = crate::profile_page::live_stream(&self.view.streams, key);
        let scope = live.map_or_else(
            || Scope {
                coordinate: String::new(),
                host: key.to_string(),
                goal: None,
            },
            |s| Scope {
                host: key.to_string(),
                ..Scope::of(s)
            },
        );
        let relays = match live {
            Some(s) => self.chat_relays(s),
            None => self
                .controller
                .as_ref()
                .map(|c| c.relays().to_vec())
                .unwrap_or_default(),
        };
        let person = self.view.social.people.get(key);
        ChatContext {
            scope,
            relays,
            lud16: person.and_then(|p| p.lud16.clone()),
            emoji: Vec::new(),
            about: None,
        }
    }

    fn chat_relays(&self, s: &Stream) -> Vec<String> {
        if !s.relays.is_empty() {
            return s.relays.clone();
        }
        self.controller
            .as_ref()
            .map(|c| c.relays().to_vec())
            .unwrap_or_default()
    }

    fn chat_page(&self) -> Option<String> {
        match &self.shell.page {
            Page::Stream(id) | Page::Summary(id) | Page::Popout(id) => Some(id.clone()),
            Page::Live => self.live.current.as_ref().map(|c| c.coordinate.clone()),
            _ => None,
        }
    }

    fn stream_of(&self, id: &str) -> Option<&Stream> {
        if self.shell.page == Page::Live {
            let own = self.live.current.as_ref().map(|c| &c.stream);
            return own.filter(|s| s.id == id);
        }
        self.view.streams.iter().find(|s| s.id == id)
    }

    fn follow_chat(&mut self) {
        let id = self.chat_page();
        if id == self.chat_stream {
            return;
        }
        let found = id.as_ref().and_then(|id| self.stream_of(id).cloned());
        if id.is_some() && found.is_none() && self.chat_stream.is_none() {
            return;
        }
        self.chat_feed = None;
        self.chat = ChatScreen::default();
        self.chat_stream = found.as_ref().map(|s| s.id.clone());
        let (Some(id), Some(s)) = (id, found) else {
            return;
        };
        let relays = self.chat_relays(&s);
        if relays.is_empty() || s.author.chars().all(|c| c == '0') {
            return;
        }
        let viewer = self.controller.as_ref().and_then(|c| c.viewer_hex());
        let scope = Scope::of(&s);
        self.chat = ChatScreen {
            log: ChatLog::new(scope.clone()),
            stream: Some(id),
            ..ChatScreen::default()
        };
        let Some((wait, cache)) = self.sources.clone() else {
            return;
        };
        match ChatFeed::start(relays, scope, viewer, wait, cache) {
            Ok(f) => {
                if let Some(w) = &self.wake {
                    f.set_wake(w.clone());
                }
                self.chat_feed = Some(f);
            }
            Err(e) => tracing::error!("chat feed: {e:#}"),
        }
    }

    pub fn seed_chat(&mut self, events: &[RawEvent], signed_in: bool) {
        let Some(id) = self.chat_page() else {
            return;
        };
        let Some(s) = self.stream_of(&id).cloned() else {
            return;
        };
        let mut log = ChatLog::new(Scope::of(&s));
        log.ingest_all(events.iter());
        self.chat_stream = Some(id.clone());
        self.chat = ChatScreen {
            log,
            stream: Some(id),
            signed_in,
            ..ChatScreen::default()
        };
        self.chat.follow(&s, self.view.now);
    }

    fn drive_chat(&mut self) {
        self.follow_chat();
        let followed = self.chat_stream.as_ref();
        if let Some(s) = followed.and_then(|id| self.stream_of(id)).cloned()
            && self.chat_feed.is_some()
        {
            self.chat.follow(&s, self.view.now);
        }
        if let Some(f) = &self.chat_feed {
            for e in f.drain() {
                self.chat.log.ingest(&e);
            }
        }
        if let Some(c) = &self.controller {
            c.pump_chat(&mut self.chat);
        }
        if let Some(list) = self.chat.followed.take() {
            self.view.social.follows =
                crate::browse::follows_of(std::slice::from_ref(&list), &list.pubkey);
            if let Some(loader) = &self.loader {
                loader.hold(list);
            }
        }
        let ui = &self.ui;
        let field = |id: Id| ui.field_text(id).to_string();
        let picker_was_open = self.chat.emoji.open;
        self.chat.handle(&self.ui.responses, &field);
        self.hold_unsigned_comment();
        if matches!(self.shell.page, Page::Profile(_))
            && self.ui.responses.clicked(crate::profile_page::zap())
        {
            self.chat.zap.open = true;
            self.chat.zap.state = chat_screen::ZapState::Choose;
        }
        if self.chat.emoji.open && !picker_was_open {
            self.focus_picker_search();
        }
        self.drive_share();
        for (id, text) in std::mem::take(&mut self.chat.fill) {
            self.ui.field_mut(id).set_text(&text);
        }
        if std::mem::take(&mut self.chat.clear_composer) {
            self.ui.field_mut(chat_screen::composer()).clear();
        }
        self.drive_suggestions();
        let intents = std::mem::take(&mut self.chat.intents);
        for intent in intents {
            if let ChatIntent::Copy(text) = &intent {
                let note = self
                    .controller
                    .as_ref()
                    .map(|c| c.copy_text(text))
                    .unwrap_or_default();
                if !note.is_empty() {
                    self.chat.notice = note;
                }
                continue;
            }
            let zap = matches!(intent, ChatIntent::Zap { .. });
            if zap {
                self.chat.zap.state =
                    chat_screen::ZapState::Working("Preparing the zap".to_string());
            }
            if let (Some(c), Some(ctx)) = (&self.controller, self.chat_context(zap)) {
                c.chat_action(intent, ctx);
            }
        }
    }

    fn focus_picker_search(&mut self) {
        let id = emoji_picker::search();
        self.ui.set_focus(id);
        let hint = self.ui.field_mut(id).keyboard();
        self.ui.text.focus(id.0 as u64, hint);
    }

    fn drive_share(&mut self) {
        if !matches!(self.shell.page, Page::Stream(_) | Page::Live)
            && self.shell.page.clip().is_none()
        {
            self.share = Share::default();
            return;
        }
        let target = self.share_target();
        let message = self.ui.field_text(share::text()).to_string();
        self.share.handle(&self.ui.responses, &message, target);
        self.share.take_fill(&mut self.ui);
        for intent in std::mem::take(&mut self.share.intents) {
            let Some(c) = &self.controller else { continue };
            match intent {
                ShareIntent::OpenLink(url) => {
                    let note = c.open_link(&url);
                    if !note.is_empty() {
                        self.chat.notice = note;
                    }
                }
                ShareIntent::Broadcast {
                    text,
                    coordinate,
                    relays,
                } => c.broadcast(text, coordinate, relays),
            }
        }
    }

    fn share_target(&self) -> Option<share::Target> {
        if let Some(video) = self.clip() {
            return share::Target::of_video(video, self.viewer_key().as_deref());
        }
        if !matches!(self.shell.page, Page::Stream(_) | Page::Live) {
            return None;
        }
        let stream = self.stream_of(&self.chat_page()?)?;
        share::Target::of(stream, self.viewer_key().as_deref())
    }

    pub(crate) fn new_player(&self, gpu: &Arc<Gpu>) -> Result<LuminaPlayer, String> {
        let player = LuminaPlayer::new(gpu.clone())?;
        if let Some(w) = &self.wake {
            player.wake_slot().set(w.clone());
        }
        Ok(player)
    }

    pub fn ensure_player(&mut self, gpu: &Arc<Gpu>) {
        let plays = matches!(self.shell.page, Page::Stream(_))
            || self.shell.page.clip().is_some()
            || (self.shell.page == Page::Live && self.live.playing().is_some());
        if plays && self.player.is_none() && !self.player_failed {
            let made = self.new_player(gpu);
            open_once(&mut self.player, &mut self.player_failed, || made);
        }
    }

    fn follow_stream(&mut self) {
        self.follow_reel();
        let watched = match &self.shell.page {
            page if self.view.age_gated(page) => None,
            Page::Stream(id) => Some(id),
            Page::Live => self.live.playing().map(|c| &c.coordinate),
            page => page.clip().is_some().then(|| match page {
                Page::Video(key) | Page::Short(key) => key,
                _ => unreachable!(),
            }),
        };
        match watched.cloned() {
            Some(id) => {
                if self.watch.as_ref().is_none_or(|w| w.id != id) {
                    let mut watch = self.new_watch(&id);
                    watch.state.muted |= self.shell.page == Page::Live;
                    self.watch = Some(watch);
                    if self.shell.page.clip().is_some() {
                        self.forget_talk();
                    }
                    if let Some(p) = self.player.as_mut() {
                        p.close();
                    }
                }
            }
            None => {
                if self.watch.take().is_some() {
                    if let Some(p) = self.player.as_mut() {
                        p.close();
                    }
                    tracing::info!("stream page closed");
                }
            }
        }
    }

    pub fn send(&mut self, e: PlayEvent) {
        let Some(w) = self.watch.as_mut() else { return };
        let heard = matches!(e, PlayEvent::SetMuted(_) | PlayEvent::SetVolume(_));
        let fx = w.state.apply(e);
        if heard {
            self.sound = Sound::of(&w.state);
        }
        if let Some(p) = self.player.as_mut() {
            p.apply(fx);
        }
    }

    fn drive_player(&mut self) {
        let Some(id) = self.watch.as_ref().map(|w| w.id.clone()) else {
            return;
        };
        let r = &self.ui.responses;
        let mut sends = Vec::new();
        let (playing, muted, volume) = {
            let s = &self.watch.as_ref().unwrap().state;
            (
                matches!(
                    s.phase,
                    crate::player_state::Phase::Playing
                        | crate::player_state::Phase::Buffering { .. }
                        | crate::player_state::Phase::Opening
                ),
                s.muted,
                s.volume,
            )
        };
        if r.clicked(stream_page::play()) {
            sends.push(if playing {
                PlayEvent::Pause
            } else {
                PlayEvent::Play
            });
        }
        if r.acted(stream_page::go_live()) {
            sends.push(PlayEvent::GoLive);
        }
        let speed_menu = r.acted(stream_page::speed());
        let slider = r.get(stream_page::speed_slider());
        let current = self.watch.as_ref().unwrap().state.speed;
        let picked = speed_presets()
            .enumerate()
            .find(|(i, _)| r.acted(stream_page::speed_preset(*i)))
            .map(|(_, s)| s)
            .or_else(|| {
                r.acted(stream_page::speed_down())
                    .then_some(current - SPEED_STEP)
            })
            .or_else(|| {
                r.acted(stream_page::speed_up())
                    .then_some(current + SPEED_STEP)
            })
            .or_else(|| slider.changed.then_some(slider.value))
            .map(snap_speed);
        let picked = picked.filter(|s| *s != current);
        let dragging = slider.pressed;
        if let Some(speed) = picked {
            sends.push(PlayEvent::SetSpeed(speed));
        }
        if r.clicked(stream_page::mute()) {
            sends.push(PlayEvent::SetMuted(!muted));
        }
        if r.changed(stream_page::volume()) {
            let v = r.value(stream_page::volume()).round().clamp(0.0, 100.0) as u32;
            if v != volume {
                sends.push(PlayEvent::SetVolume(v));
            }
        }
        if r.clicked(stream_page::retry()) {
            if self.shell.page.clip().is_some() {
                if let Some(w) = self.watch.as_mut() {
                    w.source = 0;
                    w.opened = false;
                }
            } else {
                sends.push(PlayEvent::Retry);
            }
        }
        let r = &self.ui.responses;
        let picture =
            r.acted(stream_page::surface()) && !self.watch.as_ref().is_some_and(|w| w.touched);
        let full_screen = r.clicked(stream_page::fullscreen())
            || (r.double_clicked(stream_page::surface())
                && !self.watch.as_ref().is_some_and(|w| w.touched));
        let menu = r.clicked(stream_page::quality());
        let summary = r.clicked(stream_page::about());
        let listed = self
            .watch
            .as_ref()
            .map_or(0, |w| w.state.qualities.len() + 1);
        let chosen = (0..listed).find(|i| r.clicked(stream_page::quality_option(*i)));
        if let Some(i) = chosen {
            let q = i
                .checked_sub(1)
                .and_then(|p| self.watch.as_ref().unwrap().state.qualities.get(p))
                .map(|q| q.index);
            sends.push(PlayEvent::SelectQuality(q));
        }
        if r.clicked(stream_page::zap()) {
            self.chat.zap.to = None;
            self.chat.zap.open = true;
            self.chat.zap.state = chat_screen::ZapState::Choose;
        }
        for e in sends {
            if let PlayEvent::SetSpeed(speed) = e {
                self.speed = speed;
            }
            let pause = matches!(e, PlayEvent::Pause);
            let play = matches!(e, PlayEvent::Play);
            self.send(e);
            if let Some(p) = self.player.as_mut()
                && (pause || play)
            {
                p.set_paused(pause);
            }
        }
        if let Some(w) = self.watch.as_mut() {
            w.full_screen ^= full_screen;
            w.summary_open ^= summary;
            w.qualities_open = (w.qualities_open ^ menu) && chosen.is_none() && !speed_menu;
            w.speed_open = (w.speed_open ^ speed_menu) && !menu;
        }
        if picture {
            self.toggle_playing();
        }
        if !dragging {
            self.save_speed();
        }
        self.start_watch(&id);
        if let (Some(w), Some(p)) = (self.watch.as_mut(), self.player.as_mut()) {
            deck::pump(w, p);
        }
    }

    fn start_watch(&mut self, id: &str) {
        if self.watch.as_ref().is_none_or(|w| w.opened || w.canned) {
            return;
        }
        let clip = self.shell.page.clip().is_some();
        let found = if clip {
            self.clip_addresses(id)
        } else {
            let stream = self.stream_of(id);
            let awaited = stream.is_none() && self.view.loading;
            let source = stream.and_then(|s| s.source().map(str::to_string));
            (!awaited).then(|| {
                source
                    .map(|url| vec![url])
                    .ok_or_else(|| "this stream has no playable address".to_string())
            })
        };
        let looped = matches!(self.shell.page, Page::Short(_));
        let recorded = matches!(self.shell.page, Page::Video(_))
            || (!clip
                && self
                    .stream_of(id)
                    .is_some_and(|s| s.status == crate::model::Status::Ended));
        let speed = if recorded { self.speed } else { 1.0 };
        let (Some(w), Some(found)) = (self.watch.as_mut(), found) else {
            return;
        };
        w.state.speed = speed;
        match (found, self.player.as_mut()) {
            (Ok(urls), Some(p)) => {
                w.urls = urls;
                p.set_looped(looped);
                deck::start(w, p);
            }
            (Ok(urls), None) => {
                w.urls = urls;
                if self.player_failed {
                    deck::fail(w, "the player could not start on this device".to_string());
                }
            }
            (Err(reason), player) => {
                if clip || player.is_some() {
                    deck::fail(w, reason);
                }
            }
        }
    }

    pub fn show_canned(&mut self, c: Canned) {
        if let Some(w) = self.watch.as_mut() {
            w.canned = true;
            w.state.apply(PlayEvent::Open);
            w.state.apply(PlayEvent::Opened {
                video: true,
                qualities: Vec::new(),
            });
            w.state.apply(PlayEvent::Frame);
        }
        self.canned = Some(c);
    }

    fn screens(&self) -> Vec<Screen<'_>> {
        let Some(w) = &self.watch else {
            return Vec::new();
        };
        let spare = self
            .spare
            .as_ref()
            .map(|d| (d.watch.id.as_str(), Some(&d.player)));
        std::iter::once((w.id.as_str(), self.player.as_ref()))
            .chain(spare)
            .filter_map(|(key, player)| {
                let id = self.screen_id(key)?;
                let area = self.node_px(id);
                let seen = area.intersect(&self.clip_px(id))?;
                (area.w > 0.0 && seen.w > 0.0 && seen.h > 0.0).then_some(Screen {
                    area,
                    seen,
                    player,
                })
            })
            .collect()
    }

    fn screen_id(&self, key: &str) -> Option<Id> {
        match &self.reel {
            Some(reel) => {
                let at = reel.keys.iter().position(|k| k == key)?;
                Some(shorts_page::video(at))
            }
            None => Some(stream_page::video_area()),
        }
    }

    fn page_ink(&self) -> Color {
        if self.reel.is_some() {
            Color::new(0.0, 0.0, 0.0, 1.0)
        } else {
            self.ui.look.theme.ink
        }
    }

    fn paint_video_backdrop(&self, p: &mut Painter) {
        let radius = self.video_radius() * self.ui.scale.factor;
        for s in self.screens() {
            if s.player.is_some_and(|p| p.has_picture()) {
                continue;
            }
            p.push_clip(s.seen);
            p.fill(s.area, radius, Color::new(0.0, 0.0, 0.0, 1.0));
            p.pop_clip();
        }
    }

    fn round_video(&self, p: &mut Painter) {
        let radius = self.video_radius() * self.ui.scale.factor;
        if radius <= 0.0 {
            return;
        }
        for s in self.screens() {
            p.push_clip(s.seen);
            preview::round_corners(p, s.area, radius, self.page_ink());
            p.pop_clip();
        }
    }

    fn video_radius(&self) -> f32 {
        if self.full_screen() {
            return 0.0;
        }
        let part = match &self.shell.page {
            Page::Short(_) if shorts_page::is_phone(self.view.size_dp.0) => "reel_stage_phone",
            Page::Short(_) => "reel_stage",
            Page::Video(_) => return 0.0,
            Page::Live => "stream_player",
            _ if !crate::home::has_side(self.view.size_dp.0) => return 0.0,
            _ => "stream_player",
        };
        let part = self.ui.look.theme.parts.get(part);
        part.and_then(|p| p.radius).unwrap_or(0.0)
    }

    fn paint_canned(&mut self, p: &mut Painter, rend: &mut Renderer) {
        let Some(w) = self.watch.as_ref().filter(|w| w.canned) else {
            return;
        };
        let Some(id) = self.screen_id(&w.id) else {
            return;
        };
        let px = self.node_px(id);
        let radius = self.video_radius() * self.ui.scale.factor;
        if px.w <= 0.0 {
            return;
        }
        p.push_clip(self.clip_px(id));
        if let Some(c) = &self.canned {
            if self.canned_tex.is_none() {
                let id = rend.create_texture(c.w, c.h, &c.rgba);
                self.canned_tex = Some((id, (c.w, c.h)));
            }
            if let Some((id, size)) = self.canned_tex {
                let aspect = size.0 as f32 / size.1 as f32;
                let fit_w = px.w.min(px.h * aspect);
                let fit_h = fit_w / aspect;
                let at = Rect::new(
                    px.x + (px.w - fit_w) / 2.0,
                    px.y + (px.h - fit_h) / 2.0,
                    fit_w,
                    fit_h,
                );
                p.image_cover(
                    id,
                    size,
                    at,
                    radius,
                    (0.5, 0.5),
                    Color::new(1.0, 1.0, 1.0, 1.0),
                );
            }
        }
        p.pop_clip();
    }

    fn present_video(&self, rend: &mut Renderer) {
        if self.watch.is_none() || self.player.is_none() {
            return;
        }
        let layers: Vec<_> = self
            .screens()
            .into_iter()
            .filter_map(|s| {
                let player = s.player.filter(|p| p.has_picture())?;
                player.set_area(s.area);
                Some(player.layer())
            })
            .collect();
        rend.set_video(if layers.is_empty() {
            None
        } else {
            Some(Arc::new(crate::lumina::Layers(layers)))
        });
    }

    fn live_holes(&self) -> Vec<Rect> {
        let mut holes: Vec<Rect> = self
            .screens()
            .into_iter()
            .filter(|s| s.player.is_some_and(|p| p.has_picture()))
            .map(|s| s.seen)
            .collect();
        holes.sort_by(|a, b| a.y.total_cmp(&b.y));
        holes
    }

    pub fn paint(
        &mut self,
        width_px: f32,
        height_px: f32,
        mut r: Option<&mut Renderer>,
    ) -> Painter {
        let mut p = Painter::new(width_px, height_px);
        if let Some(images) = &mut self.images {
            images.begin_frame();
        }
        let shared = self.preview_px();
        let mut holes = self.live_holes();
        if holes.is_empty() {
            holes.extend(shared.map(|h| h.1));
        }
        if let Some(rend) = r.as_deref_mut() {
            let card = shared.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |h| h.0);
            self.preview.present(rend, card);
        }
        let ink = self.page_ink();
        let mut from = 0.0;
        for h in &holes {
            let (top, bottom) = (h.y.max(from), h.bottom().min(height_px));
            let (left, right) = (h.x.max(0.0), h.right().min(width_px));
            p.fill(Rect::new(0.0, from, width_px, top - from), 0.0, ink);
            p.fill(Rect::new(0.0, top, left, bottom - top), 0.0, ink);
            p.fill(
                Rect::new(right, top, width_px - right, bottom - top),
                0.0,
                ink,
            );
            from = bottom;
        }
        p.fill(Rect::new(0.0, from, width_px, height_px - from), 0.0, ink);
        p.snapshot_backdrop();
        self.paint_video_backdrop(&mut p);
        if let Some(rend) = r.as_deref_mut() {
            self.paint_canned(&mut p, rend);
            self.present_video(rend);
        }
        self.round_video(&mut p);
        self.ui.paint_ops();
        let split = self.ui.dialog_op.unwrap_or(self.ui.ops.len());
        self.replay(&mut p, r.as_deref_mut(), 0..split);
        self.paint_thumbs(&mut p, r.as_deref_mut(), false);
        self.paint_chat_images(&mut p, r.as_deref_mut(), false);
        self.replay(&mut p, r.as_deref_mut(), split..self.ui.ops.len());
        self.paint_thumbs(&mut p, r.as_deref_mut(), true);
        self.paint_chat_images(&mut p, r, true);
        self.note_arrival();
        p
    }

    fn note_arrival(&mut self) {
        let Some(arrival) = self.arrival.as_mut() else {
            return;
        };
        let pictures = self
            .images
            .as_ref()
            .map(|i| i.frame_pictures())
            .unwrap_or_default();
        if let Some(report) = arrival.painted(self.view.loading, pictures) {
            self.arrival = None;
            self.arrived = Some(report);
        }
    }

    fn replay(&mut self, p: &mut Painter, r: Option<&mut Renderer>, run: std::ops::Range<usize>) {
        let scale = self.ui.scale.factor;
        let mut paints = Paints {
            artwork: &mut self.artwork,
            images: self.images.as_mut(),
            renderer: r,
            scale,
            page: self.ui.look.theme.ink,
        };
        replay_ops_with(&self.ui.ops[run], &self.ui.ops_text, p, scale, &mut paints);
    }

    fn dialog_node(&self) -> Option<u32> {
        let nodes = &self.ui.tree.nodes;
        nodes
            .iter()
            .position(|n| n.kind == Kind::Dialog)
            .map(|i| i as u32)
    }

    fn in_dialog(&self, id: Id) -> bool {
        self.dialog_node()
            .zip(self.ui.tree.find(id))
            .is_some_and(|(dialog, node)| {
                (dialog..self.ui.tree.nodes[dialog as usize].end).contains(&node)
            })
    }

    fn paint_chat_images(&mut self, p: &mut Painter, mut r: Option<&mut Renderer>, dialog: bool) {
        let view = self.node_rect(chat_screen::list());
        if view.w <= 0.0 {
            return;
        }
        let k = self.ui.scale.factor;
        let theme = self.ui.look.theme;
        let in_list = self
            .chat
            .emoji_overlays()
            .into_iter()
            .map(|(id, url)| (id, url, false, self.ui.responses.get(id).rect, view));
        let offered = self
            .chat
            .suggestion_overlays()
            .into_iter()
            .map(|(id, url, person)| {
                let rect = self.node_rect(id);
                (id, url, person, rect, rect)
            });
        for (id, url, is_avatar, rect, view) in in_list.chain(offered).collect::<Vec<_>>() {
            let top = rect.y.max(view.y);
            let bottom = rect.bottom().min(view.bottom());
            if rect.w <= 0.0 || bottom <= top || self.in_dialog(id) != dialog {
                continue;
            }
            let tex = match (self.images.as_mut(), r.as_deref_mut()) {
                (Some(store), Some(rend)) => store.texture(rend, &url),
                _ => None,
            };
            let Some(t) = tex else { continue };
            let area = Rect::new(rect.x * k, rect.y * k, rect.w * k, rect.h * k);
            p.push_clip(Rect::new(view.x * k, view.y * k, view.w * k, view.h * k));
            if is_avatar {
                let image = glasswork::ui::CardImage {
                    tex: t.id,
                    size: t.size,
                    fade: 1.0,
                    accent: theme.accent,
                };
                paint_avatar(p, theme, k, rect, Some(image));
            } else {
                p.image_contain(t.id, t.size, area, 0.0, Color::new(1.0, 1.0, 1.0, 1.0));
            }
            p.pop_clip();
        }
    }

    fn clip_px(&self, id: Id) -> Rect {
        let c = self.ui.clip_of(id);
        let k = self.ui.scale.factor;
        Rect::new(c.x * k, c.y * k, c.w * k, c.h * k)
    }

    fn node_rect(&self, id: Id) -> Rect {
        self.ui
            .tree
            .find(id)
            .map(|i| self.ui.tree.nodes[i as usize].rect)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    fn paint_thumbs(&mut self, p: &mut Painter, mut r: Option<&mut Renderer>, dialog: bool) {
        let k = self.ui.scale.factor;
        let theme = self.ui.look.theme;
        let view = self.node_rect(list());
        let window = Rect::new(0.0, 0.0, p.size().0, p.size().1);
        let thumbs = self.thumbs.clone();
        for th in thumbs {
            if self.in_dialog(th.id) != dialog || th.layer == ThumbLayer::Site {
                continue;
            }
            let rect = self.node_rect(th.id);
            let clip = match th.layer {
                ThumbLayer::List | ThumbLayer::Site => view,
                ThumbLayer::Pinned => {
                    Rect::new(window.x / k, window.y / k, window.w / k, window.h / k)
                }
            };
            let top = rect.y.max(clip.y);
            let bottom = rect.bottom().min(clip.bottom());
            if rect.w <= 0.0 || bottom <= top {
                continue;
            }
            let area = Rect::new(rect.x * k, rect.y * k, rect.w * k, rect.h * k);
            let radius = theme.radii.card * k;
            p.push_clip(Rect::new(clip.x * k, clip.y * k, clip.w * k, clip.h * k));
            match &th.source {
                ThumbSource::Avatar { url } => {
                    let tex = match (url, self.images.as_mut(), r.as_deref_mut()) {
                        (Some(u), Some(store), Some(rend)) => {
                            store.texture_within(rend, u, area.w.max(area.h).ceil() as u32)
                        }
                        _ => None,
                    };
                    let image = tex.map(|t| glasswork::ui::CardImage {
                        tex: t.id,
                        size: t.size,
                        fade: 1.0,
                        accent: theme.accent,
                    });
                    paint_avatar(p, theme, k, rect, image);
                }
                ThumbSource::Link => {}
                ThumbSource::Category(g) => {
                    p.gradient(area, radius, Color::hex(g[0]), Color::hex(g[2]), 135.0);
                }
                ThumbSource::TileBadges { left, right } => {
                    if let Some(rend) = r.as_deref_mut() {
                        p.push_scale_about(0.0, 0.0, k);
                        crate::badge::paint_tile_badges(rend, p, &theme, rect, left, right);
                        p.pop_transform();
                    }
                }
                ThumbSource::Stream(url) => {
                    let tex = match (url, self.images.as_mut(), r.as_deref_mut()) {
                        (Some(u), Some(store), Some(rend)) => store.texture(rend, u),
                        _ => None,
                    };
                    match tex {
                        Some(t) => p.image_cover(
                            t.id,
                            t.size,
                            area,
                            radius,
                            (0.5, 0.5),
                            Color::new(1.0, 1.0, 1.0, 1.0),
                        ),
                        None => p.fill(area, radius, theme.paper.mix(theme.ink, 0.88)),
                    }
                }
            }
            p.pop_clip();
        }
    }
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;
    use crate::login_screen::{bunker_field, nsec_field};
    use glasswork::widgets::FixedMeasure;

    #[test]
    fn the_sign_in_fields_keep_their_keyboard_layout_once_shown() {
        let scale = scale_for(390.0, 844.0, 1.0);
        let mut app = App::new(look_named("cinema"), scale);
        let mut meas = FixedMeasure::default();
        app.frame(&[], 0.016, &mut meas);
        for (view, id, hint) in [
            (StillView::LoginRemote, bunker_field(), KeyboardHint::Url),
            (StillView::LoginKey, nsec_field(), KeyboardHint::Password),
        ] {
            app.show(view);
            for _ in 0..3 {
                app.frame(&[], 0.016, &mut meas);
            }
            assert_eq!(app.ui.field_mut(id).keyboard(), hint);
        }
    }
}

#[cfg(test)]
mod player_tests {
    use super::open_once;

    #[test]
    fn a_player_that_cannot_open_is_tried_once() {
        let mut slot: Option<()> = None;
        let mut failed = false;
        let mut tries = 0;
        for _ in 0..5 {
            open_once(&mut slot, &mut failed, || {
                tries += 1;
                Err("no player".to_string())
            });
        }
        assert_eq!(tries, 1);
    }
}

fn open_once<P>(slot: &mut Option<P>, failed: &mut bool, open: impl FnOnce() -> Result<P, String>) {
    if slot.is_some() || *failed {
        return;
    }
    match open() {
        Ok(p) => *slot = Some(p),
        Err(e) => {
            *failed = true;
            tracing::error!(reason = %e, "player unavailable");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_avatar(
    p: &mut Painter,
    theme: glasswork::Theme,
    k: f32,
    rect: Rect,
    image: Option<glasswork::ui::CardImage>,
) {
    let layout = glasswork::ui::avatar_layout(&theme.avatar_metrics(), rect, false);
    let spec = glasswork::ui::AvatarSpec {
        image,
        ringed: false,
    };
    p.push_scale_about(0.0, 0.0, k);
    glasswork::ui::avatar(p, &glasswork::Skin::new(theme), &layout, &spec);
    p.pop_transform();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillView {
    Home,
    Login,
    LoginKey,
    LoginRemote,
    Signup,
    SignupWallet,
    SignupKey,
    Account,
    AccountErrors,
    Watch,
    Speed,
    Comments,
    Chat,
    Mention,
    Emoji,
    EmojiPicker,
    Share,
    ShareCompose,
    Zap,
    ZapCustom,
    AllVideos,
    ListFilters,
    Clips,
    Menu,
    AccountMenu,
    CreateMenu,
    LanguageMenu,
    Language(&'static str),
    Servers,
    Live(crate::live_screen::Step),
    Streaming { manual: bool },
    StreamingTwo,
    LiveSettings(crate::dashboard_settings::Tab),
    StreamEditor,
    LiveDialog(crate::live_dashboard::Modal),
    LiveEdit,
    LiveSchedule,
    LiveInvoice,
}

impl App {
    fn seed_own_stream(&mut self) {
        let events = crate::chat::sample_events(&crate::chat::sample_scope());
        self.seed_chat(&events, true);
    }

    pub fn show_chat(&mut self, zap: bool) {
        self.show(StillView::Watch);
        let scope = crate::chat::sample_scope();
        let mut log = ChatLog::new(scope.clone());
        log.ingest_all(crate::chat::sample_events(&scope).iter());
        self.chat_stream = self.watch.as_ref().map(|w| w.id.clone());
        self.chat = ChatScreen {
            log,
            signed_in: true,
            ..ChatScreen::default()
        };
        self.chat.zap.open = zap;
        self.chat.zap.sats = 1000;
    }
}

impl App {
    pub fn show(&mut self, view: StillView) {
        if view == StillView::Home {
            return;
        }
        if view == StillView::Menu {
            self.shell.flyout = true;
            return;
        }
        if view == StillView::AccountMenu {
            self.shell.account_menu = true;
            return;
        }
        if view == StillView::CreateMenu {
            self.shell.create_menu = true;
            return;
        }
        if view == StillView::LanguageMenu {
            self.shell.language_menu = true;
            return;
        }
        if let StillView::Language(code) = view {
            self.set_language(code);
            return;
        }
        if view == StillView::Servers {
            self.shell.upload.servers = true;
            return;
        }
        if view == StillView::Clips {
            if let Page::Profile(key) = &self.shell.page {
                self.shell.profile_tab = (key.clone(), 2);
            }
            return;
        }
        if view == StillView::ListFilters {
            self.show(StillView::AllVideos);
            self.shell.lists.open_tools();
            return;
        }
        if view == StillView::AllVideos {
            self.shell.lists.videos.all = true;
            self.shell.lists.shorts.all = true;
            return;
        }
        if view == StillView::Share {
            self.share.menu = true;
            return;
        }
        if view == StillView::ShareCompose {
            if let Some(target) = self.share_target() {
                self.share.open_compose(&target);
                self.share.take_fill(&mut self.ui);
            }
            return;
        }
        if view == StillView::ZapCustom {
            self.show(StillView::Zap);
            self.chat.zap.custom = true;
            let sats = self.chat.zap.sats.to_string();
            self.ui.field_mut(chat_screen::zap_amount()).set_text(&sats);
            return;
        }
        if view == StillView::EmojiPicker {
            if !self.chat.signed_in {
                self.show_chat(false);
            }
            self.chat.emoji.open = true;
            self.focus_picker_search();
            return;
        }
        if view == StillView::Zap && self.chat.signed_in {
            self.chat.zap.open = true;
            return;
        }
        if matches!(view, StillView::Chat | StillView::Zap) {
            self.show_chat(view == StillView::Zap);
            return;
        }
        if matches!(view, StillView::Mention | StillView::Emoji) {
            self.show_chat(false);
            let typed = if view == StillView::Mention {
                STILL_MENTION_TYPED
            } else {
                STILL_EMOJI_TYPED
            };
            let id = chat_screen::composer();
            self.ui.field_mut(id).set_text(typed);
            self.ui.set_focus(id);
            self.chat.offer(typed, typed.len());
            return;
        }
        if view == StillView::Speed {
            self.show(StillView::Watch);
            if let Some(w) = self.watch.as_mut() {
                w.speed_open = true;
            }
            return;
        }
        if view == StillView::Watch {
            if self.shell.page.clip().is_none() && !matches!(self.shell.page, Page::Stream(_)) {
                self.shell.page = Page::Stream(crate::screen::SAMPLE_STREAM_ID.to_string());
                self.view.page = self.shell.page.clone();
            }
            self.follow_stream();
            let (w, h) = match self.shell.page {
                Page::Short(_) => (360, 640),
                _ => (640, 360),
            };
            self.show_canned(Canned::gradient(w, h));
            return;
        }
        if view == StillView::Comments {
            self.show(StillView::Watch);
            if let Some(reel) = self.reel.as_mut() {
                reel.comments = true;
            }
            return;
        }
        if let StillView::LiveSettings(tab) = view {
            self.show(StillView::Live(crate::live_screen::Step::Dashboard));
            self.live.show_stills_settings(tab);
            return;
        }
        if let StillView::LiveDialog(modal) = view {
            if modal == crate::live_dashboard::Modal::Raid {
                self.show(StillView::Streaming { manual: false });
                let mut other = live_stream("https://example.com/other.m3u8");
                other.id = "raid-sample".to_string();
                other.host = "2".repeat(64);
                self.set_streams(vec![other]);
            } else {
                self.show(StillView::Live(crate::live_screen::Step::Dashboard));
            }
            if modal == crate::live_dashboard::Modal::Withdraw {
                self.live.open_withdraw();
            } else {
                self.live.modal = Some(modal);
            }
            return;
        }
        if matches!(
            view,
            StillView::LiveEdit | StillView::LiveSchedule | StillView::LiveInvoice
        ) {
            self.show(StillView::Live(crate::live_screen::Step::Dashboard));
            match view {
                StillView::LiveEdit => {
                    self.live.show_stream(None);
                    self.live
                        .open_editor(crate::dashboard_editor::Mode::Provider);
                }
                StillView::LiveSchedule => self.live.show_stills_schedule(),
                _ => self.live.show_stills_invoice(),
            }
            return;
        }
        if view == StillView::StreamEditor {
            self.show(StillView::Live(crate::live_screen::Step::Dashboard));
            self.live.open_editor(crate::dashboard_editor::Mode::New);
            return;
        }
        if let StillView::Live(step) = view {
            self.shell.page = Page::Live;
            self.view.page = Page::Live;
            self.live.load_stills_data(step);
            self.seed_own_stream();
            return;
        }
        if view == StillView::StreamingTwo {
            self.show(StillView::Streaming { manual: false });
            let Some(first) = self.live.current.clone() else {
                return;
            };
            let mut second = first.clone();
            second.coordinate.push_str("-two");
            second.stream.id.clone_from(&second.coordinate);
            second.stream.title = "Second camera".to_string();
            second.stream.starts += 3_600;
            self.live.live_streams = vec![second, first];
            return;
        }
        if let StillView::Streaming { manual } = view {
            self.shell.page = Page::Live;
            self.view.page = Page::Live;
            self.live
                .load_stills_data(crate::live_screen::Step::Dashboard);
            let mut own = crate::live_screen::stills_stream(crate::model::Status::Live);
            own.manual = manual;
            self.live.show_stream(Some(own));
            self.view.now = STILL_LIVE_NOW;
            self.seed_own_stream();
            self.follow_stream();
            self.show_canned(Canned::gradient(640, 360));
            return;
        }
        let step = match view {
            StillView::Login => Some(Step::Welcome),
            StillView::LoginKey => Some(Step::Key),
            StillView::LoginRemote => Some(Step::Remote),
            StillView::Signup => Some(Step::Signup),
            StillView::SignupWallet => Some(Step::Wallet),
            StillView::SignupKey => Some(Step::SaveKey),
            _ => None,
        };
        if let Some(step) = step {
            self.account.login.show(step);
            if step == Step::Wallet {
                self.account.login.address =
                    Some(format!("{}@{}", "f5".repeat(32), crate::share::web_host()));
            }
            if step == Step::SaveKey {
                let sample = format!("nsec1{}", "q".repeat(58));
                self.account.login.key_hint = Some(crate::login_screen::key_hint(&sample));
            }
            if step == Step::Remote {
                let sample = vec!["ws://127.0.0.1:7777".to_string()];
                if let Ok((uri, _)) = crate::auth::Auth::client_flow(&sample) {
                    self.show_qr(&crate::auth::Auth::client_link(&uri));
                }
            }
            return;
        }
        if view == StillView::AccountErrors {
            self.shell.page = Page::AccountProfile;
            self.view.page = Page::AccountProfile;
        } else if !(view == StillView::Account && self.shell.page == Page::AccountProfile) {
            self.shell.page = Page::Account;
            self.view.page = Page::Account;
        }
        if matches!(view, StillView::Account | StillView::AccountErrors) {
            self.account.session = Some(crate::account_screen::SessionView {
                method: "local".to_string(),
                npub: STILL_NPUB.to_string(),
            });
        }
        let mut profile = crate::account::Profile::default();
        if view == StillView::AccountErrors {
            profile.nip05 = STILL_BAD_ADDRESS.to_string();
            profile.lud16 = STILL_BAD_ADDRESS.to_string();
            self.account.field_errors = [
                Some(FieldError::InvalidNostrAddress),
                Some(FieldError::InvalidLightningAddress),
            ];
        }
        self.account.set_profile(profile);
    }
}

pub const STILL_SETTLE_FRAMES: usize = 20;
const STILL_LIVE_NOW: u64 = 5_925;
const STILL_MENTION_TYPED: &str = "hi @a";
const STILL_BAD_ADDRESS: &str = "nobody@example.com";
const STILL_EMOJI_TYPED: &str = "nice :so";
pub const STILL_NPUB: &str = "npub10xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqpkge6d";

pub fn still(
    r: &mut Renderer,
    app: &mut App,
    width: u32,
    height: u32,
) -> Result<(u32, u32, Vec<u8>)> {
    app.resize(scale_for(width as f32, height as f32, app.ui.scale.factor));
    for _ in 0..STILL_SETTLE_FRAMES {
        app.frame(&[], 1.0 / 60.0, r);
    }
    let p = app.paint(width as f32, height as f32, Some(r));
    r.render(&p)?;
    r.read_rgba()
}

pub struct StillRequest<'a> {
    pub out: &'a Path,
    pub width: u32,
    pub height: u32,
    pub factor: f32,
    pub theme: &'a str,
    pub page: Page,
    pub streams: Vec<Stream>,
    pub events: &'a [RawEvent],
    pub social: crate::browse::Social,
    pub viewer: Option<&'a str>,
    pub now: u64,
    pub image_dir: Option<&'a Path>,
    pub view: StillView,
    pub hover: Option<(f32, f32)>,
    pub live: Option<Live<'a>>,
    pub core: Option<Core>,
}

pub struct Core {
    pub api_url: String,
    pub nsec: String,
}

const CORE_WAIT_SECS: f64 = 20.0;

fn show_from_core(
    r: &mut Renderer,
    app: &mut App,
    core: &Core,
    step: crate::live_screen::Step,
) -> Result<()> {
    use crate::auth::{Auth, parse_secret_key};
    use crate::vault::MemoryStore;
    let auth = Auth::new(Box::new(MemoryStore::default()));
    auth.login_local(&parse_secret_key(&core.nsec)?)?;
    let timeout = std::time::Duration::from_secs(10);
    let controller = Controller::new(auth, timeout, timeout, Vec::new())?;
    controller.configure_live(&core.api_url, timeout);
    app.attach(controller);
    app.shell.page = Page::Live;
    app.view.page = Page::Live;
    app.live.step = crate::live_screen::Step::Dashboard;
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(CORE_WAIT_SECS);
    while app.live.account.is_none() {
        if std::time::Instant::now() > end {
            anyhow::bail!(
                "the core at {} gave no account in {CORE_WAIT_SECS}s",
                core.api_url
            );
        }
        app.frame(&[], 1.0 / 60.0, r);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.live.go(step);
    Ok(())
}

pub struct Live<'a> {
    pub url: &'a str,
    pub seconds: f64,
}

pub fn live_stream(url: &str) -> Stream {
    Stream {
        id: crate::screen::SAMPLE_STREAM_ID.to_string(),
        d: "live".to_string(),
        host: "0".repeat(64),
        author: "0".repeat(64),
        goal: None,
        relays: Vec::new(),
        title: "Local live stream".to_string(),
        summary: "Played through the lumina-video layer".to_string(),
        image: None,
        status: crate::model::Status::Live,
        watching: Some(1),
        starts: 0,
        ends: 0,
        created_at: 0,
        tags: vec!["test".to_string()],
        playable: true,
        content_warning: false,
        streaming: Some(url.to_string()),
        recording: None,
    }
}

pub fn play_live(r: &mut Renderer, app: &mut App, w: u32, h: u32, secs: f64) -> Result<()> {
    app.resize(scale_for(w as f32, h as f32, app.ui.scale.factor));
    app.ensure_player(&r.gpu.clone());
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(secs);
    let mut last = std::time::Instant::now();
    while std::time::Instant::now() < end {
        let dt = last.elapsed().as_secs_f32();
        last = std::time::Instant::now();
        app.frame(&[], dt, r);
        let p = app.paint(w as f32, h as f32, Some(r));
        r.render(&p)?;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Ok(())
}

pub fn write_still(gpu: Arc<Gpu>, req: StillRequest) -> Result<()> {
    let mut r = Renderer::new(gpu)?;
    load_fonts(&mut r.text);
    let scale = scale_for(req.width as f32, req.height as f32, req.factor);
    let mut app = App::with_view(look_named(req.theme), scale, req.page, req.streams, req.now);
    let signed_in = req.social.signed_in;
    app.set_social(req.social);
    app.seed_chat(req.events, signed_in);
    match (&req.core, req.view) {
        (Some(core), StillView::Live(step)) => show_from_core(&mut r, &mut app, core, step)?,
        _ => app.show(req.view),
    }
    app.sign_in_still(req.viewer);
    if let Some(dir) = req.image_dir {
        app.images = Some(ImageStore::new(dir, &r));
    }
    if let Some(l) = &req.live {
        play_live(&mut r, &mut app, req.width, req.height, l.seconds)?;
    }
    let (mut w, mut h, mut rgba) = still(&mut r, &mut app, req.width, req.height)?;
    if let Some((x, y)) = req.hover {
        app.frame(&[Event::PointerMoved(Point { x, y })], 1.0 / 60.0, &mut r);
        (w, h, rgba) = still(&mut r, &mut app, req.width, req.height)?;
    }
    write_png(req.out, w, h, &rgba)
}
