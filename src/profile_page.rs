use glass_bench::core::flow::{Edges, Inset, Justify};
use glass_bench::widgets::components::NavItem;
use glass_bench::widgets::{Align, Id, Query, Tree};

use crate::artwork::PREVIEW;
use crate::browse::{Clip, ZapRow, compact_sats};
use crate::chat_screen::{has_links, paragraphs};
use crate::home::{self, VideoTiles};
use crate::model::{Status, Stream};
use crate::relations;
use crate::screen::{self, Page, Thumb, View, grouped, list};

const XL_DP: f32 = 1280.0;
const SMALL_DP: f32 = 640.0;
const BESIDE_DP: f32 = 1200.0;
const BANNER_DP: f32 = 260.0;
const BANNER_SMALL_DP: f32 = 180.0;
const LIFT_DP: f32 = 80.0;
const LIFT_SMALL_DP: f32 = 64.0;
const PICTURE_DP: f32 = 132.0;
const PICTURE_LINE_DP: f32 = 4.0;
const LIVE_DROP_DP: f32 = 8.0;
const ABOUT_DP: f32 = 767.25;

fn clip_dp(view: &View, part: &str) -> f32 {
    view.theme.parts.get(part).map_or(f32::INFINITY, |p| {
        p.size.zip(p.lines).map_or(f32::INFINITY, |(size, lines)| {
            size * p.leading.unwrap_or(1.5) * lines as f32
        })
    })
}
const NAME_MIN_DP: f32 = 30.0;
const NAME_MAX_DP: f32 = 48.0;
const NAME_SHARE: f32 = 0.04;
const RANK_DP: f32 = 20.0;
const SUPPORTER_PICTURE_DP: f32 = 28.0;
const SUPPORTERS: usize = 10;
const THUMB_DP: f32 = 256.0;
const THUMB_EDGE_DP: f32 = 58.0;
const ANON: &str = "anon";

pub const TABS: [&str; 3] = ["Past streams", "Videos", "Clips"];

pub fn zap() -> Id {
    Id::new("profile-zap")
}

pub fn live() -> Id {
    Id::new("profile-live")
}

pub fn tab(i: usize) -> Id {
    Id::new("profile-tab").index(i as u32)
}

pub fn tabs_scroll() -> Id {
    Id::new("profile-tabs-scroll")
}

pub fn past_card(i: usize) -> Id {
    Id::new("profile-past").index(i as u32)
}

pub fn supporter(i: usize) -> Id {
    Id::new("profile-supporter").index(i as u32)
}

pub fn clip_card(i: usize) -> Id {
    Id::new("profile-clip").index(i as u32)
}

pub fn clip_by(i: usize) -> Id {
    Id::new("profile-clip-by").index(i as u32)
}

pub fn live_stream<'a>(streams: &'a [Stream], pubkey: &str) -> Option<&'a Stream> {
    theirs(streams, pubkey)
        .filter(|s| s.status == Status::Live)
        .max_by_key(|s| s.created_at)
}

fn theirs<'a>(streams: &'a [Stream], pubkey: &str) -> impl Iterator<Item = &'a Stream> {
    streams
        .iter()
        .filter(move |s| s.host == pubkey || s.author == pubkey)
}

pub fn past_streams<'a>(streams: &'a [Stream], pubkey: &str) -> Vec<&'a Stream> {
    let mut past: Vec<&Stream> = theirs(streams, pubkey)
        .filter(|s| s.status == Status::Ended)
        .collect();
    past.sort_by_key(|s| std::cmp::Reverse(s.created_at));
    past
}

pub fn supporters(rows: &[ZapRow]) -> Vec<(String, u64)> {
    let mut totals: Vec<(String, u64)> = Vec::new();
    for row in rows {
        let who = row.sender.as_deref().unwrap_or(ANON);
        match totals.iter_mut().find(|t| t.0 == who) {
            Some(found) => found.1 += row.msat,
            None => totals.push((who.to_string(), row.msat)),
        }
    }
    totals.sort_by_key(|t| std::cmp::Reverse(t.1));
    for total in &mut totals {
        total.1 /= 1000;
    }
    totals
}

fn website(url: &str) -> &str {
    let bare = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    bare.strip_suffix('/').unwrap_or(bare)
}

fn date(secs: u64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0).map_or_else(String::new, |t| {
        t.with_timezone(&chrono::Local)
            .format("%-m/%-d/%Y")
            .to_string()
    })
}

