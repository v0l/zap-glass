use glasswork::core::flow::{Edges, Inset, Justify};
use glasswork::widgets::components::{
    CoverCard, Hero, MediaCard, NavItem, StatPanel, StatRow, Tag,
};
use glasswork::widgets::{Align, Id, Query, Tree};

use crate::artwork::{BLUR, COVER, PREVIEW, has_cover};
use crate::browse::{Video, compact_sats, time_ago};
use crate::i18n::{LANGUAGES, msg};
use crate::model::{CATEGORIES, FEED_WINDOW_SECS, Status, Stream, category, coordinate};
use crate::screen::{
    self, FOLLOWING_ROWS, NAV_ENTRIES, Page, Thumb, ThumbLayer, ThumbSource, View, grouped,
};
use crate::stream_page::clock;
use formatjs_intl::MessageDescriptor;

pub(crate) const SIDE_MIN_DP: f32 = 1280.0;
const MD_DP: f32 = 768.0;
const XL_DP: f32 = 1280.0;

pub const MENU_ITEMS: [(MessageDescriptor, &str); 5] = [
    (msg::PROFILE, "user"),
    (msg::SETTINGS, "settings"),
    (msg::FAQ, "message-circle"),
    (msg::CHAT, "message-circle"),
    (msg::LOGOUT, "logout"),
];
const MENU_DIVIDERS: [usize; 2] = [2, 4];
pub const CREATE_ITEMS: [(MessageDescriptor, &str, Page); 2] = [
    (msg::UPLOAD, "upload", Page::Upload),
    (msg::WIDGETS, "widget", Page::Widgets),
];
const LANGUAGE_MENU_CLEAR_DP: f32 = 96.0;
pub const CHAT_ROOM_URL: &str = "https://web.nostrord.com/#/g/relay.zap.stream/acleprush";
pub const SM_DP: f32 = 640.0;
const PANEL_BESIDE_MIN_DP: f32 = 1100.0;
pub(crate) const CARD_MIN_DP: f32 = 268.0;
const COVER_MIN_DP: f32 = 150.0;
const COVER_MIN_SHARE: f32 = 0.45;
const ZAP_ROWS: usize = 12;
const POPULAR: usize = 8;

pub(crate) const FILL: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
};

pub fn compact_buttons(width: f32) -> bool {
    width < XL_DP
}

pub fn has_side(width: f32) -> bool {
    width >= SIDE_MIN_DP
}

pub fn side_width_dp(width: f32) -> f32 {
    if has_side(width) {
        let theme = crate::theme::app_theme();
        theme.parts.get("side").and_then(|s| s.width).unwrap_or(0.0)
    } else {
        0.0
    }
}

pub fn side_width(view: &View) -> f32 {
    if has_side(view.size_dp.0) {
        let side = view.theme.parts.get("side");
        side.and_then(|s| s.width).unwrap_or(0.0)
    } else {
        0.0
    }
}

pub fn header(t: &mut Tree, view: &View) {
    let width = view.size_dp.0;
    let desk = has_side(width);
    t.app_bar();
    t.row().part("bar_group").align(Align::Center);
    if !desk {
        t.icon_button("menu_button", screen::hamburger(), "bar.menu", "hamburger");
    }
    t.row()
        .part("home_link")
        .align(Align::Center)
        .id(screen::logo())
        .focusable();
    t.svg("logo", "logo").named("bar.logo");
    if width >= MD_DP {
        t.row().named("bar.wordmark");
        t.text("wordmark", "zap");
        t.text("wordmark_dot", ".");
        t.text("wordmark", "stream");
        t.end();
    }
    t.end();
    t.end();
    t.search_box(
        screen::search_field(),
        screen::search_go(),
        &view.tr.text(msg::SEARCH),
        "search",
    );
    t.row().part("bar_group").align(Align::Center);
    t.row()
        .part("language")
        .align(Align::Center)
        .id(screen::language_button())
        .focusable();
    let language = view.tr.language.code;
    t.svg("flag", &crate::i18n::flag_of(language))
        .named("bar.flag");
    t.text("language_text", &crate::i18n::short_of(language))
        .named("bar.lang");
    t.end();
    if view.signed_in {
        t.row().part("bar_account").align(Align::Center);
        let part = if width >= XL_DP {
            "button_outline"
        } else {
            "button_outline_small"
        };
        let go_live = view.tr.text(msg::GO_LIVE);
        let label = if width >= MD_DP { &go_live } else { "" };
        t.action_button(
            part,
            screen::go_live(),
            "bar.golive",
            Some("clapperboard"),
            label,
        );
        t.icon_button(
            "button_create",
            screen::create(),
            "bar.create",
            "plus-circle",
        );
        t.picture("avatar", view.avatar.as_deref())
            .id(screen::header_profile())
            .focusable()
            .named("bar.avatar");
        t.end();
    } else {
        let part = if desk { "button" } else { "button_small" };
        let login = view.tr.text(msg::LOGIN);
        t.action_button(part, screen::login_button(), "bar.login", None, &login);
    }
    t.end();
    t.end();
}

