use formatjs_intl::MessageDescriptor;
use glasswork::Theme;
use glasswork::core::SizeClass;
use glasswork::ui::ToastView;

use crate::i18n::{Translator, msg};
use glasswork::widgets::{Align, Id, Query, Responses, Tree};

use crate::account_screen::{AccountScreen, account_tab};
use crate::artwork::{COVER, has_cover};
use crate::browse::{SHORT_KINDS, Social, VIDEO_KINDS, Video, compact_sats};
use crate::content_pages::{PAST_MORE, PAST_PAGE};
use crate::home;
use crate::links::{Links, Target};
use crate::list_controls::Lists;
use crate::login_screen;
use crate::model::{
    CATEGORIES, FEED_WINDOW_SECS, Sorted, Status, Stream, category, category_live_count,
    pick_featured, sort_streams,
};
use crate::profile_page;
use crate::shorts_page::Reel;
use crate::upload_page::UploadState;
use crate::widgets_page::WidgetsState;
use glasswork::ui::BadgeMark as Mark;
use glasswork::widgets::components::{CoverCard, Tag};
use nostr_sdk::prelude::PublicKey;

pub const PAGE_NAMES: [&str; 20] = [
    "profile",
    "providers",
    "app",
    "home",
    "category",
    "tag",
    "search",
    "streams",
    "account",
    "stream",
    "summary",
    "popout",
    "live",
    "videos",
    "shorts",
    "video",
    "short",
    "not-found",
    "widgets",
    "upload",
];
const SAMPLE_PUBKEY: &str = "df42e03e89c3b2a05a895b7c0ce46e0c1ce10518926dcd9dca8e203e494d249c";
pub const SAMPLE_STREAM_ID: &str =
    "12903c1c23ffd5bff499cf4287d034e2b7539dd27ea428d189be7b7c354dc451";
const SAMPLE_VIDEO: &str = "0acbaf1caa75427106cb7bd3f062b70f88cf897de7dbf07e05f9a4b0b0e86e45";
const SAMPLE_SHORT: &str = "5befded4745d6e494868b5146117a3a29a7424c1376f5f36951c5124ab2dbfd0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Streams,
    Videos,
    Shorts,
    Categories,
    Live,
    Account,
}

pub const NAV_ENTRIES: [(MessageDescriptor, Dest, &str); 4] = [
    (msg::STREAMS, Dest::Streams, "signal"),
    (msg::VIDEOS, Dest::Videos, "play-circle"),
    (msg::SHORTS, Dest::Shorts, "film"),
    (msg::CATEGORIES, Dest::Categories, "grid"),
];
pub const FOLLOWING_ROWS: usize = 10;
const TOAST_LINES: usize = 3;

pub fn stream_grid(heading: &str) -> Id {
    Id::new("stream-grid").child(heading)
}

pub const CONTENT_MAX_DP: f32 = 1560.0;
const CATEGORY_MIN_DP: f32 = 160.0;
const CATEGORY_MIN_SHARE: f32 = 0.45;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Streams,
    CategoryIndex,
    Category(String),
    Tag(String),
    Search(String),
    Account,
    AccountProfile,
    Live,
    LiveIntro(crate::live_screen::Step),
    Videos,
    Shorts,
    Video(String),
    Short(String),
    Stream(String),
    Providers,
    Download,
    Summary(String),
    Popout(String),
    Doc(String),
    Widgets,
    Upload,
    Profile(String),
    NotFound,
}

