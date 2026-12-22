use std::collections::BTreeMap;

use glass_bench::core::SizeClass;
use glass_bench::widgets::{Align, Id, Query, Responses, Space, Tree};

use crate::account_screen::AccountScreen;
use crate::model::{
    CATEGORIES, FEED_WINDOW_SECS, Sorted, Status, Stream, category, category_live_count,
    pick_featured, sort_streams,
};

pub const PAGE_NAMES: [&str; 8] = [
    "home", "category", "tag", "search", "streams", "account", "stream", "live",
];
pub const SAMPLE_STREAM_ID: &str =
    "12903c1c23ffd5bff499cf4287d034e2b7539dd27ea428d189be7b7c354dc451";
pub const LIVE_TAB: usize = 2;
pub const ACCOUNT_TAB: usize = 3;
pub const TAB_NAMES: [&str; 4] = ["Streams", "Categories", "Go live", "You"];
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
}

#[derive(Clone, Debug)]
pub struct View {
    pub page: Page,
    pub streams: Vec<Stream>,
    pub now: u64,
    pub tile_w: f32,
    pub loading: bool,
    pub size_dp: (f32, f32),
}

impl View {
    pub fn new(page: Page, streams: Vec<Stream>, now: u64) -> View {
        View {
            page,
            streams,
            now,
            tile_w: 0.0,
            loading: false,
            size_dp: (0.0, 0.0),
        }
    }