fn top(dp: f32) -> Edges {
    Edges {
        left: 0.0,
        top: dp,
        right: 0.0,
        bottom: 0.0,
    }
}

fn pin(edge: f32) -> Inset {
    Inset {
        left: Some(edge),
        top: Some(edge),
        right: Some(edge),
        bottom: Some(edge),
    }
}

struct Profile<'a> {
    view: &'a View,
    pubkey: &'a str,
    live: Option<&'a Stream>,
    small: bool,
}

pub fn build(
    t: &mut Tree,
    q: &Query,
    view: &View,
    pubkey: &str,
    shown: (usize, usize),
    opens: &mut Vec<Thumb>,
) {
    let width = view.size_dp.0;
    let page = Profile {
        view,
        pubkey,
        live: live_stream(&view.streams, pubkey),
        small: width < SMALL_DP,
    };
    t.scroll(list()).part("page_scroll").expand();
    t.col().align(Align::Stretch);
    page.banner(t);
    page.identity(t, opens);
    page.about(t);
    t.col()
        .part(if page.small {
            "profile_lower_small"
        } else {
            "profile_lower"
        })
        .align(Align::Stretch)
        .align_self(Align::Stretch, Align::Start)
        .named("about.1");
    page.stats(t);
    if let Some(s) = page.live {
        page.live_card(t, s, opens);
    }
    let beside = width >= BESIDE_DP;
    if beside {
        t.row().part("profile_columns").align(Align::Start);
        t.col().part("profile_main").align(Align::Stretch).flex(1.0);
    } else {
        t.col()
            .part("profile_columns_stacked")
            .align(Align::Stretch);
        t.col().part("profile_main").align(Align::Stretch);
    }
    page.tabbed(t, q, shown, opens);
    t.end();
    page.aside(t, beside, opens);
    t.end();
    t.end();
    t.end();
    t.end();
}

