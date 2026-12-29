use glasswork::core::flow::Justify;
use glasswork::core::text_focus::KeyboardHint;
use glasswork::widgets::{Align, Id, Query, Responses, Tree};

use crate::account_screen::{end_panel, panel, panel_head, panel_with};
use crate::chat::{ChatLog, Zap, picture_of};
use crate::chat_screen::{ChatScreen, paragraphs};
use crate::home;
use crate::live_dashboard::{Modal, TWO_COLUMN_DP, action, stream_choice};
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::live_stream::Current;
use crate::model::{Status, Stream};
use crate::screen::{View, grouped};
use crate::share::{chat_url, naddr, parse_naddr};
use crate::stream_page::{self, Stage, Timeline, Watch};

const CHAT_COLUMN_DP: f32 = 380.0;
const COLUMN_GAP_DP: f32 = 20.0;
const PAGE_PAD_DP: f32 = 24.0;
const PAGE_PAD_SMALL_DP: f32 = 16.0;
const VIDEO_ASPECT: f32 = 16.0 / 9.0;
const CHATTER_ROW_DP: f32 = 49.0;
const CHATTER_ROW_COMPACT_DP: f32 = 45.0;
const PLAYER_SHARE: f32 = 1.25;
const ZAPS_SHARE: f32 = 1.0;
const CHAT_MIN_DP: f32 = 520.0;
const CHAT_STACKED_DVH: f32 = 0.7;
const CHATTERS_MAX_DP: f32 = 360.0;
const ZAPS_MIN_DP: f32 = 160.0;
const BAD_TARGET: &str = "The raid target is not a stream address (naddr)";

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub view: &'a View,
    pub watch: Option<&'a Watch>,
    pub chat: Option<&'a ChatScreen>,
}

pub fn open_raid() -> Id {
    Id::new("live-raid")
}
pub fn raid_chip(i: usize) -> Id {
    Id::new("live-raid-chip").index(i as u32)
}
pub fn raid_target() -> Id {
    Id::new("live-raid-target")
}
pub fn raid_message() -> Id {
    Id::new("live-raid-message")
}
pub fn raid_go() -> Id {
    Id::new("live-raid-go")
}
pub fn end_stream() -> Id {
    Id::new("live-end")
}
pub fn pop_out() -> Id {
    Id::new("live-pop-out")
}
pub fn mute_chatter(i: usize) -> Id {
    Id::new("live-mute").index(i as u32)
}
pub fn column() -> Id {
    Id::new("live-first-column")
}
pub fn chatters_list() -> Id {
    Id::new("live-chatters")
}
pub fn zaps_list() -> Id {
    Id::new("live-zaps")
}

pub fn chatters(log: &ChatLog) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in log.messages() {
        if !out.contains(&m.pubkey) {
            out.push(m.pubkey.clone());
        }
    }
    out
}

fn raid_targets(view: &View) -> Vec<&Stream> {
    let mut out: Vec<&Stream> = Vec::new();
    for s in view.streams.iter().filter(|s| s.status == Status::Live) {
        if !view.lists.mutes.contains(&s.host) && !out.iter().any(|o| o.host == s.host) {
            out.push(s);
        }
    }
    out
}

