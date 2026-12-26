use std::collections::BTreeMap;

use glass_bench::Theme;
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::ui::Icon;
use glass_bench::widgets::{Align, Id, Metrics, Query, Responses, Space, Tree};

use crate::account_screen::AccountScreen;
use crate::browse::{Social, compact_sats};
use crate::model::{
    CATEGORIES, FEED_WINDOW_SECS, Sorted, Status, Stream, category, category_live_count,
    coordinate, pick_featured, sort_streams,
};
use glass_bench::ui::BadgeMark as Mark;

pub const PAGE_NAMES: [&str; 10] = [
    "home", "category", "tag", "search", "streams", "account", "stream", "live", "videos", "shorts",
];
pub const SAMPLE_STREAM_ID: &str =
    "12903c1c23ffd5bff499cf4287d034e2b7539dd27ea428d189be7b7c354dc451";
pub const LIVE_TAB: usize = 2;
pub const ACCOUNT_TAB: usize = 3;
pub const SEARCH_FLEX: f32 = 100.0;
pub const TAB_NAMES: [&str; 4] = ["Streams", "Categories", "Go live", "You"];

pub fn tab_marks() -> [Icon; 4] {
    [Dest::Streams, Dest::Categories, Dest::Live, Dest::Account].map(Dest::icon)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Streams,
    Videos,
    Shorts,
    Categories,
    Live,
    Account,
}

impl Dest {
    pub fn icon(self) -> Icon {
        match self {
            Dest::Streams => Icon::Signal,
            Dest::Videos => Icon::PlayCircle,
            Dest::Shorts => Icon::Film,
            Dest::Categories => Icon::Grid,
            Dest::Live => crate::theme::live_icon(),
            Dest::Account => crate::theme::user_icon(),
        }
    }
}

pub const NAV_ENTRIES: [(&str, Dest); 6] = [
    ("Streams", Dest::Streams),
    ("Videos", Dest::Videos),
    ("Shorts", Dest::Shorts),
    ("Categories", Dest::Categories),
    ("Go live", Dest::Live),
    ("You", Dest::Account),
];
pub const FLYOUT_ENTRIES: usize = 4;
pub const FLYOUT_WIDTH_DP: f32 = 280.0;
pub const ZAP_PANEL_WIDTH_DP: f32 = 340.0;
pub const ZAP_PANEL_BESIDE_MIN_DP: f32 = 1100.0;
pub const ZAP_PANEL_STACKED_MAX_DP: f32 = 340.0;
pub const ZAP_PANEL_ROWS: usize = 12;
pub const ZAP_ROW_DP: f32 = 52.0;
pub const ZAP_PANEL_HEADER_DP: f32 = 96.0;
pub const WATCH_BUTTON_MIN_DP: f32 = 640.0;
pub const WORDMARK_MIN_DP: f32 = 768.0;
pub const FOLLOWING_ROWS: usize = 10;
pub const NAV_ICON_DP: f32 = 24.0;
pub const LOGO_DP: (f32, f32) = (44.0, 32.0);
pub const ZAP_BADGE_ICON_DP: f32 = 18.0;
pub const FEATURED_SM_MIN_DP: f32 = 640.0;
pub const FEATURED_INSET_DP: (f32, f32) = (20.0, 16.0);
pub const FEATURED_INSET_SM_DP: (f32, f32) = (28.0, 24.0);

fn column_width(view: &View, class: SizeClass, cols: usize) -> f32 {
    view.tile_w * class.columns() as f32 / cols as f32
}

fn card_pitch(theme: &Theme, tile_h: f32) -> f32 {
    let m = Metrics::of(theme);
    let line = m.text_body * m.line;
    let author = theme.avatar_metrics().size.max(line);
    tile_h + 2.0 * line + author + 2.0 * m.md + 2.0 * m.sm + m.md
}

pub fn video_grid(shorts: bool) -> Id {
    Id::new("video-grid").index(shorts as u32)
}

pub fn stream_grid(heading: &str) -> Id {
    Id::new("stream-grid").child(heading)
}