fn navigation(t: &mut Tree, view: &View, name: &str, opens: &mut Vec<Thumb>) {
    let here = view.page.nav_index();
    let labels = NAV_ENTRIES.map(|(label, _, _)| view.tr.text(label));
    let items: Vec<NavItem> = NAV_ENTRIES
        .iter()
        .zip(&labels)
        .enumerate()
        .map(|(i, ((_, _, icon), label))| NavItem {
            id: screen::nav_entry(i),
            label,
            icon,
            selected: i == here,
        })
        .collect();
    t.nav_list(name, &items);
    let following = view.following(&view.sorted(FEED_WINDOW_SECS).live);
    if following.is_empty() {
        return;
    }
    t.col().part("nav_list");
    t.text("people_title", &view.tr.text(msg::FOLLOWING));
    for (i, s) in following.iter().take(FOLLOWING_ROWS).enumerate() {
        t.person_row(
            screen::follow_row(i),
            &format!("following.{i}"),
            Some(&view.social.face(&s.host)),
            &view.social.name(&s.host),
        );
        opens.push(opening(screen::follow_row(i), s, None));
    }
    t.end();
}

pub fn side(t: &mut Tree, view: &View, opens: &mut Vec<Thumb>) {
    t.col().part("side").named("side");
    navigation(t, view, "side", opens);
    t.end();
}

pub fn account_menu(t: &mut Tree, view: &View) {
    t.menu(screen::account_menu(), screen::header_profile());
    t.col().part("menu").named("menu");
    for (i, (label, icon)) in MENU_ITEMS.iter().enumerate() {
        if MENU_DIVIDERS.contains(&i) {
            t.col()
                .part("menu_divider")
                .id(screen::account_menu_divider(i))
                .named(&format!("menu.divider.{i}"));
            t.end();
        }
        let name = format!("menu.item.{i}");
        let label = view.tr.text(*label);
        menu_row(t, screen::account_menu_item(i), &name, Some(icon), &label);
    }
    t.end();
    t.end();
}

fn menu_row(t: &mut Tree, id: Id, name: &str, icon: Option<&str>, label: &str) {
    t.row()
        .part("menu_item")
        .align(Align::Center)
        .id(id)
        .focusable()
        .named(name);
    if let Some(icon) = icon {
        t.svg("menu_icon", icon).named(&format!("{name}.icon"));
    }
    t.text("menu_text", label).named(&format!("{name}.text"));
    t.end();
}

pub fn create_menu(t: &mut Tree, view: &View) {
    t.menu(screen::create_menu(), screen::create());
    t.col().part("menu").named("create");
    for (i, (label, icon, _)) in CREATE_ITEMS.iter().enumerate() {
        let name = format!("create.item.{i}");
        let label = view.tr.text(*label);
        menu_row(t, screen::create_item(i), &name, Some(icon), &label);
    }
    t.end();
    t.end();
}

pub fn language_menu(t: &mut Tree, view: &View) {
    t.menu(screen::language_menu(), screen::language_button());
    t.col().part("language_menu").named("languages");
    t.scroll(screen::language_scroll())
        .part("language_scroll")
        .h((view.size_dp.1 - LANGUAGE_MENU_CLEAR_DP).max(0.0));
    t.col().part("language_rows").align(Align::Stretch);
    for (i, language) in LANGUAGES.iter().enumerate() {
        let name = format!("language.item.{i}");
        menu_row(t, screen::language_item(i), &name, None, language.name);
    }
    t.end();
    t.end();
    t.end();
    t.end();
}