    fn sorted(&self, window: u64) -> Sorted {
        sort_streams(&self.streams, self.now, window)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThumbSource {
    Stream(Option<String>),
    Category([u32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub id: Id,
    pub source: ThumbSource,
    pub opens: Option<(Id, String)>,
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
}

impl Shell {
    pub fn new(page: Page) -> Shell {
        Shell {
            search_text: match &page {
                Page::Search(t) => t.clone(),
                _ => String::new(),
            },
            page,
        }
    }

    pub fn open_from(&mut self, r: &Responses, thumbs: &[Thumb]) {
        for th in thumbs {
            if let Some((c, s)) = &th.opens
                && r.clicked(*c)
            {
                self.page = Page::Stream(s.clone());
            }
        }
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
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
        view: &View,
        pane: &mut Pane,
    ) {
        let (r, q) = input;
        self.apply(r, q);
        self.open_from(r, pane.thumbs);
        pane.thumbs.clear();
        let mut view = view.clone();
        view.page = self.page.clone();
        if class.side_nav() {
            t.row().align_self(Align::Stretch, Align::Stretch);
            self.rail(t);
            self.main(t, input, class, &view, pane);
            t.end();
        } else {
            t.col().align_self(Align::Stretch, Align::Stretch);
            self.main(t, input, class, &view, pane);
            self.bottom_nav(t, view.page.tab());
            t.end();
        }
        if let (Page::Stream(_), Some(chat)) = (&view.page, pane.chat) {
            chat.sheet(t, class);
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
        self.top_bar(t, class);
        if let Page::Stream(id) = &view.page {
            let layout = crate::stream_page::Layout {
                class,
                size_dp: view.size_dp,
                rail_dp: if class.side_nav() { RAIL_WIDTH_DP } else { 0.0 },
            };
            let stream = view.streams.iter().find(|s| &s.id == id);
            crate::stream_page::build(t, &layout, stream, *watch, *chat);
            t.end();
            return;
        }
        if view.page == Page::Account {
            account.build(t, r, q, class);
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
        match &view.page {
            Page::Home | Page::Streams => self.home(t, class, view, thumbs),
            Page::CategoryIndex => self.category_index(t, class, view, thumbs),
            Page::Category(id) => self.category_detail(t, class, view, id, thumbs),
            Page::Tag(tag) => self.tag_page(t, class, view, tag, thumbs),
            Page::Search(term) => self.search_page(t, class, view, term, thumbs),
            Page::Account | Page::Live | Page::Stream(_) => {}
        }
        t.end();
        t.end();
        t.end();
    }

    fn home(&self, t: &mut Tree, class: SizeClass, view: &View, thumbs: &mut Vec<Thumb>) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        if let Some(f) = pick_featured(&sorted.live) {
            self.featured(t, class, view, f, thumbs);
        }
        self.chips(t, None);
        self.section(
            t,
            class,
            view,
            Section::new("Live", &sorted.live, 0, view.loading),
            thumbs,
        );
    }

    fn category_index(&self, t: &mut Tree, class: SizeClass, view: &View, thumbs: &mut Vec<Thumb>) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        t.label("Categories").text_size(28.0);
        t.grid(class.columns().max(2) as u32).gap(Space::Md);
        for (i, c) in CATEGORIES.iter().enumerate() {
            let (live, watching) = category_live_count(&sorted.live, c);
            t.card(tile(i)).gap(Space::Sm).align(Align::Stretch);
            t.custom(cat_thumb(i), 0.0, (view.tile_w * 1.3).max(120.0))
                .w(-1.0);
            thumbs.push(Thumb {
                id: cat_thumb(i),
                source: ThumbSource::Category(c.gradient),
                opens: None,
            });
            t.label(c.name);
            let status = if live == 0 {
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
        let items: Vec<Stream> = sorted
            .live
            .iter()
            .filter(|s| s.has_any_tag(c.tags))
            .cloned()
            .collect();
        self.section(
            t,
            class,
            view,
            Section::new("Live now", &items, 0, view.loading),
            thumbs,
        );
    }

    fn tag_page(
        &self,
        t: &mut Tree,
        class: SizeClass,
        view: &View,
        tag: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        let sorted = view.sorted(FEED_WINDOW_SECS);
        t.label(&format!("#{tag}")).text_size(34.0);
        let items: Vec<Stream> = sorted
            .live
            .into_iter()
            .filter(|s| s.tags.iter().any(|x| x.eq_ignore_ascii_case(tag)))
            .collect();
        self.section(
            t,
            class,
            view,
            Section::new("Live", &items, 0, view.loading),
            thumbs,
        );
    }

    fn search_page(
        &self,
        t: &mut Tree,
        class: SizeClass,
        view: &View,
        term: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        let sorted = view.sorted(view.now);
        let needle = term.to_lowercase();
        let hit = |s: &Stream| {
            s.title.to_lowercase().contains(&needle)
                || s.summary.to_lowercase().contains(&needle)
                || s.tags.iter().any(|x| x.to_lowercase().contains(&needle))
        };
        let pick = |v: &[Stream]| v.iter().filter(|s| hit(s)).cloned().collect::<Vec<_>>();
        let (live, planned, ended) = (
            pick(&sorted.live),
            pick(&sorted.planned),
            pick(&sorted.ended),
        );
        t.label(&format!("Results for {term}")).text_size(28.0);
        let mut at = 0;
        for (name, items) in [("Live", live), ("Planned", planned), ("Ended", ended)] {
            if items.is_empty() {
                continue;
            }
            at = self.section(
                t,
                class,
                view,
                Section::new(name, &items, at, false),
                thumbs,
            );
        }
        if at == 0 {
            t.label("Nothing found").dim();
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
        let aspect = if matches!(class, SizeClass::Compact) {
            FEATURED_ASPECT_COMPACT
        } else {
            FEATURED_ASPECT
        };
        let width = if view.tile_w > 0.0 {
            view.tile_w * class.columns() as f32
        } else {
            300.0
        };
        let h = (width / aspect).min(FEATURED_MAX_DP);
        t.card(featured()).gap(Space::Sm).align(Align::Stretch);
        t.custom(featured_thumb(), 0.0, h).w(-1.0);
        thumbs.push(Thumb {
            id: featured_thumb(),
            source: ThumbSource::Stream(s.image.clone()),
            opens: Some((featured(), s.id.clone())),
        });
        t.label("Live now").dim();
        t.label(s.display_title()).text_size(28.0).wrap_lines(2);
        let watching = s
            .watching
            .map(|w| format!("{w} watching"))
            .unwrap_or_default();
        t.label(&format!("{}  {watching}", short(&s.host))).dim();
        t.end();
    }

    fn section(
        &self,
        t: &mut Tree,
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
            } else {
                "Nobody is live"
            })
            .dim();
            return start;
        }
        t.grid(class.columns() as u32).gap(Space::Md);
        for (k, s) in items.iter().enumerate() {
            let i = start + k;
            t.card(card(i)).gap(Space::Sm).align(Align::Stretch);
            t.stack();
            t.custom(thumb(i), 0.0, (view.tile_w / TILE_ASPECT).max(60.0))
                .w(-1.0);
            thumbs.push(Thumb {
                id: thumb(i),
                source: ThumbSource::Stream(s.image.clone()),
                opens: Some((card(i), s.id.clone())),
            });
            t.row()
                .align_self(Align::Start, Align::Start)
                .pad(Space::Sm);
            t.badge(&badge_text(s));
            t.end();
            t.end();
            t.label(s.display_title()).wrap_lines(2);
            t.label(&short(&s.host)).dim();
            t.end();
        }
        t.end();
        start + items.len()
    }

    fn top_bar(&self, t: &mut Tree, class: SizeClass) {
        t.row()
            .id(top_bar())
            .pad(Space::Sm)
            .gap(Space::Sm)
            .align(Align::Center);
        t.label("zap.stream").text_size(20.0);
        t.field(search_field(), "Search").expand();
        t.button(search_go(), "Search");
        let _ = class;
        t.end();
    }

    fn bottom_nav(&self, t: &mut Tree, selected: usize) {
        t.row().pad(Space::Sm);
        t.segmented(nav(), &TAB_NAMES.join("\n"), selected).expand();
        t.end();
    }

    fn rail(&self, t: &mut Tree) {
        t.col()
            .id(nav())
            .w(RAIL_WIDTH_DP)
            .pad(Space::Sm)
            .gap(Space::Sm)
            .align(Align::Stretch);
        for (i, name) in TAB_NAMES.iter().enumerate() {
            t.button(tab(i), name).selected(self.page.tab() == i);
        }
        t.end();
    }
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
