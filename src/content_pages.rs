use glasswork::core::flow::{Edges, Inset, Justify};
use glasswork::widgets::components::NavItem;
use glasswork::widgets::{Align, Query, Tree};

use crate::artwork::{COVER, has_cover};
use crate::browse::{TOP_STREAMERS, compact_sats};
use crate::home::{self, Cards, VideoTiles};
use crate::list_controls::list_toggle;
use crate::model::{
    CATEGORIES, Category, FEED_WINDOW_SECS, Stream, category, category_live_count, coordinate,
    sort_streams,
};
use crate::screen::{
    Page, Shell, Thumb, ThumbSource, View, chip, grouped, list, page_search, page_search_go,
    popular_avatar, popular_scroll, show_more, tabs_scroll, video_filter,
};

pub const PAST_PAGE: usize = 12;
pub const PAST_MORE: usize = 2 * PAST_PAGE;
const POPULAR_PICTURE_DP: f32 = 36.0;
const POPULAR_DP: f32 = 58.0;
const PAGE_GAP_DP: f32 = 24.0;
const DISPLAY_ASCENT: f32 = 0.93;
const DISPLAY_DESCENT: f32 = 0.27;

struct Heading {
    size: f32,
    leading: f32,
}

impl Heading {
    fn fluid(width: f32, min: f32, share: f32, max: f32, leading: f32) -> Heading {
        Heading {
            size: (width * share).clamp(min, max),
            leading,
        }
    }

    fn line(&self) -> f32 {
        self.size * self.leading
    }

    fn glyphs(&self) -> f32 {
        (self.size * DISPLAY_ASCENT).round() + (self.size * DISPLAY_DESCENT).round()
    }

    fn row(&self, t: &mut Tree, spans: &[(&str, &str, &str)]) {
        t.row().h(self.line()).named("title");
        for (name, part, text) in spans {
            let top = ((self.line() - self.glyphs()) / 2.0).floor();
            t.text(part, text)
                .text_size(self.size)
                .h(self.glyphs())
                .margin(Edges {
                    left: 0.0,
                    top,
                    right: 0.0,
                    bottom: 0.0,
                })
                .align_self(Align::Start, Align::Start)
                .named(name);
        }
        t.end();
    }
}

pub(crate) fn page_head(t: &mut Tree, view: &View, title: &str, subtitle: &str) {
    t.col().part("page_head");
    Heading::fluid(view.size_dp.0, 24.0, 0.026, 34.0, 1.25)
        .row(t, &[("title.text", "page_title_text", title)]);
    t.text("page_subtitle", subtitle).named("subtitle");
    t.end();
}

struct Results {
    live: Vec<Stream>,
    videos: bool,
    ended: Vec<Stream>,
}

fn pinned() -> Inset {
    Inset {
        left: Some(0.0),
        top: Some(0.0),
        right: Some(0.0),
        bottom: Some(0.0),
    }
}

fn replays(streams: Vec<Stream>) -> Vec<Stream> {
    let mut kept: Vec<Stream> = streams
        .into_iter()
        .filter(|s| s.recording.is_some())
        .collect();
    kept.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
    kept
}

pub(crate) fn listed(view: &View) -> Vec<(&'static str, Vec<Stream>)> {
    let held = |keep: &dyn Fn(&Stream) -> bool| -> Vec<Stream> {
        view.streams.iter().filter(|s| keep(s)).cloned().collect()
    };
    match &view.page {
        Page::Category(id) => {
            let Some(c) = category(id) else {
                return Vec::new();
            };
            let sorted = sort_streams(&held(&|s| c.holds(s)), view.now, view.now);
            vec![
                ("Live now", sorted.live),
                ("Past streams", replays(sorted.ended)),
            ]
        }
        Page::Tag(tag) => {
            let tagged = held(&|s| s.tags.iter().any(|x| x.eq_ignore_ascii_case(tag)));
            let sorted = sort_streams(&tagged, view.now, FEED_WINDOW_SECS);
            vec![("Live", sorted.live), ("Ended", replays(sorted.ended))]
        }
        Page::Search(_) => view
            .sections()
            .into_iter()
            .filter(|s| s.0 != "Planned")
            .map(|(name, items)| match name {
                "Ended" => (name, replays(items)),
                _ => (name, items),
            })
            .collect(),
        _ => view.sections(),
    }
}