pub fn drawer(t: &mut Tree, view: &View, opens: &mut Vec<Thumb>) {
    t.dialog(screen::nav_dialog()).dismissable().scrim(0.0);
    t.col()
        .part("drawer")
        .id(screen::drawer_panel())
        .align_self(Align::Start, Align::Stretch)
        .named("drawer");
    t.row();
    t.icon_button("close_button", screen::drawer_close(), "drawer.close", "x");
    t.end();
    t.col().part("drawer_groups");
    navigation(t, view, "drawer", opens);
    t.end();
    t.end();
    t.end();
}

fn opening(id: Id, s: &Stream, picture: Option<&String>) -> Thumb {
    Thumb::new(
        id,
        ThumbSource::Stream(picture.cloned()),
        Some((id, screen::Page::Stream(s.id.clone()))),
    )
    .layer(ThumbLayer::Site)
}

pub fn page(t: &mut Tree, q: &Query, view: &View, opens: &mut Vec<Thumb>) {
    let small = view.size_dp.0 < SM_DP;
    let sections: Vec<_> = view
        .sections()
        .into_iter()
        .filter(|s| !s.1.is_empty())
        .collect();
    t.scroll(screen::list()).part("page_scroll").expand();
    t.row();
    t.col()
        .part(if small { "home_small" } else { "home" })
        .flex(1.0);
    if let Some(s) = view.featured() {
        showcase(t, view, &s, opens);
    }
    tabs(t, view);
    t.col().part("home_feed");
    feed(t, q, view, &sections, opens);
    t.end();
    t.end();
    t.end();
    t.end();
}

fn showcase(t: &mut Tree, view: &View, s: &Stream, opens: &mut Vec<Thumb>) {
    let (width, height) = view.size_dp;
    let small = width < SM_DP;
    let key = coordinate(s);
    let rows: Vec<StatRow> = view
        .social
        .zaps
        .rows(&key)
        .iter()
        .take(ZAP_ROWS)
        .map(|z| StatRow {
            label: z
                .sender
                .as_deref()
                .map_or_else(|| view.tr.text(msg::ANON), |p| view.social.name(p)),
            value: grouped(z.sats()),
            note: z.message.clone(),
        })
        .collect();
    let beside = !rows.is_empty() && width >= PANEL_BESIDE_MIN_DP;
    if beside {
        t.row().part("showcase");
    } else {
        t.col().part("showcase");
    }
    let mut meta = vec![view.social.name(&s.host)];
    meta.extend(game(s).map(|g| view.tr.category(g)));
    meta.extend(s.watching.map(|n| watching(view, n)));
    let preview = format!("{PREVIEW}{}", s.id);
    let watch = view.tr.text(msg::WATCH_STREAM);
    t.hero(&Hero {
        id: screen::featured(),
        action: screen::featured_watch(),
        picture: if view.previewing {
            Some(&preview)
        } else {
            s.image.as_deref()
        },
        flag: &view.tr.text(msg::LIVE_NOW),
        title: s.display_title(),
        title_size: (width * 0.036).clamp(26.0, 52.0),
        meta: &meta,
        button: (!small).then_some(watch.as_str()),
        roomy: !small,
        ratio: if small { 4.0 / 3.0 } else { 16.0 / 9.0 },
        max_height: (height * 0.7).min(620.0),
        fill: beside,
    });
    opens.push(opening(screen::featured(), s, s.image.as_ref()));
    opens.push(opening(screen::featured_watch(), s, None));
    if !rows.is_empty() {
        let total = grouped(view.social.zaps.sats(&key));
        let panel = StatPanel {
            id: screen::zap_panel(),
            label: &view.tr.text(msg::ZAPPED_TODAY),
            total: &total,
            unit: &view.tr.text(msg::SATS),
            rows: &rows,
            fill: beside,
        };
        if beside {
            t.stack().part("showcase_aside");
            t.col().inset(FILL);
            t.stat_panel(&panel);
            t.end();
            t.end();
        } else {
            t.stat_panel(&panel);
        }
    }
    t.end();
}

