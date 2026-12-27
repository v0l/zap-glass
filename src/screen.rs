use std::collections::BTreeMap;
use std::sync::Arc;

use glass_bench::Theme;
use glass_bench::core::SizeClass;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::widgets::{Align, Id, Metrics, Query, Responses, Space, Tree};

use crate::account_screen::AccountScreen;
use crate::browse::{Social, compact_sats};
use crate::model::{
    CATEGORIES, FEED_WINDOW_SECS, Sorted, Status, Stream, category, category_live_count,
    coordinate, pick_featured, sort_streams,
};
use crate::site::{El, HEADER_DP, Paint, Site, has_side};
use glass_bench::ui::BadgeMark as Mark;

pub const PAGE_NAMES: [&str; 10] = [
    "home", "category", "tag", "search", "streams", "account", "stream", "live", "videos", "shorts",
];
pub const SAMPLE_STREAM_ID: &str =
    "12903c1c23ffd5bff499cf4287d034e2b7539dd27ea428d189be7b7c354dc451";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Streams,
    Videos,
    Shorts,
    Categories,
    Live,
    Account,
}

pub const NAV_ENTRIES: [(&str, Dest, &str); 4] = [
    ("Streams", Dest::Streams, "signal"),
    ("Videos", Dest::Videos, "play-circle"),
    ("Shorts", Dest::Shorts, "film"),
    ("Categories", Dest::Categories, "grid"),
];
pub const FOLLOWING_ROWS: usize = 10;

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

pub const SHORT_ASPECT: f32 = 9.0 / 16.0;
pub const CONTENT_MAX_DP: f32 = 1560.0;
pub const TILE_ASPECT: f32 = 16.0 / 9.0;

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

    pub fn nav_index(&self) -> usize {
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
    pub site: Arc<Site>,
    pub avatar: Option<String>,
    pub signed_in: bool,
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
            site: Arc::default(),
            avatar: None,
            signed_in: false,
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
    TileBadges {
        left: Option<crate::badge::Tagged>,
        right: Option<crate::badge::Tagged>,
    },
    Category([u32; 3]),
    Avatar {
        url: Option<String>,
        ringed: bool,
    },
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
pub fn header_profile() -> Id {
    Id::new("header-profile")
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
pub fn drawer_panel() -> Id {
    Id::new("drawer-panel")
}
pub fn drawer_close() -> Id {
    Id::new("drawer-close")
}
pub fn root() -> Id {
    Id::new("shell-root")
}
pub fn home_body() -> Id {
    Id::new("home-body")
}
pub fn tabs_scroll() -> Id {
    Id::new("tabs-scroll")
}
pub fn tabs_body() -> Id {
    Id::new("tabs-body")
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
        if r.clicked(login_button()) || r.clicked(header_profile()) {
            self.page = Page::Account;
        }
        if r.clicked(go_live()) {
            self.page = Page::Live;
        }
        if r.clicked(search_go()) || r.activated(search_field()) {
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
        let (width, height) = view.size_dp;
        if has_side(width) {
            self.flyout = false;
        }
        let main_x = view.site.main_x;
        t.stack()
            .id(root())
            .align_self(Align::Stretch, Align::Stretch)
            .align(Align::Stretch);
        t.col()
            .at(main_x, HEADER_DP)
            .w((width - main_x).max(0.0))
            .h((height - HEADER_DP).max(0.0))
            .align(Align::Stretch);
        self.main(t, input, class, view, pane);
        t.end();
        self.chrome(t, view, &view.site.side, pane.thumbs);
        self.chrome(t, view, &view.site.header, pane.thumbs);
        t.end();
        if self.flyout {
            self.drawer(t, view, pane.thumbs);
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
                rail_dp: view.site.main_x,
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
        if matches!(view.page, Page::Home | Page::Streams) {
            self.home_body(t, q, view, thumbs);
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
            Page::Home | Page::Streams => {}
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

    fn chrome(&self, t: &mut Tree, view: &View, els: &[El], thumbs: &mut Vec<Thumb>) {
        for el in els {
            if el.name == "header.search.input" {
                let md = Metrics::of(&view.theme).md;
                t.field(search_field(), "Search")
                    .keyboard(KeyboardHint::Search)
                    .surface_none()
                    .text_size(16.0)
                    .at(el.rect.x - md, el.rect.y - 9.0)
                    .w(el.rect.w + md + 8.0)
                    .h(el.rect.h + 18.0);
                continue;
            }
            let here = el.id == Some(nav_entry(view.page.nav_index()));
            place(t, el, (0.0, 0.0), here, thumbs);
        }
    }

    fn home_body(&self, t: &mut Tree, q: &Query, view: &View, thumbs: &mut Vec<Thumb>) {
        let site = &view.site;
        let origin = (site.main_x, HEADER_DP);
        let width = (view.size_dp.0 - site.main_x).max(0.0);
        let height = view.size_dp.1;
        let offset = q.offset(list());
        let near = |el: &El| {
            let y = el.rect.y - HEADER_DP - offset;
            y < height * 1.5 && y + el.rect.h > -height * 0.5
        };
        t.scroll(list()).expand();
        t.stack()
            .id(home_body())
            .w(width)
            .h(site.home_height)
            .align_self(Align::Start, Align::Start);
        for clickable in [false, true] {
            for el in &site.home {
                if el.click == clickable && near(el) {
                    place(t, el, origin, false, thumbs);
                }
            }
        }
        let strip = site.tabs_rect;
        t.scroll_x(tabs_scroll())
            .at(strip.x - origin.0, strip.y - origin.1)
            .w(strip.w)
            .h(strip.h);
        t.stack()
            .id(tabs_body())
            .w(site.tabs_width.max(strip.w))
            .h(strip.h);
        for el in &site.tabs {
            place(t, el, (strip.x, strip.y), false, thumbs);
        }
        t.end();
        t.end();
        t.end();
        t.end();
    }

    fn drawer(&self, t: &mut Tree, view: &View, thumbs: &mut Vec<Thumb>) {
        t.dialog(nav_dialog()).dismissable().scrim(0.0);
        if let Some(panel) = view.site.drawer.first() {
            t.stack()
                .id(drawer_panel())
                .at(0.0, 0.0)
                .w(panel.rect.w)
                .h(panel.rect.h);
            for el in &view.site.drawer {
                place(t, el, (0.0, 0.0), false, thumbs);
            }
            t.end();
        }
        t.end();
    }
}

fn place(t: &mut Tree, el: &El, origin: (f32, f32), focus_first: bool, thumbs: &mut Vec<Thumb>) {
    if let Paint::Image { url: Some(url), .. } = &el.paint {
        thumbs.push(
            Thumb::new(el.node_id(), ThumbSource::Stream(Some(url.clone())), None)
                .layer(ThumbLayer::Site),
        );
    }
    let Some(id) = el.id else {
        return;
    };
    if let Some(stream) = &el.open {
        thumbs.push(
            Thumb::new(id, ThumbSource::Stream(None), Some((id, stream.clone())))
                .layer(ThumbLayer::Site),
        );
    }
    let mut node = t
        .custom(id, 0.0, 0.0)
        .at(el.rect.x - origin.0, el.rect.y - origin.1)
        .w(el.rect.w)
        .h(el.rect.h);
    if el.click {
        node = node.focusable();
        if focus_first {
            node.default_focus();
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