impl Page {
    pub fn name(&self) -> &'static str {
        match self {
            Page::Stream(_) => "stream",
            Page::Summary(_) => "summary",
            Page::Popout(_) => "popout",
            Page::Home => "home",
            Page::Streams => "streams",
            Page::CategoryIndex | Page::Category(_) => "category",
            Page::Tag(_) => "tag",
            Page::Search(_) => "search",
            Page::Account | Page::AccountProfile => "account",
            Page::Live | Page::LiveIntro(_) => "live",
            Page::Videos => "videos",
            Page::Shorts => "shorts",
            Page::Video(_) => "video",
            Page::Short(_) => "short",
            Page::Providers => "providers",
            Page::Download => "app",
            Page::Doc(_) => "doc",
            Page::Widgets => "widgets",
            Page::Upload => "upload",
            Page::Profile(_) => "profile",
            Page::NotFound => "not-found",
        }
    }

    pub fn watching(v: &Video) -> Page {
        if v.short {
            Page::Short(v.key.clone())
        } else {
            Page::Video(v.key.clone())
        }
    }

    pub fn clip(&self) -> Option<&str> {
        match self {
            Page::Video(key) | Page::Short(key) => Some(key),
            _ => None,
        }
    }

    pub fn parse(name: &str, arg: Option<&str>) -> Option<Page> {
        let arg = arg.map(str::to_string);
        Some(match name {
            "home" => Page::Home,
            "streams" => Page::Streams,
            "category" => match arg {
                Some(a) => Page::Category(a),
                None => Page::CategoryIndex,
            },
            "tag" => Page::Tag(arg?),
            "search" => Page::Search(arg.unwrap_or_default()),
            "account" if arg.as_deref() == Some("profile") => Page::AccountProfile,
            "account" => Page::Account,
            "widgets" => Page::Widgets,
            "upload" => Page::Upload,
            "profile" => Page::Profile(arg?),
            "live" => match arg {
                Some(a) => Page::LiveIntro(crate::live_screen::intro_step(&a)?),
                None => Page::Live,
            },
            "videos" => Page::Videos,
            "shorts" => Page::Shorts,
            "video" => Page::Video(arg?),
            "short" => Page::Short(arg?),
            "stream" => Page::Stream(arg?),
            "providers" => Page::Providers,
            "app" => Page::Download,
            "summary" => Page::Summary(arg?),
            "popout" => Page::Popout(arg?),
            "doc" => Page::Doc(arg?),
            "tos" | "privacy" | "privacy-youtube" | "delete-account" | "faq" => {
                Page::Doc(name.to_string())
            }
            "not-found" => Page::NotFound,
            _ => return None,
        })
    }

    pub fn dest(&self) -> Dest {
        match self {
            Page::CategoryIndex | Page::Category(_) => Dest::Categories,
            Page::Account | Page::AccountProfile => Dest::Account,
            Page::Live | Page::LiveIntro(_) => Dest::Live,
            Page::Videos => Dest::Videos,
            Page::Shorts => Dest::Shorts,
            _ => Dest::Streams,
        }
    }

    pub fn of(dest: Dest) -> Page {
        match dest {
            Dest::Streams => Page::Streams,
            Dest::Videos => Page::Videos,
            Dest::Shorts => Page::Shorts,
            Dest::Categories => Page::CategoryIndex,
            Dest::Live => Page::Live,
            Dest::Account => Page::Account,
        }
    }

    pub fn nav_index(&self) -> usize {
        if matches!(
            self,
            Page::NotFound
                | Page::Tag(_)
                | Page::Search(_)
                | Page::Providers
                | Page::Download
                | Page::Summary(_)
                | Page::Doc(_)
                | Page::Widgets
                | Page::Upload
                | Page::Profile(_)
                | Page::Video(_)
                | Page::Short(_)
        ) {
            return usize::MAX;
        }
        match self.dest() {
            Dest::Streams => 0,
            Dest::Videos => 1,
            Dest::Shorts => 2,
            Dest::Categories => 3,
            Dest::Live | Dest::Account => usize::MAX,
        }
    }
}

#[derive(Clone, Debug)]
pub struct View {
    pub links: Links,
    pub page: Page,
    pub streams: Vec<Stream>,
    pub now: u64,
    pub tile_w: f32,
    pub loading: bool,
    pub failures: Vec<(String, String)>,
    pub unreachable: bool,
    pub keyboard_dp: Option<f32>,
    pub size_dp: (f32, f32),
    pub social: Social,
    pub theme: Theme,
    pub previewing: bool,
    pub settling: bool,
    pub avatar: Option<String>,
    pub signed_in: bool,
    pub grown_up: bool,
    pub hovered: Id,
    pub lists: crate::relations::MyLists,
    pub clip_playing: Option<usize>,
    pub tr: Translator,
    pub toasts: Vec<ToastView>,
}

impl View {
    pub fn new(page: Page, streams: Vec<Stream>, now: u64) -> View {
        View {
            links: Links::default(),
            page,
            streams,
            now,
            tile_w: 0.0,
            loading: false,
            failures: Vec::new(),
            unreachable: false,
            keyboard_dp: None,
            size_dp: (0.0, 0.0),
            social: Social::default(),
            theme: Theme::cinema(),
            previewing: false,
            settling: false,
            avatar: None,
            signed_in: false,
            grown_up: false,
            hovered: Id::default(),
            lists: Default::default(),
            clip_playing: None,
            tr: Translator::default(),
            toasts: Vec::new(),
        }
    }

    pub fn sorted(&self, window: u64) -> Sorted {
        sort_streams(&self.streams, self.now, window)
    }

    pub fn sections(&self) -> Vec<(&'static str, Vec<Stream>)> {
        let week = || self.sorted(FEED_WINDOW_SECS);
        match &self.page {
            Page::Home | Page::Streams => {
                let live = week().live;
                let following = self.following(&live);
                let rest = live
                    .into_iter()
                    .filter(|s| !following.iter().any(|f| f.id == s.id))
                    .collect();
                vec![("Following", following), ("Live", rest)]
            }
            Page::Category(id) => {
                let Some(c) = category(id) else {
                    return Vec::new();
                };
                let items = week()
                    .live
                    .into_iter()
                    .filter(|s| s.has_any_tag(c.tags))
                    .collect();
                vec![("Live now", items)]
            }
            Page::Tag(tag) => {
                let items = week()
                    .live
                    .into_iter()
                    .filter(|s| s.tags.iter().any(|x| x.eq_ignore_ascii_case(tag)))
                    .collect();
                vec![("Live", items)]
            }
            Page::Search(term) => {
                let sorted = self.sorted(self.now);
                let needle = term.to_lowercase();
                let pick = |v: Vec<Stream>| {
                    v.into_iter()
                        .filter(|s| {
                            s.title.to_lowercase().contains(&needle)
                                || s.summary.to_lowercase().contains(&needle)
                                || s.tags.iter().any(|x| x.to_lowercase().contains(&needle))
                        })
                        .collect()
                };
                vec![
                    ("Live", pick(sorted.live)),
                    ("Planned", pick(sorted.planned)),
                    ("Ended", pick(sorted.ended)),
                ]
            }
            _ => Vec::new(),
        }
    }