fn tabs(t: &mut Tree, view: &View) {
    let names: Vec<String> = std::iter::once(view.tr.text(msg::ALL_LIVE))
        .chain(CATEGORIES.iter().map(|c| view.tr.category(c.name)))
        .collect();
    let tabs: Vec<NavItem> = names
        .iter()
        .enumerate()
        .map(|(i, label)| NavItem {
            id: screen::chip(i),
            label,
            icon: "",
            selected: i == 0,
        })
        .collect();
    t.col()
        .margin(Edges {
            left: 0.0,
            top: 40.0,
            right: 0.0,
            bottom: 24.0,
        })
        .gaps(0.0, 0.0);
    t.tab_strip(screen::tabs_scroll(), &tabs);
    t.end();
}

fn feed(
    t: &mut Tree,
    q: &Query,
    view: &View,
    sections: &[(&'static str, Vec<Stream>)],
    opens: &mut Vec<Thumb>,
) {
    let titled = sections.iter().any(|s| s.0 == "Following");
    let mut title = 0;
    let mut start = 0;
    for (name, items) in sections {
        if titled {
            t.section_title(&format!("section.{title}"), &view.tr.section(name));
            title += 1;
        }
        let list = Cards {
            name,
            items,
            start,
            zapped: true,
        };
        cards(t, q, view, list, opens);
        start += items.len();
    }
    if sections.is_empty() {
        let why = if view.loading {
            msg::LOADING_STREAMS
        } else if view.unreachable {
            msg::RELAYS_UNREACHABLE
        } else {
            msg::NOBODY_IS_LIVE
        };
        t.text("empty", &view.tr.text(why));
    }
    let live = view.sorted(FEED_WINDOW_SECS).live;
    popular(t, view, &live, title);
}

pub struct Cards<'a> {
    pub name: &'a str,
    pub items: &'a [Stream],
    pub start: usize,
    pub zapped: bool,
}

pub fn cards(t: &mut Tree, q: &Query, view: &View, list: Cards, opens: &mut Vec<Thumb>) {
    let Cards {
        name,
        items,
        start,
        zapped: zapped_tags,
    } = list;
    let grid = screen::stream_grid(name);
    let window = q.tile_window(grid, items.len());
    t.tiles(grid, "cards", items.len(), CARD_MIN_DP, window);
    for (k, s) in items.iter().enumerate().take(window.end).skip(window.first) {
        let i = start + k;
        let live = s.status == Status::Live;
        let status = match (s.watching, s.status) {
            (Some(n), _) => watching(view, n),
            (None, Status::Live) => view.tr.text(msg::LIVE),
            (None, Status::Planned) => view.tr.text(msg::PLANNED),
            (None, Status::Ended) => view.tr.text(msg::ENDED),
            (None, Status::Unknown) => view.tr.text(msg::STREAM),
        };
        let sats = if zapped_tags {
            view.social.zaps.sats(&coordinate(s))
        } else {
            0
        };
        let zapped = compact_sats(sats);
        let mut note = game(s)
            .map(|g| {
                let game = view.tr.category(g);
                format!(
                    "\u{200b} {}",
                    view.tr.with(msg::IN_GAME, &[("game", &game)])
                )
            })
            .unwrap_or_default();
        if s.ends > 0 {
            note.push_str(", ");
            note.push_str(&time_ago(s.ends, view.now));
        }
        let picture = tile_picture(view, s.image.as_deref(), s.content_warning, screen::card(i));
        let shown = !tile_blurred(view, s.content_warning, screen::card(i));
        let card = MediaCard {
            id: screen::card(i),
            name: &format!("card.{i}"),
            picture: picture.as_deref(),
            placeholder: "logo",
            left: shown.then_some(Tag {
                part: if live { "tag" } else { "tag_plain" },
                icon: None,
                text: &status,
            }),
            right: (shown && sats > 0).then_some(Tag {
                part: "tag_sats",
                icon: Some("zap-filled"),
                text: &zapped,
            }),
            title: s.display_title(),
            by: &view.social.name(&s.host),
            note: (!note.is_empty()).then_some(note.as_str()),
        };
        t.media_card_linked(&card, screen::card_host(i));
        opens.push(opening(screen::card(i), s, s.image.as_ref()));
        opens.push(Thumb::link(
            screen::card_host(i),
            screen::Page::Profile(s.host.clone()),
        ));
    }
    t.end();
}

pub struct VideoTiles<'a> {
    pub name: &'a str,
    pub items: &'a [&'a Video],
}