fn timer(secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

impl LiveScreen {
    pub fn playing(&self) -> Option<&Current> {
        self.current.as_ref().filter(|c| match self.status {
            Status::Live => true,
            Status::Planned => c.manual,
            _ => false,
        })
    }

    pub(crate) fn fills_window(&self, width: f32) -> bool {
        self.status == Status::Live && self.current.is_some() && width >= TWO_COLUMN_DP
    }

    pub(crate) fn apply_live(&mut self, r: &Responses, q: &Query, around: &Around) {
        let chosen = self
            .live_streams
            .iter()
            .enumerate()
            .find(|(i, _)| r.clicked(stream_choice(*i)))
            .map(|(_, c)| c.clone());
        if chosen.is_some() {
            self.show_stream(chosen);
        }
        let Some(current) = self.current.clone() else {
            return;
        };
        if r.clicked(open_raid()) {
            self.modal = Some(Modal::Raid);
            self.notice.clear();
            self.fill = vec![
                (raid_target(), String::new()),
                (raid_message(), String::new()),
            ];
        }
        if self.modal == Some(Modal::Raid) {
            for (i, s) in raid_targets(around.view).iter().enumerate() {
                if r.clicked(raid_chip(i))
                    && let Some(address) = naddr(s)
                {
                    self.fill = vec![(raid_target(), address)];
                }
            }
            if r.clicked(raid_go()) {
                match parse_naddr(q.field_text(raid_target())) {
                    Some((to, to_relays)) => {
                        self.intents.push(LiveIntent::Raid {
                            from: Box::new(current.clone()),
                            to,
                            to_relays,
                            message: q.field_text(raid_message()).to_string(),
                        });
                        self.modal = None;
                        self.notice.clear();
                    }
                    None => self.notice = BAD_TARGET.to_string(),
                }
            }
        }
        if r.clicked(end_stream()) && current.manual {
            self.intents
                .push(LiveIntent::End(Box::new(current.event.clone())));
        }
        if r.clicked(pop_out()) {
            self.open_link = chat_url(&current.stream);
        }
    }

    pub(crate) fn live_view(&self, t: &mut Tree, a: &AccountView, around: &Around) {
        let Some(current) = &self.current else {
            return;
        };
        let view = around.view;
        let pad = if t.width < home::SM_DP {
            PAGE_PAD_SMALL_DP
        } else {
            PAGE_PAD_DP
        };
        let content = view.size_dp.0 - home::side_width(view) - 2.0 * pad;
        let wide = self.fills_window(t.width);
        let (first, middle) = if wide {
            let shared = content - CHAT_COLUMN_DP - 2.0 * COLUMN_GAP_DP;
            let part = shared / (PLAYER_SHARE + ZAPS_SHARE);
            (part * PLAYER_SHARE, part * ZAPS_SHARE)
        } else {
            (content, content)
        };
        if wide {
            t.row()
                .part("live_columns")
                .expand()
                .align(Align::Stretch)
                .named("live.columns");
            t.scroll(column()).w(first);
        }
        t.col().part("live_column").align(Align::Stretch);
        if current.manual {
            self.player_card(t, around);
        } else {
            self.stream_info(t, around, current, first);
            self.wallet_panel(t, a, first);
        }
        self.chatters_card(t, around);
        t.end();
        if wide {
            t.end();
            t.col().part("live_column").w(middle).align(Align::Stretch);
        }
        self.zap_column(t, around, wide);
        if wide {
            t.end();
        }
        let card = t
            .col()
            .part("settings_panel")
            .id(stream_page::chat())
            .align(Align::Stretch)
            .named("live.chat");
        if wide {
            card.w(CHAT_COLUMN_DP).min_h(CHAT_MIN_DP);
        } else {
            card.h(view.size_dp.1 * CHAT_STACKED_DVH);
        }
        panel_head(t, 3, "Stream chat", |t| {
            t.row()
                .part("live_popout")
                .id(pop_out())
                .focusable()
                .align(Align::Center)
                .named("live.popout");
            t.svg("live_popout_icon", "link");
            t.text("live_popout_text", "Pop out");
            t.end();
        });
        if let Some(chat) = around.chat {
            chat.feed(t, true);
        }
        t.end();
        if wide {
            t.end();
        }
    }

    pub(crate) fn player_card(&self, t: &mut Tree, around: &Around) {
        let Some(current) = self.playing() else {
            return;
        };
        t.col()
            .part("settings_panel")
            .align(Align::Stretch)
            .named("live.player");
        self.player(t, around, current, self.player_width(t, around));
        t.end();
    }

    fn player_width(&self, t: &Tree, around: &Around) -> f32 {
        let small = t.width < home::SM_DP;
        let pad = if small {
            PAGE_PAD_SMALL_DP
        } else {
            PAGE_PAD_DP
        };
        let content = around.view.size_dp.0 - home::side_width(around.view) - 2.0 * pad;
        if self.fills_window(t.width) {
            let shared = content - CHAT_COLUMN_DP - 2.0 * COLUMN_GAP_DP;
            shared * PLAYER_SHARE / (PLAYER_SHARE + ZAPS_SHARE)
        } else if t.width >= TWO_COLUMN_DP {
            crate::live_dashboard::SIDE_COLUMN_DP
        } else {
            content
        }
    }

    fn player(&self, t: &mut Tree, around: &Around, current: &Current, width: f32) {
        let height = width / VIDEO_ASPECT;
        match around.watch.filter(|w| w.id == current.coordinate) {
            Some(watch) => {
                let stage = Stage {
                    height: Some(height),
                    rounded: false,
                    title: None,
                    poster: current.stream.image.as_deref(),
                    timeline: Timeline::Live,
                };
                stream_page::player(t, &stage, watch);
            }
            None => {
                t.stack().part("stream_player_flush").h(height);
                t.end();
            }
        }
    }

    fn stream_info(&self, t: &mut Tree, around: &Around, current: &Current, width: f32) {
        t.col()
            .part("settings_panel")
            .align(Align::Stretch)
            .named("live.player");
        self.player(t, around, current, width);
        t.row().part("live_card_foot").align(Align::Center);
        t.text("settings_panel_label", "Waiting for stream health")
            .named("live.health");
        t.end();
        t.end();
        let starts = current.stream.starts;
        let lived = if starts == 0 {
            0
        } else {
            around.view.now.saturating_sub(starts)
        };
        t.col()
            .part("settings_panel")
            .align(Align::Stretch)
            .named("live.stats");
        t.row().part("live_stats");
        for (i, (label, value)) in [
            ("Live for", timer(lived)),
            ("Watching", grouped(current.stream.watching.unwrap_or(0))),
            ("Peak", grouped(self.peak)),
        ]
        .iter()
        .enumerate()
        {
            t.col().flex(1.0);
            t.text("settings_panel_label", label);
            t.text("live_stat_value", value)
                .named(&format!("live.stat.{i}"));
            t.end();
        }
        t.end();
        t.end();
    }

    fn chatters_card(&self, t: &mut Tree, around: &Around) {
        t.col()
            .part("settings_panel")
            .align(Align::Stretch)
            .named("live.chatters");
        panel_head(t, 4, "Chatters", |_| {});
        let who = around.chat.map(|c| chatters(&c.log)).unwrap_or_default();
        if who.is_empty() {
            t.col().part("live_chatters_empty");
            t.text("live_chatters_none", "Nobody has chatted yet.");
            t.end();
        } else if let Some(chat) = around.chat {
            let compact = home::compact_buttons(t.width);
            let (row_dp, mute_part) = if compact {
                (CHATTER_ROW_COMPACT_DP, "settings_copy_button_small")
            } else {
                (CHATTER_ROW_DP, "settings_copy_button")
            };
            t.scroll(chatters_list())
                .h((row_dp * who.len() as f32).min(CHATTERS_MAX_DP));
            t.col().align(Align::Stretch);
            for (i, key) in who.iter().enumerate() {
                let part = if i + 1 == who.len() {
                    "live_chatter_last"
                } else {
                    "live_chatter"
                };
                t.row()
                    .part(part)
                    .h(row_dp)
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween);
                t.row()
                    .part("live_chatter_who")
                    .flex(1.0)
                    .align(Align::Center);
                let face = picture_of(chat.log.person(key), key);
                t.picture("live_chatter_face", Some(&face));
                t.text("live_chatter_name", &chat.log.display_name(key))
                    .shrinks();
                t.end();
                let label = if around.view.lists.mutes.contains(key) {
                    "Unmute"
                } else {
                    "Mute"
                };
                action(
                    t,
                    mute_part,
                    mute_chatter(i),
                    &format!("live.mute.{i}"),
                    None,
                    label,
                );
                t.end();
            }
            t.end();
            t.end();
        }
        t.end();
    }

    fn zap_column(&self, t: &mut Tree, around: &Around, wide: bool) {
        let mut zaps: Vec<&Zap> = around
            .chat
            .map(|c| c.log.zaps().collect())
            .unwrap_or_default();
        zaps.sort_by_key(|z| std::cmp::Reverse(z.created_at));
        let sum: u64 = zaps.iter().map(|z| z.sats()).sum();
        panel_with(t, 5, "Earned this stream", |t| {
            t.stack().flex(1.0);
            t.end();
            stream_page::pill(
                t,
                "stream_share",
                stream_page::share(),
                "action.0",
                "share",
                "Share",
            );
        });
        t.col().align(Align::Stretch);
        t.row().part("live_earned_line").align(Align::End);
        t.text("live_earned", &grouped(sum)).named("live.earned");
        t.text("live_sats", "sats");
        t.end();
        let count = if zaps.len() == 1 {
            "1 zaps".to_string()
        } else {
            format!("{} zaps", grouped(zaps.len() as u64))
        };
        t.text("settings_panel_label", &count)
            .named("live.zap_count");
        t.end();
        end_panel(t);
        let card = t
            .col()
            .part("settings_panel")
            .align(Align::Stretch)
            .min_h(ZAPS_MIN_DP)
            .named("live.zaps");
        if wide {
            card.flex(1.0);
        }
        panel_head(t, 6, "Zaps", |_| {});
        if wide {
            t.scroll(zaps_list()).expand();
        }
        t.col().part("settings_panel_body").align(Align::Stretch);
        match around.chat.zip(zaps.split_first()) {
            Some((chat, (latest, rest))) => {
                highlight(t, chat, latest);
                for z in rest {
                    chat.zap_card(t, z, None);
                }
            }
            None => {
                t.text("live_empty", "Zaps from viewers will show up here.");
            }
        }
        t.end();
        if wide {
            t.end();
        }
        t.end();
    }

    pub(crate) fn stream_panel(&self, t: &mut Tree, around: &Around) {
        let planned = self.status == Status::Planned;
        let title = if planned {
            "Planned stream"
        } else {
            "Last stream"
        };
        panel(t, 2, title);
        let ended = self
            .current
            .as_ref()
            .filter(|_| self.status == Status::Ended);
        match ended {
            Some(c) => {
                let empty = ChatLog::default();
                let log = around
                    .chat
                    .filter(|chat| chat.stream.as_ref() == Some(&c.coordinate))
                    .map_or(&empty, |chat| &chat.log);
                crate::summary_page::body(t, around.view, &c.stream, log);
            }
            None => {
                let text = if planned {
                    "Your stream will show up here when it goes live."
                } else {
                    "Your stream stats will show up here after your first stream."
                };
                t.text("live_empty", text).named("panel.2.text");
            }
        }
        end_panel(t);
    }

    pub(crate) fn raid_form(&self, t: &mut Tree, view: &View) {
        let go = if home::compact_buttons(t.width) {
            "dialog_secondary_small"
        } else {
            "dialog_secondary"
        };
        t.col().part("live_raid_body").align(Align::Stretch);
        t.col().part("live_raid_group").align(Align::Stretch);
        t.text("live_raid_heading", "LIVE NOW");
        t.wrap().part("live_raid_chips");
        for (i, s) in raid_targets(view).iter().enumerate() {
            t.row()
                .part("live_raid_chip")
                .id(raid_chip(i))
                .focusable()
                .align(Align::Center);
            t.text("live_raid_chip_text", &view.social.name(&s.host));
            t.end();
        }
        t.end();
        t.end();
        t.col().part("live_raid_group").align(Align::Stretch);
        t.text("live_raid_heading", "RAID TARGET");
        t.col().part("dialog_number").align(Align::Stretch);
        t.field(raid_target(), "naddr..")
            .part("dialog_number_field")
            .surface_none()
            .keyboard(KeyboardHint::Url);
        t.end();
        t.end();
        t.col().part("live_raid_group").align(Align::Stretch);
        t.text("live_raid_heading", "RAID MESSAGE");
        t.col().part("dialog_number").align(Align::Stretch);
        t.field(raid_message(), "")
            .part("dialog_number_field")
            .surface_none();
        t.end();
        t.end();
        crate::dialog::button(t, go, raid_go(), "dialog.raid", "Raid!", false, true);
        t.end();
    }
}

fn highlight(t: &mut Tree, chat: &ChatScreen, z: &Zap) {
    let who = z
        .sender
        .as_ref()
        .map_or_else(|| "Anon".to_string(), |s| chat.log.display_name(s));
    t.col()
        .part("live_highlight")
        .align(Align::Stretch)
        .named("live.highlight");
    t.row()
        .part("live_highlight_head")
        .align(Align::Center)
        .justify(Justify::SpaceBetween);
    t.text("live_highlight_name", &who).flex(1.0);
    t.text(
        "live_highlight_sats",
        &format!("{} sats", grouped(z.sats())),
    );
    t.end();
    if !z.message.is_empty() {
        paragraphs(
            t,
            "live_highlight_message",
            &z.message,
            &|key| chat.log.display_name(key),
            &chat.links,
            None,
        );
    }
    t.end();
}