    pub fn video(&self, key: &str) -> Option<&Video> {
        self.social.videos.iter().find(|v| v.key == key)
    }

    pub fn age_gated(&self, page: &Page) -> bool {
        matches!(page, Page::Stream(id) if !self.grown_up
            && self.streams.iter().any(|s| &s.id == id && s.content_warning))
    }

    pub fn videos(&self, shorts: bool) -> Vec<&crate::browse::Video> {
        self.social
            .videos
            .iter()
            .filter(|v| v.short == shorts)
            .collect()
    }

    pub fn subscribed(&self, shorts: bool) -> Vec<&crate::browse::Video> {
        let mut videos = self.videos(shorts);
        videos.retain(|v| self.social.follows.contains(&v.host));
        videos
    }

    pub fn featured(&self) -> Option<Stream> {
        let live = self.sorted(FEED_WINDOW_SECS).live;
        pick_featured(&live, &self.social.zaps).cloned()
    }

    pub fn following(&self, live: &[Stream]) -> Vec<Stream> {
        if !self.social.signed_in {
            return Vec::new();
        }
        live.iter()
            .filter(|s| self.social.follows.contains(&s.host))
            .cloned()
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThumbSource {
    Stream(Option<String>),
    TileBadges {
        left: Option<crate::badge::Tagged>,
        right: Option<crate::badge::Tagged>,
    },
    Category([u32; 3]),
    Avatar {
        url: Option<String>,
    },
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbLayer {
    List,
    Pinned,
    Site,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub id: Id,
    pub source: ThumbSource,
    pub opens: Option<(Id, Page)>,
    pub layer: ThumbLayer,
}

impl Thumb {
    pub fn link(id: Id, page: Page) -> Thumb {
        Thumb::new(id, ThumbSource::Link, Some((id, page))).layer(ThumbLayer::Site)
    }

    pub fn new(id: Id, source: ThumbSource, opens: Option<(Id, Page)>) -> Thumb {
        Thumb {
            id,
            source,
            opens,
            layer: ThumbLayer::List,
        }
    }

    pub fn layer(mut self, layer: ThumbLayer) -> Thumb {
        self.layer = layer;
        self
    }
}

impl ThumbSource {
    pub fn avatar(url: Option<&str>) -> ThumbSource {
        ThumbSource::Avatar {
            url: url.map(str::to_string),
        }
    }
}

pub fn go_live() -> Id {
    Id::new("go-live")
}
pub fn create() -> Id {
    Id::new("header-create")
}
pub fn create_menu() -> Id {
    Id::new("create-menu")
}
pub fn create_item(i: usize) -> Id {
    Id::new("create-menu-item").index(i as u32)
}
pub fn language_button() -> Id {
    Id::new("header-language")
}
pub fn language_menu() -> Id {
    Id::new("language-menu")
}
pub fn language_scroll() -> Id {
    Id::new("language-menu-scroll")
}
pub fn language_item(i: usize) -> Id {
    Id::new("language-menu-item").index(i as u32)
}
pub fn header_profile() -> Id {
    Id::new("header-profile")
}
pub fn account_menu() -> Id {
    Id::new("account-menu")
}
pub fn account_menu_item(i: usize) -> Id {
    Id::new("account-menu-item").index(i as u32)
}
pub fn account_menu_divider(i: usize) -> Id {
    Id::new("account-menu-divider").index(i as u32)
}
pub fn age_yes() -> Id {
    Id::new("age-yes")
}
pub fn age_no() -> Id {
    Id::new("age-no")
}
pub fn video_card(i: usize) -> Id {
    Id::new("video-card").index(i as u32)
}
pub fn video_filter(i: usize) -> Id {
    Id::new("video-filter").index(i as u32)
}
pub fn video_avatar(i: usize) -> Id {
    Id::new("video-avatar").index(i as u32)
}
pub fn hamburger() -> Id {
    Id::new("hamburger")
}
pub fn logo() -> Id {
    Id::new("logo")
}
pub fn nav_dialog() -> Id {
    Id::new("nav-dialog")
}
pub fn drawer_panel() -> Id {
    Id::new("drawer-panel")
}
pub fn drawer_close() -> Id {
    Id::new("drawer-close")
}
pub fn root() -> Id {
    Id::new("shell-root")
}
pub fn tabs_scroll() -> Id {
    Id::new("tabs-scroll")
}
pub fn nav_entry(i: usize) -> Id {
    Id::new("nav-entry").index(i as u32)
}
pub fn follow_row(i: usize) -> Id {
    Id::new("follow").index(i as u32)
}
pub fn card_avatar(i: usize) -> Id {
    Id::new("card-avatar").index(i as u32)
}
pub fn zap_badge_icon(i: usize) -> Id {
    Id::new("zap-badge").index(i as u32)
}
pub fn featured_watch() -> Id {
    Id::new("featured-watch")
}
pub fn login_button() -> Id {
    Id::new("login")
}
pub fn zap_panel() -> Id {
    Id::new("zap-panel")
}
pub fn search_field() -> Id {
    Id::new("search-field")
}
pub fn search_go() -> Id {
    Id::new("search-go")
}
pub fn list() -> Id {
    Id::new("list")
}
pub fn show_more() -> Id {
    Id::new("show-more")
}
pub fn page_search() -> Id {
    Id::new("page-search")
}
pub fn page_search_go() -> Id {
    Id::new("page-search-go")
}
pub fn popular_scroll() -> Id {
    Id::new("popular-scroll")
}
pub fn popular_avatar(i: usize) -> Id {
    Id::new("popular-avatar").index(i as u32)
}
pub fn nav() -> Id {
    Id::new("nav")
}
pub fn tab(i: usize) -> Id {
    Id::new("tab").index(i as u32)
}
pub fn chip(i: usize) -> Id {
    Id::new("chip").index(i as u32)
}
pub fn card(i: usize) -> Id {
    Id::new("card").index(i as u32)
}
pub fn thumb(i: usize) -> Id {
    Id::new("thumb").index(i as u32)
}
pub fn tile(i: usize) -> Id {
    Id::new("cat-tile").index(i as u32)
}
pub fn featured() -> Id {
    Id::new("featured")
}

pub fn card_host(i: usize) -> Id {
    Id::new("card-host").index(i as u32)
}

pub fn video_host(i: usize) -> Id {
    Id::new("video-host").index(i as u32)
}

pub struct Pane<'a> {
    pub thumbs: &'a mut Vec<Thumb>,
    pub account: &'a mut AccountScreen,
    pub live: &'a mut crate::live_screen::LiveScreen,
    pub providers: &'a mut crate::providers_page::ProvidersScreen,
    pub watch: Option<&'a crate::stream_page::Watch>,
    pub chat: Option<&'a crate::chat_screen::ChatScreen>,
    pub share: Option<&'a crate::share::Share>,
    pub reel: Option<&'a Reel>,
    pub waiting: Option<&'a crate::stream_page::Watch>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub page: Page,
    pub search_text: String,
    pub flyout: bool,
    pub account_menu: bool,
    pub create_menu: bool,
    pub language_menu: bool,
    pub language_pick: Option<&'static str>,
    pub widgets: WidgetsState,
    pub upload: UploadState,
    pub past: (String, usize),
    pub profile_tab: (String, usize),
    pub lists: Lists,
    pub open_link: Option<String>,
}

impl Shell {
    pub fn new(page: Page) -> Shell {
        Shell {
            search_text: match &page {
                Page::Search(t) => t.clone(),
                _ => String::new(),
            },
            page,
            flyout: false,
            account_menu: false,
            create_menu: false,
            language_menu: false,
            language_pick: None,
            widgets: WidgetsState::default(),
            upload: UploadState::default(),
            past: (String::new(), PAST_PAGE),
            profile_tab: (String::new(), 0),
            lists: Lists::default(),
            open_link: None,
        }
    }

    fn follow_link(&mut self, r: &Responses, links: &Links) {
        match links.take_clicked(r) {
            Some(Target::Profile(key)) => {
                self.page = Page::Profile(key);
                self.flyout = false;
            }
            Some(Target::Url(url)) => self.open_link = Some(url),
            None => {}
        }
    }

    pub fn open_from(&mut self, r: &Responses, thumbs: &[Thumb]) {
        for th in thumbs {
            if let Some((c, s)) = &th.opens
                && r.clicked(*c)
            {
                self.page = s.clone();
                self.flyout = false;
            }
        }
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
        for (i, all) in [true, false].into_iter().enumerate() {
            if r.clicked(video_filter(i)) {
                self.lists.of_mut(self.page == Page::Shorts).all = all;
            }
        }
        for (i, store) in crate::download_page::STORES.iter().enumerate() {
            if r.clicked(crate::download_page::store_plate(i))
                || r.clicked(crate::download_page::store_badge(i))
            {
                self.open_link = Some(store.link.to_string());
            }
        }
        if r.clicked(hamburger()) {
            self.flyout = !self.flyout;
        }
        if r.cancelled(nav_dialog()) || r.clicked(drawer_close()) {
            self.flyout = false;
        }
        for (i, (_, dest, _)) in NAV_ENTRIES.iter().enumerate() {
            if r.clicked(nav_entry(i)) {
                self.page = Page::of(*dest);
                self.flyout = false;
            }
        }
        if r.clicked(logo()) {
            self.page = Page::Home;
        }
        for (i, c) in CATEGORIES.iter().enumerate() {
            if r.clicked(chip(i + 1)) || r.clicked(tile(i)) {
                self.page = Page::Category(c.id.to_string());
            }
        }
        if r.clicked(chip(0)) {
            self.page = Page::Streams;
        }
        if r.clicked(header_profile()) {
            self.account_menu = !self.account_menu;
        }
        if r.cancelled(account_menu()) {
            self.account_menu = false;
        }
        if r.clicked(create()) {
            self.create_menu = !self.create_menu;
        }
        if r.cancelled(create_menu()) {
            self.create_menu = false;
        }
        for (i, (_, _, page)) in home::CREATE_ITEMS.iter().enumerate() {
            if r.clicked(create_item(i)) {
                self.page = page.clone();
                self.create_menu = false;
            }
        }
        if r.clicked(language_button()) {
            self.language_menu = !self.language_menu;
        }
        if r.cancelled(language_menu()) {
            self.language_menu = false;
        }
        for (i, language) in crate::i18n::LANGUAGES.iter().enumerate() {
            if r.clicked(language_item(i)) {
                self.language_pick = Some(language.code);
                self.language_menu = false;
            }
        }
        if r.clicked(account_tab(0)) {
            self.page = Page::Account;
        }
        if r.clicked(account_tab(1)) {
            self.page = Page::AccountProfile;
        }
        if r.clicked(go_live()) {
            self.page = Page::Live;
        }
        if r.clicked(back_streams()) {
            self.page = Page::Streams;
        }
        if r.clicked(show_more()) {
            match &self.page {
                Page::Category(id) => self.past = (id.clone(), self.past_shown(id) + PAST_MORE),
                Page::Profile(id) => self.past = (id.clone(), self.past_shown(id) + PAST_PAGE),
                _ => {}
            }
        }
        if let Page::Profile(id) = &self.page
            && let Some(i) =
                (0..profile_page::TABS.len()).find(|i| r.clicked(profile_page::tab(*i)))
        {
            self.profile_tab = (id.clone(), i);
        }
        if r.clicked(page_search_go()) || r.activated(page_search()) {
            let text = q.field_text(page_search()).trim().to_string();
            if !text.is_empty() {
                self.page = Page::Search(text);
            }
        }
        if r.clicked(search_go()) || r.activated(search_field()) {
            let text = q.field_text(search_field()).trim().to_string();
            if !text.is_empty() {
                self.page = Page::Search(text);
            }
        }
    }

    pub fn apply_menu(&mut self, r: &Responses, account: &mut AccountScreen) {
        if r.clicked(login_button()) {
            account.notice.clear();
            account.login.show(login_screen::Step::Welcome);
        }
        for (i, (label, _)) in home::MENU_ITEMS.iter().enumerate() {
            if !r.clicked(account_menu_item(i)) {
                continue;
            }
            self.account_menu = false;
            match *label {
                msg::PROFILE => {
                    self.page = account
                        .session
                        .as_ref()
                        .and_then(|s| PublicKey::parse(&s.npub).ok())
                        .map_or(Page::Account, |k| Page::Profile(k.to_hex()))
                }
                msg::SETTINGS => self.page = Page::Account,
                msg::FAQ => self.page = Page::Doc("faq".to_string()),
                msg::CHAT => self.open_link = Some(home::CHAT_ROOM_URL.to_string()),
                msg::LOGOUT => account.intents.push(crate::account_screen::Intent::SignOut),
                other => tracing::error!(item = other.id, "account menu item has no action"),
            }
        }
    }

    pub fn build(
        &mut self,
        t: &mut Tree,
        input: (&Responses, &Query),
        class: SizeClass,
        view: &mut View,
        pane: &mut Pane,
    ) {
        let (r, q) = input;
        self.apply(r, q);
        self.lists.apply(r, q, &self.page, view);
        self.apply_menu(r, pane.account);
        if let Some(link) = login_screen::apply(r, q, pane.account) {
            self.open_link = Some(link.to_string());
        }
        if self.page == Page::Widgets {
            self.widgets.apply(r, q, pane.account);
        }
        if self.page == Page::Upload {
            self.upload.apply(r, q);
            if pane.account.session.is_none() && !self.upload.intents.is_empty() {
                self.upload.refuse_signed_out();
                pane.account.notice.clear();
                pane.account.login.show(login_screen::Step::Welcome);
            }
        } else {
            self.upload.close();
        }
        self.open_from(r, pane.thumbs);
        pane.thumbs.clear();
        self.follow_link(r, &view.links);
        if let Some(chat) = pane.chat {
            self.follow_link(r, &chat.links);
        }
        if self.page == Page::Live {
            self.follow_link(r, &pane.live.wallet.links);
        }
        if r.clicked(age_yes()) {
            tracing::info!("content warning accepted");
            view.grown_up = true;
        }
        if r.clicked(age_no()) {
            tracing::info!("content warning declined");
            self.page = Page::Home;
        }
        view.page = self.page.clone();
        let view = &*view;
        if view.age_gated(&view.page) {
            crate::stream_page::age_gate(t, root(), view.size_dp.0);
            return;
        }
        if matches!(view.page, Page::Popout(_)) {
            t.col()
                .id(root())
                .align_self(Align::Stretch, Align::Stretch)
                .align(Align::Stretch);
            if let Some(chat) = pane.chat {
                chat.popout(t);
            }
            t.end();
            if let Some(chat) = pane.chat {
                chat_overlays(t, q, view, chat);
            }
            return;
        }
        let desk = home::has_side(view.size_dp.0);
        if desk {
            self.flyout = false;
        }
        t.col()
            .id(root())
            .align_self(Align::Stretch, Align::Stretch)
            .align(Align::Stretch);
        let watching = matches!(&view.page, Page::Stream(id)
            if view.loading || view.streams.iter().any(|s| &s.id == id));
        let full_screen = pane.watch.is_some_and(|w| w.full_screen);
        let filled = match &view.page {
            Page::Short(_) => crate::shorts_page::is_phone(view.size_dp.0),
            Page::Video(_) => false,
            _ => watching,
        };
        if !full_screen && (desk || !filled) {
            home::header(t, view);
        }
        t.row().expand().align(Align::Stretch);
        if desk && !full_screen {
            home::side(t, view, pane.thumbs);
        }
        self.main(t, input, class, view, pane);
        t.end();
        t.end();
        if self.flyout {
            home::drawer(t, view, pane.thumbs);
        }
        if self.account_menu && view.signed_in {
            home::account_menu(t, view);
        }
        if self.create_menu && view.signed_in {
            home::create_menu(t, view);
        }
        if self.language_menu {
            home::language_menu(t, view);
        }
        if !view.toasts.is_empty() {
            t.toasts(&view.toasts, TOAST_LINES);
        }
        if let (Page::Short(_), Some(reel)) = (&view.page, pane.reel) {
            shown_reel(view, reel, (pane.watch, pane.waiting), pane.chat).overlay(t, pane.thumbs);
        }
        if let (
            Page::Stream(_) | Page::Profile(_) | Page::Video(_) | Page::Short(_) | Page::Live,
            Some(chat),
        ) = (&view.page, pane.chat)
        {
            chat_overlays(t, q, view, chat);
        }
        if let (Page::Stream(_) | Page::Video(_) | Page::Short(_) | Page::Live, Some(share)) =
            (&view.page, pane.share)
        {
            share.build(t);
        }
        if matches!(view.page, Page::Profile(_) | Page::Live) {
            crate::relations::dialog(t, &view.lists);
        }
        if view.page == Page::Upload {
            crate::upload_page::dialog(t, q, &self.upload);
        }
        if matches!(view.page, Page::Live | Page::LiveIntro(_)) {
            pane.live.sheet(
                t,
                crate::dashboard_settings::Outside {
                    view,
                    providers: pane.providers,
                    thumbs: pane.thumbs,
                },
            );
        }
        login_screen::build(t, q, pane.account);
    }

    fn main(
        &self,
        t: &mut Tree,
        input: (&Responses, &Query),
        class: SizeClass,
        view: &View,
        pane: &mut Pane,
    ) {
        let (r, q) = input;
        let Pane {
            thumbs,
            account,
            live,
            providers,
            watch,
            chat,
            reel,
            waiting,
            ..
        } = pane;
        for (i, p) in view.social.providers.iter().enumerate() {
            if r.clicked(crate::providers_page::load_button(i)) {
                providers.intents.push(p.coordinate.clone());
            }
            if r.clicked(crate::providers_page::select_button(i)) {
                providers.chosen = Some(p.url.clone());
            }
        }
        t.col().expand().align(Align::Stretch);
        if let Page::Stream(id) = &view.page {
            let rail = home::side_width(view);
            match view.streams.iter().find(|s| &s.id == id) {
                Some(s) => {
                    crate::stream_page::build(t, view, rail, s, *watch, *chat);
                    for id in crate::stream_page::owner_links() {
                        thumbs.push(Thumb::link(id, Page::Profile(s.host.clone())));
                    }
                    for (i, tag) in crate::stream_page::chip_tags(s).enumerate() {
                        let id = crate::stream_page::tag_chip(i);
                        thumbs.push(Thumb::link(id, Page::Tag(tag.clone())));
                    }
                }
                None if view.loading => crate::stream_page::loading(t, view, rail),
                None => not_found(t, view),
            }
            t.end();
            return;
        }
        if let Some(key) = view.page.clip() {
            match (&view.page, reel, view.video(key)) {
                (Page::Short(_), Some(reel), Some(_)) => {
                    shown_reel(view, reel, (*watch, *waiting), *chat).build(t, thumbs)
                }
                (Page::Video(_), _, Some(v)) => {
                    crate::video_page::build(t, view, v, *watch, *chat, thumbs)
                }
                (_, _, None) if !view.loading => not_found(t, view),
                _ => crate::video_page::loading(t),
            }
            t.end();
            return;
        }
        if let Page::Summary(id) = &view.page {
            crate::summary_page::build(t, view, id, *chat);
            t.end();
            return;
        }
        if matches!(view.page, Page::Account | Page::AccountProfile) {
            account.build(t, (r, q), &view.page, view.size_dp.0);
            t.end();
            return;
        }
        if matches!(view.page, Page::Live | Page::LiveIntro(_)) {
            let around = crate::dashboard_live::Around {
                view,
                watch: *watch,
                chat: *chat,
            };
            live.build(t, r, q, class, &around);
            t.end();
            return;
        }
        if let Page::Doc(name) = &view.page
            && let Some(doc) = crate::prose_page::doc(name)
        {
            crate::prose_page::build(t, view, &doc);
            t.end();
            return;
        }
        match &view.page {
            Page::Widgets => crate::widgets_page::build(t, q, view, account, &self.widgets),
            Page::Upload => {
                let viewer = account
                    .session
                    .as_ref()
                    .and_then(|s| nostr::key::PublicKey::parse(&s.npub).ok())
                    .map(|k| k.to_hex());
                crate::upload_page::build(t, q, view, viewer.as_deref(), &self.upload)
            }
            Page::Profile(id) => {
                let tab = if self.profile_tab.0 == *id {
                    self.profile_tab.1
                } else {
                    0
                };
                let shown = (tab, self.past_shown(id));
                profile_page::build(t, q, view, id, shown, thumbs)
            }
            Page::Home | Page::Streams => home::page(t, q, view, thumbs),
            Page::CategoryIndex => self.category_index(t, view),
            Page::Category(_) | Page::Tag(_) | Page::Search(_) => {
                self.content_page(t, q, view, thumbs)
            }
            Page::Videos => self.videos_page(t, q, view, false, thumbs),
            Page::Shorts => self.videos_page(t, q, view, true, thumbs),
            Page::Account
            | Page::AccountProfile
            | Page::Live
            | Page::LiveIntro(_)
            | Page::Stream(_)
            | Page::Video(_)
            | Page::Short(_)
            | Page::Summary(_)
            | Page::Popout(_)
            | Page::Doc(_) => {}
            Page::Providers => self.providers_page(t, view, providers, thumbs),
            Page::Download => crate::download_page::build(t, view),
            Page::NotFound => not_found(t, view),
        }
        t.end();
    }

    fn category_index(&self, t: &mut Tree, view: &View) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        let small = view.size_dp.0 < home::SM_DP;
        t.scroll(list()).part("page_scroll").expand();
        t.row();
        t.col()
            .part(if small { "page_small" } else { "page" })
            .flex(1.0);
        t.label(&view.tr.text(msg::CATEGORIES))
            .part("page_title_text")
            .named("title");
        crate::content_pages::note(t, view, "", "");
        t.grid(1)
            .part("covers")
            .auto_fill(CATEGORY_MIN_DP)
            .least_share(CATEGORY_MIN_SHARE)
            .named("grid");
        for (i, c) in CATEGORIES.iter().enumerate() {
            let (count, watching) = category_live_count(&sorted.live, c);
            let cover = if has_cover(c.id) {
                "cover_plain".to_string()
            } else {
                format!("cover_{}", c.id)
            };
            let picture = has_cover(c.id).then(|| format!("{COVER}{}", c.id));
            let badge = view.tr.with(msg::N_LIVE, &[("n", &count.to_string())]);
            let note = if count == 0 {
                view.tr.text(msg::NOBODY_LIVE)
            } else if watching > 0 {
                view.tr
                    .with(msg::N_WATCHING, &[("n", &compact_sats(watching))])
            } else {
                view.tr.text(msg::LIVE_NOW)
            };
            t.cover_card(&CoverCard {
                id: Some(tile(i)),
                name: &format!("category.{i}"),
                cover: &cover,
                picture: picture.as_deref(),
                badge: Some(Tag {
                    part: if count > 0 { "tag" } else { "tag_none" },
                    icon: None,
                    text: if count > 0 { &badge } else { "" },
                }),
                title: &view.tr.category(c.name),
                note: &note,
            });
        }
        t.end();
        t.end();
        t.end();
        t.end();
    }

    pub(crate) fn past_shown(&self, id: &str) -> usize {
        if self.past.0 == id {
            self.past.1
        } else {
            PAST_PAGE
        }
    }
}

pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn shown_reel<'a>(
    view: &'a View,
    reel: &'a Reel,
    (watch, waiting): (
        Option<&'a crate::stream_page::Watch>,
        Option<&'a crate::stream_page::Watch>,
    ),
    chat: Option<&'a crate::chat_screen::ChatScreen>,
) -> crate::shorts_page::Shown<'a> {
    crate::shorts_page::Shown {
        view,
        reel,
        watch,
        waiting,
        chat,
    }
}