const VIDEO_AVATAR_DP: f32 = 40.0;
const VIDEO_TITLE_MAX: usize = 50;
const VIDEO_TITLE_KEPT: usize = 47;

pub fn tile_blurred(view: &View, warned: bool, id: Id) -> bool {
    warned && !(view.grown_up && view.hovered == id)
}

pub fn tile_picture(view: &View, image: Option<&str>, warned: bool, id: Id) -> Option<String> {
    let blurred = tile_blurred(view, warned, id);
    image.map(|url| {
        if blurred {
            format!("{BLUR}{url}")
        } else {
            url.to_string()
        }
    })
}

fn video_length(secs: u64) -> String {
    let full = clock(secs);
    if secs < 3600 {
        full[3..].to_string()
    } else {
        full
    }
}

fn video_title(title: &str) -> String {
    if title.chars().count() <= VIDEO_TITLE_MAX {
        return title.to_string();
    }
    let kept: String = title.chars().take(VIDEO_TITLE_KEPT).collect();
    format!("{kept}...")
}

pub fn video_cards(
    t: &mut Tree,
    q: &Query,
    view: &View,
    videos: &[&Video],
    start: usize,
    opens: &mut Vec<Thumb>,
) {
    let grid = screen::stream_grid("result videos");
    let window = q.tile_window(grid, videos.len());
    t.tiles(grid, "cards", videos.len(), CARD_MIN_DP, window);
    for (k, v) in videos
        .iter()
        .enumerate()
        .take(window.end)
        .skip(window.first)
    {
        let i = start + k;
        opens.push(Thumb::link(screen::card(i), screen::Page::watching(v)));
        let picture = tile_picture(view, v.image.as_deref(), v.content_warning, screen::card(i));
        let card = MediaCard {
            id: screen::card(i),
            name: &format!("card.{i}"),
            picture: picture.as_deref(),
            placeholder: "logo",
            left: None,
            right: None,
            title: &v.title,
            by: &view.social.name(&v.host),
            note: None,
        };
        t.media_card_linked(&card, screen::card_host(i));
        opens.push(Thumb::link(
            screen::card_host(i),
            screen::Page::Profile(v.host.clone()),
        ));
    }
    t.end();
}

pub fn video_tiles(
    t: &mut Tree,
    q: &Query,
    view: &View,
    list: VideoTiles,
    thumbs: &mut Vec<Thumb>,
) {
    let grid = screen::stream_grid(list.name);
    let window = q.tile_window(grid, list.items.len());
    t.tiles(grid, "cards", list.items.len(), CARD_MIN_DP, window);
    for (i, v) in list
        .items
        .iter()
        .enumerate()
        .take(window.end)
        .skip(window.first)
    {
        video_tile(t, view, v, i, thumbs);
    }
    t.end();
}