impl Profile<'_> {
    fn person(&self) -> Option<&crate::chat::Person> {
        self.view.social.people.get(self.pubkey)
    }

    fn banner(&self, t: &mut Tree) {
        let height = if self.small {
            BANNER_SMALL_DP
        } else {
            BANNER_DP
        };
        let banner = self.person().and_then(|p| p.banner.as_deref());
        t.stack().part("profile_banner").h(height).named("banner");
        match banner {
            Some(url) => {
                t.picture("profile_banner_picture", Some(url))
                    .inset(home::FILL);
            }
            None => {
                t.stack().part("profile_banner_glow").inset(home::FILL);
                t.end();
            }
        }
        t.stack().part("profile_banner_shade").inset(home::FILL);
        t.end();
        t.end();
    }

    fn identity(&self, t: &mut Tree, opens: &mut Vec<Thumb>) {
        if self.small {
            t.col()
                .part("profile_identity_small")
                .align(Align::Stretch)
                .margin(top(-LIFT_SMALL_DP));
        } else {
            t.row()
                .part("profile_identity")
                .align(Align::End)
                .align_self(Align::Stretch, Align::Start)
                .margin(top(-LIFT_DP));
        }
        self.picture(t, opens);
        let text = t.col().part("profile_who").align(Align::Stretch);
        if !self.small {
            text.flex(1.0);
        }
        let size = (self.view.size_dp.0 * NAME_SHARE).clamp(NAME_MIN_DP, NAME_MAX_DP);
        t.text("profile_name", &self.view.social.name(self.pubkey))
            .text_size(size)
            .h(size)
            .named("name");
        t.wrap().part("profile_handles");
        let person = self.person();
        let nip05 = person
            .and_then(|p| p.nip05.as_deref())
            .map(|n| n.strip_prefix("_@").unwrap_or(n));
        let site = person.and_then(|p| p.website.as_deref()).map(website);
        for (i, handle) in [nip05, site].into_iter().flatten().enumerate() {
            t.text("profile_handle", handle)
                .shrinks()
                .named(&format!("handle.{i}"));
        }
        t.end();
        t.end();
        self.actions(t);
        t.end();
    }

    fn actions(&self, t: &mut Tree) {
        let zaps = self.person().is_some_and(|p| p.lud16.is_some());
        let signed_in = self.view.signed_in;
        if !zaps && !signed_in {
            return;
        }
        let compact = self.view.size_dp.0 < XL_DP;
        t.col().part("profile_zap_slot").align(Align::Stretch);
        if signed_in {
            t.row().part("profile_actions").align(Align::Center);
        }
        if zaps {
            self.zap_button(t, compact, signed_in && self.small);
        }
        if signed_in {
            let loaded = &self.view.social.follows;
            relations::buttons(t, &self.view.lists, self.pubkey, loaded, compact);
            t.end();
        }
        t.end();
    }

    fn picture(&self, t: &mut Tree, opens: &mut Vec<Thumb>) {
        let part = if self.live.is_some() {
            "profile_picture_live"
        } else {
            "profile_picture"
        };
        t.stack()
            .part(part)
            .size(PICTURE_DP, PICTURE_DP)
            .align_self(Align::Start, Align::End)
            .named("picture.0");
        t.picture(
            "profile_picture_image",
            Some(&self.view.social.face(self.pubkey)),
        )
        .inset(pin(PICTURE_LINE_DP));
        t.stack().part(&format!("{part}_edge")).inset(home::FILL);
        t.end();
        if let Some(s) = self.live {
            t.row().justify(Justify::Center).inset(Inset {
                left: Some(0.0),
                top: None,
                right: Some(0.0),
                bottom: Some(-LIVE_DROP_DP),
            });
            let badge = Id::new("profile-picture-live");
            t.row()
                .part("profile_live_badge")
                .id(badge)
                .focusable()
                .named("picture.live");
            t.text("profile_live_badge_text", "Live")
                .named("picture.live.text");
            t.end();
            t.end();
            opens.push(Thumb::link(badge, Page::Stream(s.id.clone())));
        }
        t.end();
    }

    fn zap_button(&self, t: &mut Tree, compact: bool, fill: bool) {
        let size = if compact { "_small" } else { "" };
        let slot = t.col().align(Align::Center).named("zap.0");
        if fill {
            slot.flex(1.0);
        }
        t.row()
            .part(&format!("profile_zap{size}"))
            .align(Align::Center)
            .id(zap())
            .focusable()
            .named("zap.1");
        t.svg("profile_zap_icon", "zap-filled");
        t.text(&format!("profile_zap{size}_text"), "Zap")
            .named("zap.1.text");
        t.end();
        t.end();
    }

    fn about(&self, t: &mut Tree) {
        let Some(about) = self.person().and_then(|p| p.about.as_deref()) else {
            return;
        };
        t.col()
            .part(if self.small {
                "profile_about_small"
            } else {
                "profile_about"
            })
            .align(Align::Stretch)
            .align_self(Align::Start, Align::Start)
            .max_w(ABOUT_DP)
            .w(ABOUT_DP.min(self.view.size_dp.0 - home::side_width(self.view)))
            .named("about.0");
        if has_links(about) {
            t.col()
                .part("profile_about_clip")
                .align(Align::Stretch)
                .max_h(clip_dp(self.view, "profile_about_text"));
            let name = |key: &str| self.view.social.name(key);
            paragraphs(
                t,
                "profile_about_text",
                about,
                &name,
                &self.view.links,
                None,
            );
            t.end();
        } else {
            t.text("profile_about_text", about);
        }
        t.end();
    }

    fn stats(&self, t: &mut Tree) {
        let rows = self.view.social.zaps.received_by(self.pubkey);
        let sats = rows.iter().map(|r| r.msat).sum::<u64>() / 1000;
        let stats = [
            (
                "Sats received",
                compact_sats(sats),
                "profile_stat_value_sats",
            ),
            (
                "Supporters",
                grouped(supporters(rows).len() as u64),
                "profile_stat_value",
            ),
            (
                "Past streams",
                grouped(past_streams(&self.view.streams, self.pubkey).len() as u64),
                "profile_stat_value",
            ),
        ];
        t.col()
            .part("profile_stats")
            .align(Align::Stretch)
            .named("stats");
        t.wrap().part("profile_stat_line");
        for (i, (label, value, part)) in stats.iter().enumerate() {
            t.col().align(Align::Stretch);
            t.text("profile_stat_label", label)
                .named(&format!("stats.label.{i}"));
            t.row().named(&format!("stats.value.{i}"));
            let number = t.text(part, value);
            if *part == "profile_stat_value" {
                number.named(&format!("stats.value.{i}.text"));
            }
            t.end();
            t.end();
        }
        t.end();
        t.end();
    }

    fn live_card(&self, t: &mut Tree, s: &Stream, opens: &mut Vec<Thumb>) {
        let card = if self.small {
            t.col().part("profile_live").align(Align::Stretch)
        } else {
            t.row().part("profile_live").align(Align::Center)
        };
        card.id(live()).focusable().named("live");
        let width = self.view.size_dp.0 - home::side_width(self.view);
        let thumb = t.stack().part("profile_live_thumb").named("live.thumb");
        if self.small {
            thumb.aspect(16.0 / 9.0).w(width - THUMB_EDGE_DP);
        } else {
            thumb.size(THUMB_DP, THUMB_DP * 9.0 / 16.0);
        }
        thumbnail(t, s, s.image.as_deref());
        t.end();
        let info = t.col().part("profile_live_info").align(Align::Stretch);
        if !self.small {
            info.flex(1.0);
        }
        t.row()
            .part("profile_live_flag")
            .align(Align::Center)
            .named("live.flag");
        t.stack().part("profile_live_dot");
        t.end();
        t.text("profile_live_flag_text", "Live now");
        t.end();
        t.text("profile_live_title", s.display_title())
            .named("live.title");
        if let Some(n) = s.watching {
            t.text("profile_live_sub", &format!("{} watching", grouped(n)))
                .named("live.sub");
        }
        t.end();
        let watch_row = t
            .row()
            .part(if self.small {
                "profile_watch_small"
            } else {
                "profile_watch"
            })
            .align(Align::Center)
            .named("live.watch");
        if self.small {
            watch_row.justify(Justify::Center);
        }
        t.text("profile_watch_text", "Watch stream")
            .named("live.watch.text");
        t.end();
        t.end();
        opens.push(Thumb::link(live(), Page::Stream(s.id.clone())));
    }

    fn tabbed(&self, t: &mut Tree, q: &Query, shown: (usize, usize), opens: &mut Vec<Thumb>) {
        let (chosen, count) = shown;
        let tabs: Vec<NavItem> = TABS
            .iter()
            .enumerate()
            .map(|(i, label)| NavItem {
                id: tab(i),
                label,
                icon: "",
                selected: i == chosen,
            })
            .collect();
        t.tab_strip(tabs_scroll(), &tabs);
        match chosen {
            0 => self.past(t, count, opens),
            1 => {
                let videos: Vec<_> = self
                    .view
                    .social
                    .videos
                    .iter()
                    .filter(|v| v.host == self.pubkey)
                    .collect();
                if videos.is_empty() {
                    empty(t, "No videos yet.");
                } else {
                    let tiles = VideoTiles {
                        name: "profile-videos",
                        items: &videos,
                    };
                    home::video_tiles(t, q, self.view, tiles, opens);
                }
            }
            _ => self.clips(t, q, opens),
        }
    }

    fn clips(&self, t: &mut Tree, q: &Query, opens: &mut Vec<Thumb>) {
        let clips: Vec<&Clip> = self.view.social.clips_of(self.pubkey).collect();
        if clips.is_empty() {
            empty(t, "No clips yet.");
            return;
        }
        let grid = screen::stream_grid("profile-clips");
        let window = q.tile_window(grid, clips.len());
        t.tiles(grid, "cards", clips.len(), home::CARD_MIN_DP, window);
        for (i, c) in clips.iter().enumerate().take(window.end).skip(window.first) {
            self.clip(t, c, i, opens);
        }
        t.end();
    }

    fn clip(&self, t: &mut Tree, c: &Clip, i: usize, opens: &mut Vec<Thumb>) {
        let name = format!("clip.{i}");
        t.col()
            .part("profile_clip")
            .align(Align::Stretch)
            .align_self(Align::Stretch, Align::Start)
            .named(&name);
        t.row().part("profile_clip_head").align(Align::Center);
        t.text("profile_clip_text", "Clip by");
        t.text("profile_clip_name", &self.view.social.name(&c.by))
            .id(clip_by(i))
            .focusable()
            .shrinks()
            .named(&format!("{name}.by"));
        opens.push(Thumb::link(clip_by(i), Page::Profile(c.by.clone())));
        t.end();
        t.stack()
            .part("profile_clip_media")
            .aspect(16.0 / 9.0)
            .id(clip_card(i))
            .focusable()
            .named(&format!("{name}.media"));
        if self.view.clip_playing == Some(i) {
            let preview = format!("{PREVIEW}{}", c.id);
            t.picture("profile_clip_picture", Some(&preview))
                .inset(home::FILL);
        } else {
            t.svg("profile_clip_play", "play")
                .align_self(Align::Center, Align::Center);
        }
        t.end();
        if !c.title.is_empty() {
            t.text("profile_clip_text", &c.title)
                .named(&format!("{name}.title"));
        }
        t.end();
    }

    fn past(&self, t: &mut Tree, count: usize, opens: &mut Vec<Thumb>) {
        let past = past_streams(&self.view.streams, self.pubkey);
        if past.is_empty() {
            empty(t, "No past streams yet.");
            return;
        }
        t.grid(1).part("cards").auto_fill(home::CARD_MIN_DP);
        for (i, s) in past.iter().take(count).enumerate() {
            let name = format!("card.{i}");
            t.col()
                .part("profile_past")
                .align(Align::Stretch)
                .align_self(Align::Stretch, Align::Start);
            t.col()
                .part("card")
                .align(Align::Stretch)
                .id(past_card(i))
                .focusable()
                .named(&name);
            t.stack()
                .part("card_media")
                .aspect(16.0 / 9.0)
                .named(&format!("{name}.thumb"));
            let picture = home::tile_picture(
                self.view,
                s.image.as_deref(),
                s.content_warning,
                past_card(i),
            );
            thumbnail(t, s, picture.as_deref());
            t.stack().part("card_edge").inset(home::FILL);
            t.end();
            t.end();
            t.row();
            t.text("card_title", s.display_title())
                .shrinks()
                .named(&format!("{name}.title"));
            t.end();
            t.end();
            t.text(
                "profile_past_date",
                &format!("Streamed on {}", date(s.created_at)),
            );
            t.end();
            opens.push(Thumb::link(past_card(i), Page::Stream(s.id.clone())));
        }
        t.end();
        if past.len() > count {
            t.row().justify(Justify::Center);
            t.button(
                screen::show_more(),
                &format!("Show more ({} left)", grouped((past.len() - count) as u64)),
            );
            t.end();
        }
    }

    fn aside(&self, t: &mut Tree, beside: bool, opens: &mut Vec<Thumb>) {
        let side = t.col().align(Align::Stretch);
        if beside {
            side.part("profile_aside");
        }
        t.col()
            .part("profile_panel")
            .align(Align::Stretch)
            .named("aside.panel");
        t.row()
            .part("profile_panel_title")
            .align(Align::Center)
            .named("aside.title");
        t.text("profile_panel_heading", "Top supporters");
        t.end();
        let top = supporters(self.view.social.zaps.received_by(self.pubkey));
        if top.is_empty() {
            t.col().part("profile_panel_empty");
            t.text("profile_handle", "No zaps yet.");
            t.end();
        }
        let shown = top.len().min(SUPPORTERS);
        for (i, (who, sats)) in top.iter().take(SUPPORTERS).enumerate() {
            let name = format!("supporter.{i}");
            let anon = who == ANON;
            t.row()
                .part(if i + 1 == shown {
                    "profile_supporter_last"
                } else {
                    "profile_supporter"
                })
                .align(Align::Center)
                .id(supporter(i))
                .focusable()
                .named(&name);
            t.text("profile_rank", &(i + 1).to_string())
                .w(RANK_DP)
                .named(&format!("{name}.rank"));
            t.row()
                .part("profile_supporter_who")
                .align(Align::Center)
                .flex(1.0);
            if !anon {
                t.row().named(&format!("picture.{}", i + 1));
                t.picture(
                    "profile_supporter_picture",
                    Some(&self.view.social.face(who)),
                )
                    .size(SUPPORTER_PICTURE_DP, SUPPORTER_PICTURE_DP)
                    .named(&format!("{name}.picture"));
                t.end();
                opens.push(Thumb::link(supporter(i), Page::Profile(who.clone())));
            }
            let label = if anon {
                "Anon".to_string()
            } else {
                self.view.social.name(who)
            };
            t.text("profile_supporter_name", &label)
                .named(&format!("{name}.name"));
            t.end();
            t.row()
                .part("profile_supporter_sats")
                .align(Align::Center)
                .named(&format!("{name}.sats"));
            t.svg("profile_supporter_icon", "zap-filled");
            t.text("profile_supporter_sats_text", &compact_sats(*sats))
                .named(&format!("{name}.sats.text"));
            t.end();
            t.end();
        }
        t.end();
        t.end();
    }
}

fn thumbnail(t: &mut Tree, s: &Stream, picture: Option<&str>) {
    t.picture("card_picture", picture).inset(home::FILL);
    if s.image.is_none() {
        t.svg("card_placeholder", "logo")
            .align_self(Align::Center, Align::Stretch);
    }
}

fn empty(t: &mut Tree, note: &str) {
    t.col()
        .part("profile_empty")
        .align(Align::Center)
        .named("empty");
    t.text("profile_empty_text", note);
    t.end();
}