pub fn featured_watch_inset(width_dp: f32) -> (f32, f32) {
    if width_dp >= FEATURED_SM_MIN_DP {
        FEATURED_INSET_SM_DP
    } else {
        FEATURED_INSET_DP
    }
}
pub const SHORT_ASPECT: f32 = 9.0 / 16.0;
pub const NAV_ROW_DP: f32 = 44.0;
pub const RAIL_CHROME_DP: f32 = 120.0;
pub const RAIL_WIDTH_DP: f32 = 208.0;
pub const CONTENT_MAX_DP: f32 = 1560.0;
pub const TILE_ASPECT: f32 = 16.0 / 9.0;
pub const FEATURED_MAX_DP: f32 = 620.0;
pub const FEATURED_ASPECT: f32 = 16.0 / 9.0;
pub const FEATURED_ASPECT_COMPACT: f32 = 4.0 / 3.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Streams,
    CategoryIndex,
    Category(String),
    Tag(String),
    Search(String),
    Account,
    Live,
    Videos,
    Shorts,
    Stream(String),
}

impl Page {
    pub fn name(&self) -> &'static str {
        match self {
            Page::Stream(_) => "stream",
            Page::Home => "home",
            Page::Streams => "streams",
            Page::CategoryIndex | Page::Category(_) => "category",
            Page::Tag(_) => "tag",
            Page::Search(_) => "search",
            Page::Account => "account",
            Page::Live => "live",
            Page::Videos => "videos",
            Page::Shorts => "shorts",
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
            "account" => Page::Account,
            "live" => Page::Live,
            "videos" => Page::Videos,
            "shorts" => Page::Shorts,
            "stream" => Page::Stream(arg?),
            _ => return None,
        })
    }

    pub fn tab(&self) -> usize {
        match self {
            Page::CategoryIndex | Page::Category(_) => 1,
            Page::Account => ACCOUNT_TAB,
            Page::Live => LIVE_TAB,
            _ => 0,
        }
    }

    pub fn dest(&self) -> Dest {
        match self {
            Page::CategoryIndex | Page::Category(_) => Dest::Categories,
            Page::Account => Dest::Account,
            Page::Live => Dest::Live,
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
}

#[derive(Clone, Debug)]
pub struct View {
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
}

impl View {
    pub fn new(page: Page, streams: Vec<Stream>, now: u64) -> View {
        View {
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
        }
    }

    fn sorted(&self, window: u64) -> Sorted {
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

    pub fn videos(&self, shorts: bool) -> Vec<&crate::browse::Video> {
        self.social
            .videos
            .iter()
            .filter(|v| v.short == shorts)
            .collect()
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
    ImageCard {
        url: Option<String>,
        title: String,
        meta: String,
        pill: Option<String>,
        button: Option<String>,
    },
    AccentButton(String),
    TileBadges {
        left: Option<crate::badge::Tagged>,
        right: Option<crate::badge::Tagged>,
    },
    Category([u32; 3]),
    Avatar {
        url: Option<String>,
        ringed: bool,
    },
    Icon(Icon, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbLayer {
    List,
    Pinned,
    Flyout,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub id: Id,
    pub source: ThumbSource,
    pub opens: Option<(Id, String)>,
    pub layer: ThumbLayer,
}

impl Thumb {
    pub fn new(id: Id, source: ThumbSource, opens: Option<(Id, String)>) -> Thumb {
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
            ringed: false,
        }
    }
}

pub fn go_live() -> Id {
    Id::new("go-live")
}
pub fn go_live_icon() -> Id {
    Id::new("go-live-icon")
}
pub fn header_profile() -> Id {
    Id::new("header-profile")
}
pub fn header_avatar() -> Id {
    Id::new("header-avatar")
}

pub fn video_card(i: usize) -> Id {
    Id::new("video-card").index(i as u32)
}
pub fn video_thumb(i: usize) -> Id {
    Id::new("video-thumb").index(i as u32)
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
pub fn nav_entry(i: usize) -> Id {
    Id::new("nav-entry").index(i as u32)
}
pub fn nav_icon(i: usize) -> Id {
    Id::new("nav-icon").index(i as u32)
}
pub fn follow_row(i: usize) -> Id {
    Id::new("follow-row").index(i as u32)
}
pub fn follow_avatar(i: usize) -> Id {
    Id::new("follow-avatar").index(i as u32)
}
pub fn card_avatar(i: usize) -> Id {
    Id::new("card-avatar").index(i as u32)
}
pub fn zap_badge_icon(i: usize) -> Id {
    Id::new("zap-badge-icon").index(i as u32)
}
pub fn featured_watch() -> Id {
    Id::new("featured-watch")
}
pub fn login_button() -> Id {
    Id::new("login-button")
}
pub fn zap_panel() -> Id {
    Id::new("zap-panel")
}
pub fn zap_panel_icon() -> Id {
    Id::new("zap-panel-icon")
}

pub fn top_bar() -> Id {
    Id::new("top-bar")
}
pub fn search_field() -> Id {
    Id::new("search-field")
}
pub fn search_go() -> Id {
    Id::new("search-go")
}
pub fn menu() -> Id {
    Id::new("menu")
}
pub fn list() -> Id {
    Id::new("list")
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
pub fn cat_thumb(i: usize) -> Id {
    Id::new("cat-thumb").index(i as u32)
}
pub fn featured() -> Id {
    Id::new("featured")
}
pub fn featured_thumb() -> Id {
    Id::new("featured-thumb")
}

pub struct Pane<'a> {
    pub thumbs: &'a mut Vec<Thumb>,
    pub account: &'a mut AccountScreen,
    pub live: &'a mut crate::live_screen::LiveScreen,
    pub watch: Option<&'a crate::stream_page::Watch>,
    pub chat: Option<&'a crate::chat_screen::ChatScreen>,
}

pub struct Section<'a> {
    heading: &'a str,
    items: &'a [Stream],
    start: usize,
    loading: bool,
}

impl<'a> Section<'a> {
    pub fn new(heading: &'a str, items: &'a [Stream], start: usize, loading: bool) -> Self {
        Section {
            heading,
            items,
            start,
            loading,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub page: Page,
    pub search_text: String,
    pub flyout: bool,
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
        }
    }

    pub fn open_from(&mut self, r: &Responses, thumbs: &[Thumb]) {
        for th in thumbs {
            if let Some((c, s)) = &th.opens
                && r.clicked(*c)
            {
                self.page = Page::Stream(s.clone());
                self.flyout = false;
            }
        }
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
        if r.clicked(hamburger()) {
            self.flyout = !self.flyout;
        }
        if r.cancelled(nav_dialog()) {
            self.flyout = false;
        }
        for (i, (_, dest)) in NAV_ENTRIES.iter().enumerate() {
            if r.clicked(nav_entry(i)) {
                self.page = Page::of(*dest);
                self.flyout = false;
            }
        }
        if r.clicked(tab(0)) || (r.changed(nav()) && r.index(nav()) == 0) {
            self.page = Page::Streams;
        }
        if r.clicked(tab(1)) || (r.changed(nav()) && r.index(nav()) == 1) {
            self.page = Page::CategoryIndex;
        }
        if r.clicked(tab(LIVE_TAB)) || (r.changed(nav()) && r.index(nav()) == LIVE_TAB as u32) {
            self.page = Page::Live;
        }
        if r.clicked(tab(ACCOUNT_TAB)) || (r.changed(nav()) && r.index(nav()) == ACCOUNT_TAB as u32)
        {
            self.page = Page::Account;
        }
        for (i, c) in CATEGORIES.iter().enumerate() {
            if r.clicked(chip(i + 1)) || r.clicked(tile(i)) {
                self.page = Page::Category(c.id.to_string());
            }
        }
        if r.clicked(chip(0)) {
            self.page = Page::Streams;
        }
        if r.clicked(login_button()) || r.clicked(header_profile()) {
            self.page = Page::Account;
        }
        if r.clicked(go_live()) {
            self.page = Page::Live;
        }
        if r.clicked(search_go()) || r.clicked(menu()) {
            let text = q.field_text(search_field()).trim().to_string();
            if !text.is_empty() {
                self.page = Page::Search(text);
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
        self.open_from(r, pane.thumbs);
        pane.thumbs.clear();
        view.page = self.page.clone();
        let view = &*view;
        t.col()
            .align_self(Align::Stretch, Align::Stretch)
            .align(Align::Stretch);
        self.top_bar(t, class, view, pane);
        if class.side_nav() {
            self.flyout = false;
            t.row().expand().align(Align::Stretch);
            self.rail(t, view, pane.thumbs);
            self.main(t, input, class, view, pane);
            t.end();
            t.end();
        } else {
            self.main(t, input, class, view, pane);
            self.bottom_nav(t, view.page.tab());
            t.end();
            if self.flyout {
                self.flyout_panel(t, view, pane.thumbs);
            }
        }
        if let (Page::Stream(_), Some(chat)) = (&view.page, pane.chat) {
            chat.sheet(t, class);
        }
        if view.page == Page::Live {
            pane.live.sheet(t);
        }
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
            watch,
            chat,
        } = pane;
        t.col().expand().align(Align::Stretch);
        if let Page::Stream(id) = &view.page {
            let layout = crate::stream_page::Layout {
                class,
                size_dp: view.size_dp,
                keyboard_dp: view.keyboard_dp,
                rail_dp: if class.side_nav() { RAIL_WIDTH_DP } else { 0.0 },
                avatar_dp: view.theme.avatar_metrics().size,
            };
            let stream = view.streams.iter().find(|s| &s.id == id);
            let host = stream
                .map(|s| view.social.name(&s.host))
                .unwrap_or_default();
            if stream.is_none() && view.loading {
                t.col().pad(Space::Md);
                t.label("Loading stream").dim();
                t.end();
            } else {
                crate::stream_page::build(t, &layout, stream, &host, *watch, *chat);
            }
            if let Some(s) = stream {
                thumbs.push(Thumb::new(
                    crate::stream_page::host_avatar(),
                    ThumbSource::avatar(view.social.picture(&s.host)),
                    None,
                ));
            }
            t.end();
            return;
        }
        if view.page == Page::Account {
            account.avatar_dp = view.theme.avatar_metrics().large_size;
            let m = Metrics::of(&view.theme);
            account.follow_pitch_dp = m.text_body * m.line + m.xs;
            account.build(t, r, q, class);
            thumbs.push(
                Thumb::new(
                    crate::account_screen::account_avatar(),
                    ThumbSource::Avatar {
                        url: Some(account.profile.picture.clone()).filter(|u| !u.is_empty()),
                        ringed: account.live,
                    },
                    None,
                )
                .layer(ThumbLayer::Pinned),
            );
            t.end();
            return;
        }
        if view.page == Page::Live {
            live.build(t, r, q, class);
            t.end();
            return;
        }
        t.scroll(list()).expand();
        t.col()
            .pad(Space::Md)
            .gap(Space::Md)
            .max_w(CONTENT_MAX_DP)
            .align(Align::Stretch);
        self.relay_notice(t, view);
        match &view.page {
            Page::Home | Page::Streams => self.home(t, q, class, view, thumbs),
            Page::CategoryIndex => self.category_index(t, class, view, thumbs),
            Page::Category(id) => self.category_detail(t, q, class, view, id, thumbs),
            Page::Tag(tag) => self.tag_page(t, q, class, view, tag, thumbs),
            Page::Search(term) => self.search_page(t, q, class, view, term, thumbs),
            Page::Videos => self.videos_page(t, q, class, view, false, thumbs),
            Page::Shorts => self.videos_page(t, q, class, view, true, thumbs),
            Page::Account | Page::Live | Page::Stream(_) => {}
        }
        t.end();
        t.end();
        t.end();
    }

    fn home(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        thumbs: &mut Vec<Thumb>,
    ) {
        if let Some(f) = view.featured() {
            self.featured(t, class, view, &f, thumbs);
        }
        self.chips(t, None);
        let mut at = 0;
        for (name, items) in view.sections() {
            if items.is_empty() && name == "Following" {
                continue;
            }
            at = self.section(
                t,
                q,
                class,
                view,
                Section::new(name, &items, at, view.loading),
                thumbs,
            );
        }
    }

    fn videos_page(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        shorts: bool,
        thumbs: &mut Vec<Thumb>,
    ) {
        t.label(if shorts { "Shorts" } else { "Videos" })
            .text_size(34.0);
        let items = view.videos(shorts);
        if items.is_empty() {
            t.label(if view.loading {
                "Loading"
            } else if view.unreachable {
                "Could not load from any relay"
            } else {
                "Nothing here yet"
            })
            .dim();
            return;
        }
        let aspect = if shorts { SHORT_ASPECT } else { TILE_ASPECT };
        let cols = if shorts {
            class.columns() * 2
        } else {
            class.columns()
        };
        let tile_h = (column_width(view, class, cols) / aspect).max(60.0);
        let grid = video_grid(shorts);
        let pitch = card_pitch(&view.theme, tile_h);
        let window = q.grid_window(grid, items.len(), cols, pitch);
        t.vgrid(grid, items.len(), cols, pitch, window)
            .gap(Space::Md);
        for (i, v) in items.iter().enumerate().take(window.1).skip(window.0) {
            t.card(video_card(i)).gap(Space::Sm).align(Align::Stretch);
            t.custom(video_thumb(i), 0.0, tile_h).w(-1.0);
            thumbs.push(Thumb::new(
                video_thumb(i),
                ThumbSource::Stream(v.image.clone()),
                None,
            ));
            t.label(if v.title.is_empty() {
                "Untitled video"
            } else {
                &v.title
            })
            .wrap_lines(2);
            self.author(t, view, &v.host, video_avatar(i), thumbs);
            t.end();
        }
        t.end();
    }

    fn author(&self, t: &mut Tree, view: &View, host: &str, avatar: Id, thumbs: &mut Vec<Thumb>) {
        t.row().gap(Space::Sm).align(Align::Center);
        let side = view.theme.avatar_metrics().size;
        t.custom(avatar, side, side);
        thumbs.push(Thumb::new(
            avatar,
            ThumbSource::avatar(view.social.picture(host)),
            None,
        ));
        t.label(&view.social.name(host)).dim().wrap_lines(1);
        t.end();
    }

    fn category_index(&self, t: &mut Tree, class: SizeClass, view: &View, thumbs: &mut Vec<Thumb>) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        t.label("Categories").text_size(28.0);
        let cols = class.columns().max(2);
        let tile_w = column_width(view, class, cols);
        t.grid(cols as u32).gap(Space::Md);
        for (i, c) in CATEGORIES.iter().enumerate() {
            let (live, watching) = category_live_count(&sorted.live, c);
            t.card(tile(i)).gap(Space::Sm).align(Align::Stretch);
            t.custom(cat_thumb(i), 0.0, (tile_w * 1.3).max(120.0))
                .w(-1.0);
            thumbs.push(Thumb::new(
                cat_thumb(i),
                ThumbSource::Category(c.gradient),
                None,
            ));
            t.label(c.name);
            let status = if live == 0 && view.loading {
                "Loading".to_string()
            } else if live == 0 {
                "Nobody live".to_string()
            } else {
                format!("{watching} watching")
            };
            t.label(&status).dim();
            t.end();
        }
        t.end();
    }

    fn category_detail(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        id: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        let Some(c) = category(id) else {
            t.label("Category not found").dim();
            return;
        };
        let sorted = view.sorted(FEED_WINDOW_SECS);
        self.chips(t, Some(c.id));
        let (live, watching) = category_live_count(&sorted.live, c);
        t.label(c.name).text_size(34.0);
        t.label(&format!("{live} live, {watching} watching")).dim();
        for (name, items) in view.sections() {
            self.section(
                t,
                q,
                class,
                view,
                Section::new(name, &items, 0, view.loading),
                thumbs,
            );
        }
    }

    fn tag_page(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        tag: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        t.label(&format!("#{tag}")).text_size(34.0);
        for (name, items) in view.sections() {
            self.section(
                t,
                q,
                class,
                view,
                Section::new(name, &items, 0, view.loading),
                thumbs,
            );
        }
    }

    fn relay_notice(&self, t: &mut Tree, view: &View) {
        for (relay, cause) in &view.failures {
            t.label(&format!("Could not load from {relay}: {cause}"))
                .dim()
                .wrap_lines(3);
        }
    }

    fn search_page(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        term: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        t.label(&format!("Results for {term}")).text_size(28.0);
        let mut at = 0;
        for (name, items) in view.sections() {
            if items.is_empty() {
                continue;
            }
            at = self.section(
                t,
                q,
                class,
                view,
                Section::new(name, &items, at, false),
                thumbs,
            );
        }
        if at == 0 {
            t.label(if view.loading {
                "Searching"
            } else if view.unreachable {
                "Could not load from any relay"
            } else {
                "Nothing found"
            })
            .dim();
        }
    }

    fn chips(&self, t: &mut Tree, active: Option<&str>) {
        t.wrap().gap(Space::Sm);
        t.button(chip(0), "All live").selected(active.is_none());
        for (i, c) in CATEGORIES.iter().enumerate() {
            t.button(chip(i + 1), c.name).selected(active == Some(c.id));
        }
        t.end();
    }

    fn featured(
        &self,
        t: &mut Tree,
        class: SizeClass,
        view: &View,
        s: &Stream,
        thumbs: &mut Vec<Thumb>,
    ) {
        let coordinate = coordinate(s);
        let rows = view.social.zaps.rows(&coordinate);
        let beside = !rows.is_empty() && view.size_dp.0 >= ZAP_PANEL_BESIDE_MIN_DP;
        let aspect = if matches!(class, SizeClass::Compact) {
            FEATURED_ASPECT_COMPACT
        } else {
            FEATURED_ASPECT
        };
        let full = if view.tile_w > 0.0 {
            view.tile_w * class.columns() as f32
        } else {
            300.0
        };
        let width = if beside {
            (full - ZAP_PANEL_WIDTH_DP).max(120.0)
        } else {
            full
        };
        let h = (width / aspect).min(FEATURED_MAX_DP);
        if beside {
            t.row().gap(Space::Md).align(Align::Start);
        } else {
            t.col().gap(Space::Md).align(Align::Stretch);
        }
        let card = t.stack().id(featured()).focusable();
        if beside {
            card.flex(1.0);
        }
        t.custom(featured_thumb(), 0.0, h).w(-1.0);
        let watching = s
            .watching
            .map(|w| format!("{} watching", compact_sats(w)))
            .unwrap_or_default();
        let button = (view.size_dp.0 >= WATCH_BUTTON_MIN_DP).then(|| "Watch stream".to_string());
        thumbs.push(Thumb::new(
            featured_thumb(),
            ThumbSource::ImageCard {
                url: s.image.clone(),
                title: s.display_title().to_string(),
                meta: featured_meta(&view.social.name(&s.host), s.game(), &watching),
                pill: Some("Live now".to_string()),
                button: button.clone(),
            },
            Some((featured(), s.id.clone())),
        ));
        if let Some(label) = button {
            t.custom(featured_watch(), 0.0, h).w(-1.0);
            thumbs.push(Thumb::new(
                featured_watch(),
                ThumbSource::AccentButton(label),
                Some((featured_watch(), s.id.clone())),
            ));
        }
        t.end();
        if !rows.is_empty() {
            let panel_h = if beside { h } else { ZAP_PANEL_STACKED_MAX_DP };
            self.zapped_panel(t, view, &coordinate, panel_h, beside, thumbs);
        }
        t.end();
    }

    fn zapped_panel(
        &self,
        t: &mut Tree,
        view: &View,
        coordinate: &str,
        height: f32,
        beside: bool,
        thumbs: &mut Vec<Thumb>,
    ) {
        let rows = view.social.zaps.rows(coordinate);
        let fit = ((height - ZAP_PANEL_HEADER_DP) / ZAP_ROW_DP).max(0.0) as usize;
        let shown = rows.len().min(ZAP_PANEL_ROWS).min(fit.max(1));
        let p = t
            .panel()
            .id(zap_panel())
            .gap(Space::Xs)
            .align(Align::Stretch);
        if beside {
            p.w(ZAP_PANEL_WIDTH_DP).h(height);
        } else {
            p.max_h(height);
        }
        t.row().gap(Space::Sm).align(Align::Center);
        t.custom(zap_panel_icon(), ZAP_BADGE_ICON_DP, ZAP_BADGE_ICON_DP);
        thumbs.push(Thumb::new(
            zap_panel_icon(),
            ThumbSource::Icon(Icon::Zap, true),
            None,
        ));
        t.label("Zapped in the last 24 hours")
            .dim()
            .wrap_lines(1)
            .expand();
        t.end();
        t.label(&format!(
            "{} sats",
            grouped(view.social.zaps.sats(coordinate))
        ))
        .text_size(28.0);
        for z in rows.iter().take(shown) {
            t.row().gap(Space::Sm).align(Align::Center);
            let who = match &z.sender {
                Some(s) => view.social.name(s),
                None => "Anon".to_string(),
            };
            t.label(&who).wrap_lines(1).expand();
            t.label(&grouped(z.sats())).dim();
            t.end();
            if !z.message.is_empty() {
                t.label(&z.message).dim().wrap_lines(1);
            }
        }
        t.end();
    }

    fn section(
        &self,
        t: &mut Tree,
        q: &Query,
        class: SizeClass,
        view: &View,
        sec: Section,
        thumbs: &mut Vec<Thumb>,
    ) -> usize {
        let Section {
            heading,
            items,
            start,
            loading,
        } = sec;
        t.label(heading).text_size(22.0);
        if items.is_empty() {
            t.label(if loading {
                "Loading streams"
            } else if view.unreachable {
                "Could not load from any relay"
            } else {
                "Nobody is live"
            })
            .dim();
            return start;
        }
        let cols = class.columns();
        let tile_h = (view.tile_w / TILE_ASPECT).max(60.0);
        let grid = stream_grid(heading);
        let pitch = card_pitch(&view.theme, tile_h);
        let window = q.grid_window(grid, items.len(), cols, pitch);
        t.vgrid(grid, items.len(), cols, pitch, window)
            .gap(Space::Md);
        for (k, s) in items.iter().enumerate().take(window.1).skip(window.0) {
            let i = start + k;
            t.card(card(i)).gap(Space::Sm).align(Align::Stretch);
            let sats = view.social.zaps.sats(&coordinate(s));
            t.stack().w(-1.0);
            t.custom(thumb(i), 0.0, tile_h).w(-1.0);
            thumbs.push(Thumb::new(
                thumb(i),
                ThumbSource::Stream(s.image.clone()),
                Some((card(i), s.id.clone())),
            ));
            if sats > 0 || !badge_text(s).is_empty() {
                t.custom(zap_badge_icon(i), 0.0, tile_h).w(-1.0);
                thumbs.push(Thumb::new(
                    zap_badge_icon(i),
                    ThumbSource::TileBadges {
                        left: status_badge(s),
                        right: (sats > 0).then(|| (crate::badge::zap_mark(), compact_sats(sats))),
                    },
                    None,
                ));
            }
            t.end();
            t.label(s.display_title()).wrap_lines(2);
            self.author(t, view, &s.host, card_avatar(i), thumbs);
            t.end();
        }
        t.end();
        start + items.len()
    }

    fn top_bar(&self, t: &mut Tree, class: SizeClass, view: &View, pane: &mut Pane) {
        let signed_in = view.social.signed_in || pane.account.session.is_some();
        let picture = Some(pane.account.profile.picture.as_str()).filter(|p| !p.is_empty());
        let thumbs = &mut *pane.thumbs;
        let avatar = view.theme.avatar_metrics().size;
        let wide = view.size_dp.0 >= WORDMARK_MIN_DP;
        t.header_bar(top_bar());
        t.row().gap(Space::Sm).align(Align::Center);
        if !class.side_nav() {
            t.button(hamburger(), "")
                .size(MIN_TOUCH_DP, MIN_TOUCH_DP)
                .surface_none();
            thumbs.push(
                Thumb::new(hamburger(), ThumbSource::Icon(Icon::Hamburger, false), None)
                    .layer(ThumbLayer::Pinned),
            );
        }
        t.custom(logo(), LOGO_DP.0, LOGO_DP.1);
        thumbs.push(
            Thumb::new(
                logo(),
                ThumbSource::Icon(crate::theme::logo_icon(), true),
                None,
            )
            .layer(ThumbLayer::Pinned),
        );
        if wide {
            t.label("zap.stream")
                .text_size(view.theme.header_bar_metrics().title_size);
        }
        t.end();
        if wide {
            t.spacer();
        }
        t.row()
            .flex(SEARCH_FLEX)
            .max_w(view.theme.header_bar_metrics().centre_max_w)
            .align(Align::Center);
        t.field(search_field(), "Search")
            .keyboard(KeyboardHint::Search)
            .expand();
        t.button(search_go(), "")
            .size(MIN_TOUCH_DP, MIN_TOUCH_DP)
            .surface_none();
        thumbs.push(
            Thumb::new(
                search_go(),
                ThumbSource::Icon(crate::theme::search_icon(), false),
                None,
            )
            .layer(ThumbLayer::Pinned),
        );
        t.end();
        if wide {
            t.spacer();
        }
        t.row().gap(Space::Sm).align(Align::Center);
        if signed_in {
            t.list_row(go_live())
                .min_h(MIN_TOUCH_DP)
                .min_w(MIN_TOUCH_DP)
                .gap(Space::Sm);
            let mark = view.theme.segmented.mark_size;
            t.custom(go_live_icon(), mark, mark);
            thumbs.push(
                Thumb::new(
                    go_live_icon(),
                    ThumbSource::Icon(Dest::Live.icon(), false),
                    None,
                )
                .layer(ThumbLayer::Pinned),
            );
            if wide {
                t.label("Go live");
            }
            t.end();
            t.stack();
            t.button(header_profile(), "")
                .size(MIN_TOUCH_DP, MIN_TOUCH_DP)
                .surface_none();
            t.custom(header_avatar(), avatar, avatar)
                .align_self(Align::Center, Align::Center);
            t.end();
            thumbs.push(
                Thumb::new(header_avatar(), ThumbSource::avatar(picture), None)
                    .layer(ThumbLayer::Pinned),
            );
        } else {
            t.button(login_button(), "Login");
        }
        t.end();
        t.end();
    }

    fn bottom_nav(&self, t: &mut Tree, selected: usize) {
        t.floating_bar();
        t.segmented(nav(), &TAB_NAMES.join("\n"), selected)
            .marks(&tab_marks())
            .expand();
        t.end();
    }

    fn nav_entries(
        &self,
        t: &mut Tree,
        view: &View,
        count: usize,
        layer: ThumbLayer,
        thumbs: &mut Vec<Thumb>,
    ) {
        let here = view.page.dest();
        for (i, (name, dest)) in NAV_ENTRIES.iter().enumerate().take(count) {
            let row = t
                .list_row(nav_entry(i))
                .min_h(NAV_ROW_DP)
                .gap(Space::Sm)
                .selected(*dest == here);
            if *dest == here && layer == ThumbLayer::Pinned {
                row.default_focus();
            }
            t.custom(nav_icon(i), NAV_ICON_DP, NAV_ICON_DP);
            let source = ThumbSource::Icon(dest.icon(), *dest == here);
            thumbs.push(Thumb::new(nav_icon(i), source, None).layer(layer));
            t.label(name).wrap_lines(1).expand();
            t.end();
        }
    }

    fn following_list(
        &self,
        t: &mut Tree,
        view: &View,
        room_dp: f32,
        layer: ThumbLayer,
        thumbs: &mut Vec<Thumb>,
    ) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        let rows = ((room_dp - NAV_ROW_DP) / NAV_ROW_DP).max(0.0) as usize;
        let following = view.following(&sorted.live);
        if following.is_empty() || rows == 0 {
            return;
        }
        t.row().pad_xy(Space::Md, Space::Sm);
        t.label("Following").dim();
        t.end();
        for (i, s) in following.iter().take(FOLLOWING_ROWS.min(rows)).enumerate() {
            t.list_row(follow_row(i)).min_h(NAV_ROW_DP).gap(Space::Sm);
            let side = view.theme.avatar_metrics().small_size;
            t.custom(follow_avatar(i), side, side);
            thumbs.push(
                Thumb::new(
                    follow_avatar(i),
                    ThumbSource::avatar(view.social.picture(&s.host)),
                    Some((follow_row(i), s.id.clone())),
                )
                .layer(layer),
            );
            t.label(&view.social.name(&s.host)).wrap_lines(1).expand();
            t.dot();
            t.end();
        }
    }

    fn rail(&self, t: &mut Tree, view: &View, thumbs: &mut Vec<Thumb>) {
        t.col()
            .id(nav())
            .w(RAIL_WIDTH_DP)
            .pad(Space::Sm)
            .gap(Space::Xs)
            .align(Align::Stretch);
        self.nav_entries(t, view, NAV_ENTRIES.len(), ThumbLayer::Pinned, thumbs);
        let used = NAV_ENTRIES.len() as f32 * NAV_ROW_DP
            + RAIL_CHROME_DP
            + view.theme.header_bar_metrics().height;
        self.following_list(t, view, view.size_dp.1 - used, ThumbLayer::Pinned, thumbs);
        t.end();
    }

    fn flyout_panel(&self, t: &mut Tree, view: &View, thumbs: &mut Vec<Thumb>) {
        t.dialog(nav_dialog()).dismissable();
        t.panel()
            .w(FLYOUT_WIDTH_DP.min(view.size_dp.0))
            .h(view.size_dp.1)
            .gap(Space::Xs)
            .align_self(Align::Start, Align::Start)
            .align(Align::Stretch);
        self.nav_entries(t, view, FLYOUT_ENTRIES, ThumbLayer::Flyout, thumbs);
        let used = FLYOUT_ENTRIES as f32 * NAV_ROW_DP + RAIL_CHROME_DP;
        self.following_list(t, view, view.size_dp.1 - used, ThumbLayer::Flyout, thumbs);
        t.end();
        t.end();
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

pub fn sample_arg(name: &str) -> Option<&'static str> {
    match name {
        "category" => Some("music"),
        "tag" => Some("music"),
        "search" => Some("radio"),
        "stream" => Some(SAMPLE_STREAM_ID),
        _ => None,
    }
}

pub fn featured_meta(host: &str, game: Option<&str>, watching: &str) -> String {
    [Some(host), game, Some(watching)]
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("  ")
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

pub fn tags_by_count(streams: &[Stream]) -> Vec<(String, usize)> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for s in streams {
        for t in &s.tags {
            *m.entry(t.clone()).or_default() += 1;
        }
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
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