fn of(lists: &[(&'static str, Vec<Stream>)], name: &str) -> Vec<Stream> {
    lists
        .iter()
        .find(|l| l.0 == name)
        .map(|l| l.1.clone())
        .unwrap_or_default()
}

pub(crate) fn note(t: &mut Tree, view: &View, loading: &str, empty: &str) {
    let text = if view.loading {
        loading
    } else if view.unreachable {
        "Could not load from any relay"
    } else {
        empty
    };
    if !text.is_empty() {
        t.text("page_note", text);
    }
}

impl Shell {
    pub(crate) fn content_page(
        &self,
        t: &mut Tree,
        q: &Query,
        view: &View,
        thumbs: &mut Vec<Thumb>,
    ) {
        let small = view.size_dp.0 < home::SM_DP;
        t.scroll(list()).part("page_scroll").expand();
        t.row();
        let page = t
            .col()
            .part(if small { "page_small" } else { "page" })
            .flex(1.0);
        if !matches!(view.page, Page::Category(_)) {
            page.gaps(0.0, PAGE_GAP_DP);
        }
        match &view.page {
            Page::Category(id) => self.category_detail(t, q, view, id, thumbs),
            Page::Tag(tag) => self.tag_page(t, q, view, tag, thumbs),
            Page::Search(term) => self.search_page(t, q, view, term, thumbs),
            _ => {}
        }
        t.end();
        t.end();
        t.end();
    }

    fn category_detail(
        &self,
        t: &mut Tree,
        q: &Query,
        view: &View,
        id: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        let Some(c) = category(id) else {
            t.text("page_note", "Category not found");
            return;
        };
        let held: Vec<Stream> = view
            .streams
            .iter()
            .filter(|s| c.holds(s))
            .cloned()
            .collect();
        let lists = listed(view);
        let (live, past) = (of(&lists, "Live now"), of(&lists, "Past streams"));
        self.chips(t, c);
        self.head(t, view, c, &live);
        self.popular(t, view, &held, thumbs);
        t.col().part("page_section");
        t.text("section_title_text", "Live now")
            .named("popular.title.1");
        if live.is_empty() {
            note(t, view, "Loading streams", "Nobody is live here right now.");
        } else {
            let list = Cards {
                name: "category live",
                items: &live,
                start: 0,
                zapped: true,
            };
            home::cards(t, q, view, list, thumbs);
        }
        t.end();
        if past.is_empty() {
            return;
        }
        let shown = self.past_shown(id).min(past.len());
        t.col().part("page_section");
        t.text("section_title_text", "Past streams")
            .named("popular.title.2");
        let list = Cards {
            name: "category past",
            items: &past[..shown],
            start: live.len(),
            zapped: false,
        };
        home::cards(t, q, view, list, thumbs);
        if past.len() > shown {
            t.row().justify(Justify::Center);
            t.action_button("button_more", show_more(), "more", None, "Show more");
            t.end();
        }
        t.end();
    }

    pub(crate) fn videos_page(
        &self,
        t: &mut Tree,
        q: &Query,
        view: &View,
        shorts: bool,
        thumbs: &mut Vec<Thumb>,
    ) {
        let filter = self.lists.of(shorts);
        let all = filter.all;
        let items = filter.apply(&view.social, shorts);
        let narrowed =
            !(filter.topic.is_empty() && filter.author.is_empty() && filter.search.is_empty());
        let (title, grid) = if shorts {
            ("Latest Shorts", "shorts")
        } else {
            ("Latest Videos", "videos")
        };
        let wide = home::has_side(view.size_dp.0);
        t.scroll(list()).part("page_scroll").expand();
        t.col().part("video_page");
        t.text("video_heading", title).named("title");
        t.row().part("video_filters");
        for (i, label) in ["All", "Subscriptions"].into_iter().enumerate() {
            let off = !shorts && all != (i == 0);
            let part = match (wide, off) {
                (true, false) => "video_filter",
                (true, true) => "video_filter_off",
                (false, false) => "video_filter_small",
                (false, true) => "video_filter_small_off",
            };
            t.action_button(part, video_filter(i), &format!("filter.{i}"), None, label);
        }
        let part = match (wide, self.lists.shows_tools(shorts)) {
            (true, true) => "video_filter",
            (true, false) => "video_filter_off",
            (false, true) => "video_filter_small",
            (false, false) => "video_filter_small_off",
        };
        t.action_button(part, list_toggle(), "filter.tools", None, "Filters");
        t.end();
        self.lists.build(t, view, shorts);
        let empty = if narrowed && items.is_empty() {
            "Nothing matches"
        } else {
            ""
        };
        note(t, view, "Loading", empty);
        let tiles = VideoTiles {
            name: grid,
            items: &items,
        };
        home::video_tiles(t, q, view, tiles, thumbs);
        t.end();
        t.end();
    }

    fn chips(&self, t: &mut Tree, active: &Category) {
        let names = std::iter::once("All live").chain(CATEGORIES.iter().map(|c| c.name));
        let tabs: Vec<NavItem> = names
            .enumerate()
            .map(|(i, label)| NavItem {
                id: chip(i),
                label,
                icon: "",
                selected: label == active.name,
            })
            .collect();
        t.tab_strip(tabs_scroll(), &tabs);
    }

    fn head(&self, t: &mut Tree, view: &View, c: &Category, live: &[Stream]) {
        let small = view.size_dp.0 < home::SM_DP;
        let (count, watching) = category_live_count(live, c);
        let side = if small { 96.0 } else { 140.0 };
        t.row()
            .part(if small { "head_small" } else { "head" })
            .align(Align::End);
        t.stack()
            .part("head_cover")
            .w(side)
            .h(side * 4.0 / 3.0)
            .named("head.cover");
        if has_cover(c.id) {
            t.picture("head_picture", Some(&format!("{COVER}{}", c.id)))
                .inset(pinned());
        }
        t.end();
        t.col().part("head_text");
        t.text(
            if small {
                "head_title_small"
            } else {
                "head_title"
            },
            c.name,
        )
        .named("head.title");
        t.wrap().part("head_line");
        let many = watching > 0;
        let name = if many { "head.meta.0" } else { "head.meta" };
        t.row().part("head_live").align(Align::Center).named(name);
        if count > 0 {
            t.stack().part("head_dot");
            t.end();
        }
        t.text("head_meta", &format!("{count} live"))
            .named(&format!("{name}.text"));
        t.end();
        if many {
            t.text("head_meta", &format!("{} watching", grouped(watching)))
                .named("head.meta.1");
        }
        t.end();
        t.end();
        t.end();
    }

    fn popular(&self, t: &mut Tree, view: &View, held: &[Stream], thumbs: &mut Vec<Thumb>) {
        let coordinates: Vec<String> = held.iter().map(coordinate).collect();
        let top = view
            .social
            .zaps
            .top_recipients(coordinates.iter().map(String::as_str), TOP_STREAMERS);
        if top.is_empty() {
            return;
        }
        t.col().part("popular_section");
        t.row()
            .part("popular_heading")
            .align(Align::Center)
            .named("popular.title.0");
        t.svg("popular_icon", "zap-filled");
        t.text("popular_title", "MOST ZAPPED STREAMERS")
            .named("popular.title.0.text");
        t.end();
        t.scroll_x(popular_scroll()).h(POPULAR_DP);
        t.row().part("popular_row");
        for (i, (host, sats)) in top.iter().enumerate() {
            let name = format!("popular.{i}");
            t.row().part("popular").align(Align::Center).named(&name);
            t.custom(popular_avatar(i), POPULAR_PICTURE_DP, POPULAR_PICTURE_DP)
                .part("popular_picture")
                .focusable()
                .named(&format!("{name}.picture"));
            thumbs.push(Thumb::link(popular_avatar(i), Page::Profile(host.clone())));
            thumbs.push(Thumb::new(
                popular_avatar(i),
                ThumbSource::avatar(Some(&view.social.face(host))),
                None,
            ));
            t.col();
            t.text("popular_name", &view.social.name(host))
                .named(&format!("{name}.name"));
            t.text("popular_sats", &format!("{} sats", compact_sats(*sats)))
                .named(&format!("{name}.sats"));
            t.end();
            t.end();
        }
        t.end();
        t.end();
        t.end();
    }

    fn tag_page(&self, t: &mut Tree, q: &Query, view: &View, tag: &str, thumbs: &mut Vec<Thumb>) {
        Heading::fluid(view.size_dp.0, 28.0, 0.04, 44.0, 1.1).row(
            t,
            &[
                ("title.hash", "page_title_hash", "#"),
                ("title.rest", "page_title_text", tag),
            ],
        );
        let lists = listed(view);
        let found = Results {
            live: of(&lists, "Live"),
            videos: false,
            ended: of(&lists, "Ended"),
        };
        self.results(t, q, view, found, thumbs);
    }

    fn search_page(
        &self,
        t: &mut Tree,
        q: &Query,
        view: &View,
        term: &str,
        thumbs: &mut Vec<Thumb>,
    ) {
        if !home::has_side(view.size_dp.0) {
            t.row().part("page_search").align(Align::Center);
            t.field(page_search(), "Search")
                .part("page_search_field")
                .surface_none()
                .flex(1.0);
            t.svg("search_icon", "search")
                .id(page_search_go())
                .focusable();
            t.end();
        }
        Heading::fluid(view.size_dp.0, 24.0, 0.026, 34.0, 1.25).row(
            t,
            &[
                ("title.rest", "page_title_text", "Results for \u{200b}"),
                ("title.term", "page_title_hash", term),
            ],
        );
        let lists = listed(view);
        let found = Results {
            live: of(&lists, "Live"),
            videos: true,
            ended: of(&lists, "Ended"),
        };
        self.results(t, q, view, found, thumbs);
    }

    fn results(
        &self,
        t: &mut Tree,
        q: &Query,
        view: &View,
        found: Results,
        thumbs: &mut Vec<Thumb>,
    ) {
        let Results {
            live,
            videos: with_videos,
            ended,
        } = found;
        let followed = view.following(&live);
        let others: Vec<Stream> = live
            .iter()
            .filter(|s| !followed.iter().any(|f| f.id == s.id))
            .cloned()
            .collect();
        let needle = match &view.page {
            Page::Search(term) => term.to_lowercase(),
            _ => String::new(),
        };
        let videos: Vec<&crate::browse::Video> = view
            .videos(false)
            .into_iter()
            .filter(|v| {
                with_videos
                    && (v.title.to_lowercase().contains(&needle)
                        || v.tags.iter().any(|x| x.to_lowercase().contains(&needle)))
            })
            .collect();
        if live.is_empty() && videos.is_empty() && ended.is_empty() {
            note(t, view, "Searching", "");
            return;
        }
        let mut section = 0;
        let mut heading = |t: &mut Tree, text: &str| {
            t.section_title(&format!("section.{section}"), text);
            section += 1;
        };
        let cards = |t: &mut Tree, name, items: &[Stream], start, thumbs: &mut Vec<Thumb>| {
            let list = Cards {
                name,
                items,
                start,
                zapped: false,
            };
            home::cards(t, q, view, list, thumbs);
        };
        let mut at = 0;
        if followed.is_empty() {
            if !others.is_empty() {
                cards(t, "results live", &others, at, thumbs);
                at += others.len();
            }
        } else {
            heading(t, "Following");
            cards(t, "results following", &followed, at, thumbs);
            at += followed.len();
        }
        if !videos.is_empty() {
            heading(t, "Videos");
            home::video_cards(t, q, view, &videos, at, thumbs);
            at += videos.len();
        }
        if !followed.is_empty() && !others.is_empty() {
            heading(t, "Live");
            cards(t, "results live", &others, at, thumbs);
            at += others.len();
        }
        if !ended.is_empty() {
            heading(t, "Ended");
            cards(t, "results ended", &ended, at, thumbs);
        }
    }
}