fn chat_overlays(t: &mut Tree, q: &Query, view: &View, chat: &crate::chat_screen::ChatScreen) {
    if chat.emoji.open {
        chat.emoji.build(t, q, &chat.log.emoji_pool());
    }
    let host = match &view.page {
        Page::Stream(id) | Page::Popout(id) => view
            .streams
            .iter()
            .find(|s| &s.id == id)
            .map(|s| s.host.as_str()),
        Page::Profile(id) => Some(id.as_str()),
        Page::Video(key) | Page::Short(key) => view.video(key).map(|v| v.host.as_str()),
        _ => None,
    };
    let host = chat.zap.to.as_ref().map(|to| to.author.as_str()).or(host);
    let name = host.map(|h| view.social.name(h)).unwrap_or_default();
    chat.sheet(t, &name);
}

pub fn back_streams() -> Id {
    Id::new("notfound-back")
}

pub fn not_found(t: &mut Tree, view: &View) {
    let small = view.size_dp.0 < 640.0;
    t.scroll(list()).expand();
    t.row();
    t.col()
        .part(if small { "notfound_small" } else { "notfound" })
        .align(Align::Start)
        .named("notfound");
    t.text("notfound_code", "404").named("code");
    t.text("notfound_title", "Nothing here").named("title");
    t.text(
        "notfound_text",
        "This page does not exist, or the stream it pointed to has gone.",
    )
    .named("text");
    t.action_button(
        "notfound_button",
        back_streams(),
        "button",
        None,
        "Back to streams",
    );
    t.end();
    t.end();
    t.end();
}