fn video_tile(t: &mut Tree, view: &View, v: &Video, i: usize, thumbs: &mut Vec<Thumb>) {
    let name = format!("card.{i}");
    t.col()
        .part("video_card")
        .align_self(Align::Stretch, Align::Start)
        .id(screen::video_card(i))
        .focusable()
        .named(&name);
    thumbs.push(Thumb::link(
        screen::video_card(i),
        screen::Page::watching(v),
    ));
    t.stack()
        .part("video_media")
        .aspect(16.0 / 9.0)
        .named(&format!("{name}.thumb"));
    let picture = tile_picture(
        view,
        v.image.as_deref(),
        v.content_warning,
        screen::video_card(i),
    );
    t.picture("video_picture", picture.as_deref()).inset(FILL);
    if v.image.is_none() {
        t.svg("video_placeholder", "logo")
            .align_self(Align::Center, Align::Stretch);
    }
    if let Some(secs) = v
        .duration
        .filter(|_| !tile_blurred(view, v.content_warning, screen::video_card(i)))
    {
        t.row()
            .part("video_tags")
            .align(Align::Start)
            .justify(Justify::End)
            .inset(FILL);
        t.tag(
            &format!("{name}.duration"),
            Tag {
                part: "video_duration",
                icon: None,
                text: &video_length(secs),
            },
        );
        t.end();
    }
    t.end();
    t.row().part("video_info").align(Align::Start);
    let avatar = screen::video_avatar(i);
    let side = VIDEO_AVATAR_DP;
    t.custom(avatar, side, side)
        .part("video_link_avatar")
        .focusable()
        .named(&format!("{name}.avatar"));
    thumbs.push(Thumb::link(avatar, screen::Page::Profile(v.host.clone())));
    thumbs.push(Thumb::new(
        avatar,
        ThumbSource::avatar(Some(&view.social.face(&v.host))),
        None,
    ));
    t.col().align(Align::Stretch).shrinks();
    t.text("video_title", &video_title(&v.title))
        .named(&format!("{name}.title"));
    let host = screen::video_host(i);
    let when = format!("\u{b7} {}", time_ago(v.created_at, view.now));
    t.row().gaps(4.0, 0.0).named(&format!("{name}.by"));
    t.text("video_host", &view.social.name(&v.host))
        .shrinks()
        .id(host)
        .focusable();
    t.text("video_by", &when);
    t.end();
    thumbs.push(Thumb::link(host, screen::Page::Profile(v.host.clone())));
    t.end();
    t.end();
    t.end();
}

fn popular(t: &mut Tree, view: &View, live: &[Stream], title: usize) {
    let mut games: Vec<(&str, usize, u64)> = Vec::new();
    for s in live {
        let Some(id) = game_id(s) else {
            continue;
        };
        let viewers = s.watching.unwrap_or(0);
        match games.iter_mut().find(|g| g.0 == id) {
            Some(g) => {
                g.1 += 1;
                g.2 += viewers;
            }
            None => games.push((id, 1, viewers)),
        }
    }
    if games.is_empty() {
        return;
    }
    games.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)));
    let heading = view.tr.text(msg::POPULAR_CATEGORIES);
    t.section_title(&format!("section.{title}"), &heading);
    t.grid(1)
        .part("covers")
        .auto_fill(COVER_MIN_DP)
        .least_share(COVER_MIN_SHARE);
    for (i, (id, count, viewers)) in games.iter().take(POPULAR).enumerate() {
        let known = id.strip_prefix("internal:").and_then(category);
        let index = known.and_then(|c| CATEGORIES.iter().position(|x| x.id == c.id));
        let note = if *viewers > 0 {
            watching(view, *viewers)
        } else {
            view.tr.text(msg::LIVE_NOW)
        };
        let part = match known {
            Some(c) if !has_cover(c.id) => format!("cover_{}", c.id),
            _ => "cover_plain".to_string(),
        };
        let picture = known
            .filter(|c| has_cover(c.id))
            .map(|c| format!("{COVER}{}", c.id));
        t.cover_card(&CoverCard {
            id: index.map(screen::tile),
            name: &format!("category.{i}"),
            cover: &part,
            picture: picture.as_deref(),
            badge: Some(Tag {
                part: "tag",
                icon: None,
                text: &view.tr.with(msg::N_LIVE, &[("n", &count.to_string())]),
            }),
            title: &known.map_or_else(|| id.to_string(), |c| view.tr.category(c.name)),
            note: &note,
        });
    }
    t.end();
}

fn watching(view: &View, n: u64) -> String {
    view.tr.with(msg::N_WATCHING, &[("n", &compact_sats(n))])
}

fn game_id(s: &Stream) -> Option<&str> {
    let word = |w: &str, digits: bool| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_alphabetic() || c == '-' || (digits && c.is_ascii_digit()))
    };
    s.tags.iter().map(String::as_str).find(|t| {
        t.split_once(':')
            .is_some_and(|(a, b)| word(a, false) && word(b, true))
    })
}

pub(crate) fn game(s: &Stream) -> Option<&'static str> {
    let id = game_id(s)?.strip_prefix("internal:")?;
    category(id).map(|c| c.name)
}