pub fn route(path: &str) -> Option<Page> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let seg: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match seg.as_slice() {
        [] => Some(Page::Home),
        ["debug"] | ["embed", _] => None,
        ["streams"] => Some(Page::Streams),
        ["videos"] => Some(Page::Videos),
        ["shorts"] => Some(Page::Shorts),
        ["t", tag] => Some(Page::Tag(tag.to_string())),
        ["search"] => Some(Page::Search(String::new())),
        ["search", term] => Some(Page::Search(term.to_string())),
        ["category"] => Some(Page::CategoryIndex),
        ["providers"] => Some(Page::Providers),
        ["app"] => Some(Page::Download),
        ["category", id] => Some(Page::Category(id.to_string())),
        ["settings"] => Some(Page::Account),
        ["widgets"] => Some(Page::Widgets),
        ["upload"] => Some(Page::Upload),
        ["settings", "profile"] => Some(Page::AccountProfile),
        ["tos"] => Some(Page::Doc("tos".to_string())),
        ["privacy"] => Some(Page::Doc("privacy".to_string())),
        ["privacy-youtube-widget"] => Some(Page::Doc("privacy-youtube".to_string())),
        ["delete-account"] => Some(Page::Doc("delete-account".to_string())),
        ["faq"] => Some(Page::Doc("faq".to_string())),
        ["p", id] => {
            Some(PublicKey::parse(id).map_or(Page::NotFound, |k| Page::Profile(k.to_hex())))
        }
        [id] if is_stream_id(id) => Some(Page::Stream(id.to_string())),
        [id] if clip_link(id).is_some() => clip_link(id),
        ["summary", id] if is_stream_id(id) => Some(Page::Summary(id.to_string())),
        ["chat", id] if is_stream_id(id) => Some(Page::Popout(id.to_string())),
        _ => Some(Page::NotFound),
    }
}

fn clip_link(link: &str) -> Option<Page> {
    use nostr_sdk::prelude::{FromBech32, Nip19};
    let (kind, key) = match Nip19::from_bech32(link).ok()? {
        Nip19::Event(e) => (e.kind?.as_u16(), e.event_id.to_hex()),
        Nip19::Coordinate(c) => (c.kind.as_u16(), c.to_string()),
        _ => return None,
    };
    if SHORT_KINDS.contains(&kind) {
        Some(Page::Short(key))
    } else {
        VIDEO_KINDS.contains(&kind).then_some(Page::Video(key))
    }
}

fn is_stream_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sample_arg(name: &str) -> Option<&'static str> {
    match name {
        "category" => Some("music"),
        "tag" => Some("music"),
        "search" => Some("radio"),
        "stream" | "summary" | "popout" => Some(SAMPLE_STREAM_ID),
        "profile" => Some(SAMPLE_PUBKEY),
        "video" => Some(SAMPLE_VIDEO),
        "short" => Some(SAMPLE_SHORT),
        _ => None,
    }
}

pub fn status_badge(s: &Stream) -> Option<(Mark, String)> {
    let mark = if s.status == Status::Live {
        Mark::Dot
    } else {
        Mark::None
    };
    Some((mark, badge_text(s)))
}

pub fn badge_text(s: &Stream) -> String {
    match (s.status, s.watching) {
        (Status::Live, Some(w)) => format!("{w} watching"),
        (Status::Live, None) => "Live".to_string(),
        (Status::Planned, _) => "Planned".to_string(),
        (Status::Ended, _) => "Ended".to_string(),
        _ => "Stream".to_string(),
    }
}

pub fn short(host: &str) -> String {
    host.chars().take(8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_names_cover_every_page_variant() {
        let pages = [
            Page::parse("home", None),
            Page::parse("streams", None),
            Page::parse("category", None),
            Page::parse("category", Some("music")),
            Page::parse("tag", Some("x")),
            Page::parse("search", Some("x")),
            Page::parse("live", None),
        ];
        for p in pages {
            assert!(PAGE_NAMES.contains(&p.unwrap().name()));
        }
        assert!(Page::parse("tag", None).is_none());
        assert!(Page::parse("nope", None).is_none());
    }
}
