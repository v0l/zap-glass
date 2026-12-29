use glasswork::core::flow::Justify;
use glasswork::core::input::KeyName;
use glasswork::core::scale::MIN_TOUCH_DP;
use glasswork::core::text_focus::KeyboardHint;
use glasswork::widgets::{Align, Id, Piece, Responses, Role, Run, Space, Tree};

use crate::chat::{
    ChatLog, Delivery, Item, Message, Seg, WEB_APP_CHAT_LIMIT_ROWS, Zap, format_sats,
    format_zap_sats, picture_of, segments,
};
use crate::complete::{Completion, complete};
use crate::emoji_picker::{self, EmojiPicker};
use crate::links::{Links, Target};
use crate::model::{Status, Stream};
use crate::zap::WEB_APP_SATS_PRESETS;
use crate::{dialog, home};

const ZAP_COLUMNS: u32 = 5;
const ZAP_COMMENT_ROWS: u32 = 2;
const ZAP_DIALOG_TALLEST_DP: f32 = 460.0;
pub const EMOJI_DP: f32 = 20.0;
const INVOICE_END_CHARS: usize = 16;
pub const TOP_ZAPPERS: usize = 10;
pub const NAMED_MARKERS: usize = 20;
const NO_CHAT_WEEK_SECS: u64 = 7 * 24 * 60 * 60;

pub fn list() -> Id {
    Id::new("chat-list")
}
pub fn composer() -> Id {
    Id::new("chat-composer")
}
pub fn send() -> Id {
    Id::new("chat-send")
}
pub fn suggestion(i: usize) -> Id {
    Id::new("chat-suggestion").index(i as u32)
}
pub fn suggestion_image(i: usize) -> Id {
    Id::new("chat-suggestion-image").index(i as u32)
}
pub fn emoji_button() -> Id {
    Id::new("chat-emoji-button")
}
pub fn picker() -> Id {
    Id::new("chat-picker")
}
pub fn zappers() -> Id {
    Id::new("chat-zappers")
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionChoice {
    pub content: String,
    pub label: String,
}

pub const WEB_APP_LIKE_LABEL: &str = "Like";
pub const WEB_APP_DISLIKE_LABEL: &str = "Dislike";
pub const MAX_PICKER_CUSTOM: usize = 6;

pub fn pick(i: usize, j: usize) -> Id {
    Id::new("chat-pick").index((i as u32) * 64 + (j as u32).min(63))
}

pub fn like(i: usize) -> Id {
    Id::new("chat-like").index(i as u32)
}
pub fn avatar(i: usize) -> Id {
    Id::new("chat-avatar").index(i as u32)
}
pub fn emoji_node(i: usize, j: usize) -> Id {
    Id::new("chat-emoji").index((i as u32) * 256 + (j as u32).min(255))
}
pub fn zap_unit(i: usize) -> Id {
    Id::new("chat-zap-unit").index(i as u32)
}

pub fn zap_custom() -> Id {
    Id::new("chat-zap-custom")
}

fn zap_scroll() -> Id {
    Id::new("chat-zap-scroll")
}

pub fn zap_dialog() -> Id {
    Id::new("zap-dialog")
}
pub fn zap_preset(i: usize) -> Id {
    Id::new("zap-preset").index(i as u32)
}
pub fn zap_amount() -> Id {
    Id::new("zap-amount")
}
pub fn zap_comment() -> Id {
    Id::new("zap-comment")
}
pub fn zap_pay() -> Id {
    Id::new("zap-pay")
}
pub fn zap_close() -> Id {
    Id::new("zap-close")
}
pub fn zap_copy() -> Id {
    Id::new("zap-copy")
}
pub fn zap_qr() -> Id {
    Id::new("zap-qr")
}
pub fn zap_back() -> Id {
    Id::new("zap-back")
}
pub fn zap_wallet() -> Id {
    Id::new("zap-wallet")
}
pub fn goal_bar() -> Id {
    Id::new("chat-goal")
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChatIntent {
    Send(String),
    React {
        id: String,
        author: String,
        content: String,
    },
    Zap {
        sats: u64,
        comment: String,
    },
    SetWallet(String),
    Copy(String),
    Repost {
        id: String,
        author: String,
    },
    Follow {
        key: String,
        on: bool,
        known: usize,
    },
}

pub enum ZapState {
    Choose,
    Working(String),
    Invoice { bolt11: String, sats: u64 },
    Done(String),
    Failed(String),
}

pub struct ZapSheet {
    pub open: bool,
    pub sats: u64,
    pub state: ZapState,
    pub custom: bool,
    pub usd: bool,
    pub to: Option<crate::talk::Subject>,
}

impl Default for ZapSheet {
    fn default() -> Self {
        ZapSheet {
            open: false,
            sats: WEB_APP_SATS_PRESETS[0],
            state: ZapState::Choose,
            custom: false,
            usd: false,
            to: None,
        }
    }
}

impl ZapSheet {
    pub fn amounts(&self, t: &mut Tree) {
        t.wrap().part("dialog_units").align(Align::Start);
        for (i, unit) in ["SATS", "USD"].iter().enumerate() {
            let on = self.usd == (i == 1);
            let at = format!("dialog.unit.{i}");
            dialog::button(t, "dialog_unit", zap_unit(i), &at, unit, on, false);
        }
        t.end();
        t.col().part("dialog_group").align(Align::Stretch);
        t.text("dialog_label", "Zap amount in SATS")
            .named("dialog.text.0");
        t.grid(ZAP_COLUMNS)
            .part("dialog_grid")
            .align(Align::Stretch);
        if !self.custom {
            for (i, sats) in WEB_APP_SATS_PRESETS.iter().enumerate() {
                let at = format!("dialog.amount.{i}");
                let on = *sats == self.sats;
                dialog::button(
                    t,
                    "dialog_choice",
                    zap_preset(i),
                    &at,
                    &format_sats(*sats),
                    on,
                    true,
                );
            }
        }
        let at = format!("dialog.amount.{}", WEB_APP_SATS_PRESETS.len());
        dialog::button(
            t,
            "dialog_choice",
            zap_custom(),
            &at,
            "Custom",
            self.custom,
            true,
        );
        t.end();
        if self.custom {
            t.col().part("dialog_number").align(Align::Stretch);
            t.field(zap_amount(), "")
                .part("dialog_number_field")
                .surface_none()
                .keyboard(KeyboardHint::Number);
            t.end();
        }
        t.end();
    }

    pub fn apply_amounts(&mut self, r: &Responses, typed: &str, fill: &mut Vec<(Id, String)>) {
        for (i, usd) in [(0, false), (1, true)] {
            if r.clicked(zap_unit(i)) {
                self.usd = usd;
            }
        }
        if r.clicked(zap_custom()) {
            self.custom = !self.custom;
            if self.custom {
                fill.push((zap_amount(), self.sats.to_string()));
            }
        }
        for (i, sats) in WEB_APP_SATS_PRESETS.iter().enumerate() {
            if r.clicked(zap_preset(i)) {
                self.sats = *sats;
            }
        }
        if self.custom
            && (r.changed(zap_amount()) || r.clicked(zap_pay()))
            && let Ok(s) = crate::zap::parse_amount(typed)
        {
            self.sats = s;
        }
    }
}

#[derive(Default)]
pub struct ChatScreen {
    pub links: Links,
    pub log: ChatLog,
    pub stream: Option<String>,
    pub notice: String,
    pub zap: ZapSheet,
    pub intents: Vec<ChatIntent>,
    pub followed: Option<crate::model::RawEvent>,
    pub signed_in: bool,
    pub wallet: bool,
    pub clear_composer: bool,
    pub avatar_dp: f32,
    pub max_len: Option<usize>,
    pub starts: Option<u64>,
    pub ends: Option<u64>,
    pub closed: bool,
    pub now: u64,
    pub picker: Option<usize>,
    pub suggest: Completion,
    pub highlighted: usize,
    pub accept: Option<usize>,
    pub dismissed: Option<String>,
    pub emoji: EmojiPicker,
    pub fill: Vec<(Id, String)>,
}

impl ChatScreen {
    pub fn offer(&mut self, text: &str, caret: usize) -> bool {
        if self.dismissed.as_deref() != Some(text) {
            self.dismissed = None;
        }
        let next = if self.signed_in && self.dismissed.is_none() {
            complete(&self.log, text, caret)
        } else {
            Completion::default()
        };
        if next == self.suggest {
            return false;
        }
        if next.items != self.suggest.items {
            self.highlighted = 0;
            if !next.items.is_empty() {
                tracing::debug!(offered = next.items.len(), "chat suggestions");
            }
        }
        self.suggest = next;
        true
    }

    pub fn suggestion_key(&mut self, key: KeyName, text: &str) {
        let n = self.suggest.items.len();
        if n == 0 {
            return;
        }
        match key {
            KeyName::Up => self.highlighted = (self.highlighted + n - 1) % n,
            KeyName::Down => self.highlighted = (self.highlighted + 1) % n,
            KeyName::Enter => self.accept = Some(self.highlighted),
            KeyName::Escape => {
                self.dismissed = Some(text.to_string());
                self.suggest = Completion::default();
            }
            _ => {}
        }
    }

    pub fn suggestion_overlays(&self) -> Vec<(Id, String, bool)> {
        self.suggest
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((suggestion_image(i), s.image.clone()?, s.person)))
            .collect()
    }

    pub fn rows(&self) -> Vec<&Item> {
        let since = self
            .starts
            .unwrap_or_else(|| self.now.saturating_sub(NO_CHAT_WEEK_SECS));
        let all: Vec<&Item> = self
            .log
            .visible()
            .into_iter()
            .filter(|i| i.created_at() >= since && self.ends.is_none_or(|e| i.created_at() <= e))
            .collect();
        let from = all.len().saturating_sub(WEB_APP_CHAT_LIMIT_ROWS);
        all[from..].to_vec()
    }

    fn timeline(&self) -> Vec<Line<'_>> {
        let mut events: Vec<(u64, Line<'_>)> = self
            .rows()
            .into_iter()
            .enumerate()
            .map(|(i, item)| (item.created_at(), Line::Item(i, item)))
            .collect();
        if let Some(at) = self.starts {
            let first = events.partition_point(|e| e.0 < at);
            events.insert(first, (at, Line::Rule("Stream started")));
        }
        if let Some(at) = self.ends {
            let after = events.partition_point(|e| e.0 <= at);
            events.insert(after, (at, Line::Rule("Stream ended")));
        }
        let mut out = Vec::with_capacity(events.len());
        let mut day = None;
        for (at, line) in events {
            let next = date_label(at);
            if day.as_ref().is_some_and(|d| *d != next) {
                out.push(Line::Date(next.clone()));
            }
            day = Some(next);
            out.push(line);
        }
        out
    }

    pub fn follow(&mut self, s: &Stream, now: u64) {
        self.starts = (s.starts > 0).then_some(s.starts);
        self.ends = (s.ends > 0).then_some(s.ends);
        self.closed = s.status != Status::Live;
        self.now = now;
    }

    pub fn emoji_overlays(&self) -> Vec<(Id, String)> {
        let mut out = Vec::new();
        for (i, item) in self.rows().iter().enumerate() {
            if let Item::Message(m) = item {
                for (j, url) in image_emoji(m).into_iter().enumerate() {
                    out.push((emoji_node(i, j), url));
                }
            }
        }
        out
    }

    pub fn top_zappers(&self) -> Vec<(Option<String>, u64)> {
        let mut totals = self.log.top_zappers();
        totals.truncate(TOP_ZAPPERS);
        totals
    }

    pub fn reaction_choices(&self) -> Vec<ReactionChoice> {
        let mut out = vec![
            ReactionChoice {
                content: "+".to_string(),
                label: WEB_APP_LIKE_LABEL.to_string(),
            },
            ReactionChoice {
                content: "-".to_string(),
                label: WEB_APP_DISLIKE_LABEL.to_string(),
            },
        ];
        out.extend(
            self.log
                .emoji_pool()
                .into_iter()
                .take(MAX_PICKER_CUSTOM)
                .map(|(name, _)| ReactionChoice {
                    content: format!(":{name}:"),
                    label: format!(":{name}:"),
                }),
        );
        out
    }

    pub fn handle(&mut self, r: &Responses, field: &dyn Fn(Id) -> String) {
        let rows: Vec<(String, String)> = self
            .rows()
            .iter()
            .map(|i| match i {
                Item::Message(m) => (m.id.clone(), m.pubkey.clone()),
                Item::Zap(z) => (z.id.clone(), z.sender.clone().unwrap_or_default()),
            })
            .collect();
        if r.cancelled(picker()) {
            self.picker = None;
        }
        for (i, (id, author)) in rows.iter().enumerate() {
            if self.signed_in && r.clicked(like(i)) {
                self.picker = if self.picker == Some(i) {
                    None
                } else {
                    Some(i)
                };
            }
            for (j, choice) in self.reaction_choices().iter().enumerate() {
                if self.picker == Some(i) && r.clicked(pick(i, j)) {
                    self.intents.push(ChatIntent::React {
                        id: id.clone(),
                        author: author.clone(),
                        content: choice.content.clone(),
                    });
                    self.picker = None;
                }
            }
        }
        for i in 0..self.suggest.items.len() {
            if r.clicked(suggestion(i)) {
                self.accept = Some(i);
            }
        }
        if r.clicked(send()) || r.activated(composer()) {
            let text = field(composer()).trim().to_string();
            if !text.is_empty() {
                self.intents.push(ChatIntent::Send(text));
                self.clear_composer = true;
            }
        }
        let custom = self.log.emoji_pool();
        if let Some(picked) = self
            .emoji
            .handle(r, &field(emoji_picker::search()), &custom)
        {
            let text = format!("{}{picked}", field(composer()));
            self.fill.push((composer(), text));
        }
        if self.signed_in && r.clicked(emoji_button()) {
            self.emoji = EmojiPicker {
                open: !self.emoji.open,
                tone: self.emoji.tone,
                ..EmojiPicker::default()
            };
            self.fill.push((emoji_picker::search(), String::new()));
        }
        if r.clicked(zap_close()) || r.cancelled(zap_dialog()) {
            self.zap.open = false;
        }
        if self.zap.open {
            self.zap
                .apply_amounts(r, &field(zap_amount()), &mut self.fill);
            if r.clicked(zap_back()) {
                self.zap.open = false;
            }
        }
        if self.zap.open && r.clicked(zap_pay()) {
            self.intents.push(ChatIntent::Zap {
                sats: self.zap.sats,
                comment: field(zap_comment()).trim().to_string(),
            });
        }
        if r.clicked(zap_copy())
            && let ZapState::Invoice { bolt11, .. } = &self.zap.state
        {
            self.intents.push(ChatIntent::Copy(bolt11.clone()));
        }
        if r.clicked(zap_wallet()) {
            let text = field(zap_amount()).trim().to_string();
            if text.starts_with("nostr+walletconnect") {
                self.intents.push(ChatIntent::SetWallet(text));
            }
        }
    }

    pub fn popout(&self, t: &mut Tree) {
        t.col()
            .part("chat_popout_page")
            .align(Align::Stretch)
            .expand();
        t.col()
            .part("chat_popout")
            .id(crate::stream_page::chat())
            .align(Align::Stretch)
            .expand()
            .named("chat");
        self.zapper_row(t, false);
        self.goal(t);
        t.scroll(list())
            .part("chat_list_sheet")
            .expand()
            .from_end()
            .named("chat.list");
        t.col().part("chat_rows_sheet").align(Align::Stretch);
        let lines = self.timeline();
        for (at, line) in lines.iter().enumerate() {
            let newest_first = lines.len() - 1 - at;
            let name =
                (newest_first < NAMED_MARKERS).then(|| format!("chat.message.{newest_first}"));
            match line {
                Line::Item(i, Item::Message(m)) => self.message(t, *i, m, name.as_deref()),
                Line::Item(i, Item::Zap(z)) => self.zap_card(t, z, Some(avatar(*i))),
                Line::Rule(_) | Line::Date(_) => marker(t, line, name.as_deref()),
            }
        }
        t.end();
        t.end();
        t.end();
        t.end();
    }

    pub fn build(&self, t: &mut Tree, width: Option<f32>) {
        let wide = width.is_some();
        let part = if wide { "chat_panel" } else { "chat_sheet" };
        let b = t
            .col()
            .part(part)
            .id(crate::stream_page::chat())
            .align(Align::Stretch)
            .named("chat");
        match width {
            Some(w) => b.w(w),
            None => b.expand(),
        };
        if wide {
            t.text("chat_title", "Stream chat").named("chat.title");
        } else {
            t.row()
                .part("chat_handle")
                .justify(Justify::Center)
                .named("chat.handle");
            t.stack().part("chat_handle_bar");
            t.end();
            t.end();
        }
        self.zapper_row(t, wide);
        self.feed(t, wide);
        t.end();
    }

    pub fn feed(&self, t: &mut Tree, wide: bool) {
        self.goal(t);
        let b = t
            .scroll(list())
            .part(if wide { "chat_list" } else { "chat_list_sheet" })
            .expand()
            .from_end()
            .named("chat.list");
        b.named(match (wide, self.closed) {
            (true, false) => "chat.composer.0",
            (true, true) => "chat.composer",
            (false, _) => "chat.list",
        });
        t.col()
            .part(if wide { "chat_rows" } else { "chat_rows_sheet" })
            .align(Align::Stretch);
        let lines = self.timeline();
        let mut markers = lines
            .iter()
            .filter(|l| !matches!(l, Line::Item(..)))
            .count();
        let many = markers > 1;
        for line in &lines {
            match line {
                Line::Item(i, Item::Message(m)) => self.message(t, *i, m, None),
                Line::Item(i, Item::Zap(z)) => self.zap_card(t, z, Some(avatar(*i))),
                Line::Rule(_) | Line::Date(_) => {
                    markers -= 1;
                    let name = match (many, markers) {
                        (false, _) => Some("chat.marker".to_string()),
                        (true, n) if n < NAMED_MARKERS => Some(format!("chat.marker.{n}")),
                        _ => None,
                    };
                    marker(t, line, name.as_deref());
                }
            }
        }
        t.end();
        t.end();
        if !self.closed {
            self.composer(t, wide);
        }
        if !self.notice.is_empty() {
            t.label(&self.notice).role(Role::Hint).wrap_lines(3);
        }
    }

    fn zapper_row(&self, t: &mut Tree, wide: bool) {
        let zappers = self.top_zappers();
        if zappers.is_empty() {
            return;
        }
        t.scroll_x(self::zappers()).part(if wide {
            "chat_zappers"
        } else {
            "chat_zappers_sheet"
        });
        t.row().part("chat_zapper_list").align(Align::Start);
        for (i, (who, sats)) in zappers.iter().enumerate() {
            let name = if zappers.len() > 1 {
                format!("chat.zappers.{i}")
            } else {
                "chat.zappers".to_string()
            };
            t.row()
                .part("chat_zapper")
                .align(Align::Center)
                .named(&name);
            match who {
                Some(who) => {
                    t.picture("chat_zapper_face", Some(&self.picture(who)));
                }
                None => {
                    t.text("chat_zapper_text", "Anon");
                }
            }
            t.row().part("chat_zapper_sum").align(Align::Center);
            t.svg("chat_zapper_icon", "zap-filled");
            t.text("chat_zapper_text", &format_sats(*sats))
                .named(&format!("{name}.text"));
            t.end();
            t.end();
        }
        t.end();
        t.end();
    }

    fn picture(&self, who: &str) -> String {
        picture_of(self.log.person(who), who)
    }

    fn goal(&self, t: &mut Tree) {
        let Some(g) = self.log.goal() else { return };
        t.col()
            .part("chat_goal")
            .id(goal_bar())
            .align(Align::Stretch);
        if !g.description.is_empty() {
            t.label(&g.description).wrap_lines(2);
        }
        t.progress(self.log.goal_progress().unwrap_or(0.0));
        t.row().justify(Justify::SpaceBetween);
        let raised = format!("{} sats", format_sats(self.log.raised_msat() / 1000));
        t.text("chat_goal_sats", &raised);
        let target = format!("Goal: {}", format_sats(g.target_msat / 1000));
        t.text("chat_goal_text", &target);
        t.end();
        t.end();
    }

    fn name(&self, who: &str) -> String {
        self.log.display_name(who)
    }

    fn message(&self, t: &mut Tree, i: usize, m: &Message, name_as: Option<&str>) {
        let mut message = t
            .col()
            .part("chat_message")
            .id(like(i))
            .align(Align::Stretch);
        if let Some(name_as) = name_as {
            message = message.named(name_as);
        }
        if self.signed_in {
            message.focusable();
        }
        let host = self.log.scope().is_some_and(|s| s.host == m.pubkey);
        let name = self.name(&m.pubkey);
        let name_part = if host { "chat_name_host" } else { "chat_name" };
        let face = self.picture(&m.pubkey);
        let mut pieces = vec![Piece::Picture {
            part: "chat_face",
            source: Some(&face),
            id: Some(avatar(i)),
        }];
        if host {
            pieces.push(Piece::Svg {
                part: "chat_host_mark",
                name: "signal",
                id: None,
            });
        }
        pieces.push(Piece::Text(Run {
            text: &name,
            part: Some(name_part),
            id: None,
        }));
        let segs = segments(&m.content, &m.emoji);
        let names = mentions(&segs, &|p| self.name(p));
        pieces.push(plain(" "));
        pieces.extend(body(&segs, &names, &self.links, |k, _| Piece::Picture {
            part: "chat_emoji",
            source: None,
            id: Some(emoji_node(i, k)),
        }));
        if let Some(state) = self.log.delivery(&m.id) {
            let (part, text) = match state {
                Delivery::Sending => ("chat_delivery", " sending"),
                Delivery::Sent => ("chat_delivery", " sent"),
                Delivery::Failed => ("chat_delivery_failed", " failed"),
            };
            pieces.push(Piece::Text(Run {
                text,
                part: Some(part),
                id: None,
            }));
        }
        t.inline("chat_text", &pieces);
        let reactions = self.log.reactions_for(&m.id);
        if !reactions.is_empty() {
            let pool = self.log.emoji_pool();
            t.wrap().part("chat_reactions").align(Align::Center);
            for (content, _) in reactions {
                let shown = match content.as_str() {
                    "+" => "\u{1f49c}",
                    "-" => "\u{1f44e}",
                    other => other,
                };
                let custom = shown.trim_matches(':');
                match pool.iter().find(|(name, _)| name == custom) {
                    Some((_, url)) => t.picture("chat_emoji", Some(url)),
                    None => t.text("chat_reaction", shown),
                };
            }
            t.end();
        }
        if self.picker == Some(i) {
            t.menu(picker(), like(i));
            t.wrap().part("chat_picker").align(Align::Center);
            for (j, c) in self.reaction_choices().iter().enumerate() {
                t.button(pick(i, j), &c.label);
            }
            t.end();
            t.end();
        }
        t.end();
    }

    pub(crate) fn zap_card(&self, t: &mut Tree, z: &Zap, face: Option<Id>) {
        let who = match &z.sender {
            Some(s) => self.name(s),
            None => "Anon".to_string(),
        };
        t.col()
            .part(if z.big() { "chat_zap_big" } else { "chat_zap" })
            .align(Align::Stretch);
        t.row().part("chat_zap_head").align(Align::Center);
        t.row().part("chat_zap_who").flex(1.0).align(Align::Center);
        if let Some(sender) = &z.sender {
            let picture = t.picture("chat_zap_face", Some(&self.picture(sender)));
            if let Some(id) = face {
                picture.id(id);
            }
        }
        t.text("chat_zap_name", &who).shrinks();
        t.end();
        t.row().part("chat_zap_sum").align(Align::Center);
        t.svg("chat_zap_icon", "zap-filled");
        let sum = format!("{} sats", format_zap_sats(z.sats()));
        t.text("chat_zap_sats", &sum);
        t.end();
        t.end();
        if !z.message.is_empty() {
            paragraphs(
                t,
                "chat_zap_message",
                &z.message,
                &|key| self.name(key),
                &self.links,
                None,
            );
        }
        t.end();
    }

    fn composer(&self, t: &mut Tree, wide: bool) {
        let (part, outer, inner) = match (wide, self.signed_in) {
            (true, false) => ("chat_composer", "chat.composer.1", None),
            (true, true) => ("chat_composer", "chat.composer.1", Some("chat.input")),
            (false, _) => ("chat_composer_sheet", "chat.composer", Some("chat.input")),
        };
        if self.signed_in {
            self.suggestions(t);
        }
        t.col().part(part).align(Align::Stretch).named(outer);
        if self.signed_in {
            self.emoji.build_anchor(t);
        }
        if !self.signed_in {
            t.row().align(Align::Start);
            t.text("chat_login", "Log in to chat.").named("chat.input");
            t.end();
        } else {
            self.input_box(t, "Message", (None, inner, "chat.button"));
        }
        t.end();
    }

    pub fn input(&self, t: &mut Tree, placeholder: &str, name: &str) {
        if self.signed_in {
            self.suggestions(t);
            self.emoji.build_anchor(t);
        }
        let (outer, button) = (format!("{name}.input"), format!("{name}.button"));
        self.input_box(t, placeholder, (Some(&outer), None, &button));
    }

    fn input_box(
        &self,
        t: &mut Tree,
        placeholder: &str,
        (outer, inner, button): (Option<&str>, Option<&str>, &str),
    ) {
        let row = t.row().part("chat_box").align(Align::Center);
        if let Some(name) = outer {
            row.named(name);
        }
        let field = t
            .field(composer(), placeholder)
            .part(if outer.is_some() {
                "comment_field"
            } else {
                "chat_field"
            })
            .surface_none()
            .flex(1.0);
        if let Some(name) = inner {
            field.named(name);
        }
        for (k, id, icon) in [(0, emoji_button(), "face"), (1, send(), "send")] {
            let part = if k == 0 {
                "chat_emoji_button"
            } else {
                "chat_send"
            };
            t.row()
                .part(part)
                .id(id)
                .focusable()
                .align(Align::Center)
                .named(&format!("{button}.{k}"));
            t.svg(&format!("{part}_icon"), icon);
            t.end();
        }
        t.end();
    }

    fn suggestions(&self, t: &mut Tree) {
        if self.suggest.items.is_empty() {
            return;
        }
        t.col().gap(Space::Xs).align(Align::Stretch);
        for (i, s) in self.suggest.items.iter().enumerate() {
            t.list_row(suggestion(i))
                .min_h(MIN_TOUCH_DP)
                .gap(Space::Sm)
                .selected(i == self.highlighted);
            let side = if s.person { self.avatar_dp } else { EMOJI_DP };
            let initial = s.label.trim_start_matches(':').chars().next();
            t.tile(&initial.map(String::from).unwrap_or_default())
                .id(suggestion_image(i))
                .size(side, side);
            t.label(&s.label).expand().wrap_lines(1);
            t.end();
        }
        t.end();
    }

    pub fn sheet(&self, t: &mut Tree, name: &str) {
        if !self.zap.open {
            return;
        }
        let title = format!("Zap {name}");
        let frame = dialog::Frame {
            id: zap_dialog(),
            kind: dialog::Kind::Closable(zap_close()),
            scroll: zap_scroll(),
            title: &title,
            title_part: "dialog_title_text",
            icon: Some("zap-filled"),
            tallest_dp: ZAP_DIALOG_TALLEST_DP,
        };
        dialog::dialog(t, frame, |t| match &self.zap.state {
            ZapState::Choose | ZapState::Failed(_) => self.choose(t, name),
            ZapState::Working(s) => {
                t.busy();
                t.text("dialog_note", s);
            }
            ZapState::Invoice { bolt11, .. } => invoice_view(t, bolt11, false),
            ZapState::Done(s) => {
                t.text("dialog_note", s);
            }
        });
    }

    fn choose(&self, t: &mut Tree, name: &str) {
        self.zap.amounts(t);
        t.col().part("dialog_group").align(Align::Stretch);
        let ask = format!("Your comment for {name}");
        t.text("dialog_label", &ask).named("dialog.text.1");
        t.col()
            .part("dialog_input")
            .align(Align::Stretch)
            .named("dialog.input");
        t.field(zap_comment(), "Nice!")
            .part("dialog_input_field")
            .surface_none()
            .multiline(ZAP_COMMENT_ROWS);
        t.end();
        t.end();
        pay_button(t, "Zap!", self.signed_in);
        if let ZapState::Failed(e) = &self.zap.state {
            t.text("dialog_note", e);
        }
    }
}

pub fn pay_button(t: &mut Tree, label: &str, enabled: bool) {
    let part = match (home::compact_buttons(t.width), enabled) {
        (false, true) => "dialog_primary",
        (false, false) => "dialog_primary_off",
        (true, true) => "dialog_primary_small",
        (true, false) => "dialog_primary_small_off",
    };
    t.row()
        .part(part)
        .id(zap_pay())
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center)
        .disabled(!enabled)
        .named("dialog.button.0");
    t.text(&format!("{part}_text"), label);
    t.end();
}

pub fn invoice_view(t: &mut Tree, bolt11: &str, copied: bool) {
    t.qr("dialog_zap_qr", &bolt11.to_uppercase())
        .id(zap_qr())
        .align_self(Align::Center, Align::Start)
        .named("dialog.qr");
    t.row()
        .part("dialog_auth_copy")
        .id(zap_copy())
        .focusable()
        .align(Align::Center)
        .align_self(Align::Center, Align::Start)
        .named("dialog.copy");
    t.text(
        "dialog_auth_copy_text",
        &crate::login_screen::shortened(bolt11, INVOICE_END_CHARS, INVOICE_END_CHARS),
    );
    t.svg(
        "dialog_auth_copy_icon",
        if copied { "check" } else { "copy" },
    );
    t.end();
    dialog::button(
        t,
        "dialog_secondary",
        zap_back(),
        "dialog.back",
        "Back",
        false,
        true,
    );
}

pub fn image_emoji(m: &Message) -> Vec<String> {
    segments(&m.content, &m.emoji)
        .into_iter()
        .filter_map(|s| match s {
            Seg::Emoji { url, .. } => Some(url),
            _ => None,
        })
        .collect()
}

enum Line<'a> {
    Item(usize, &'a Item),
    Rule(&'static str),
    Date(String),
}

fn marker(t: &mut Tree, line: &Line<'_>, name: Option<&str>) {
    match line {
        Line::Rule(text) => {
            let row = t.row().part("chat_rule").align(Align::Center);
            if let Some(name) = name {
                row.named(name);
            }
            t.stack().part("chat_rule_line").flex(1.0);
            t.end();
            let label = t.text("chat_rule_text", text);
            if let Some(name) = name {
                label.named(&format!("{name}.text"));
            }
            t.stack().part("chat_rule_line").flex(1.0);
            t.end();
            t.end();
        }
        Line::Date(date) => {
            let row = t.row().part("chat_date").justify(Justify::Center);
            if let Some(name) = name {
                row.named(name);
            }
            let label = t.text("chat_date_text", date);
            if let Some(name) = name {
                label.named(&format!("{name}.text"));
            }
            t.end();
        }
        Line::Item(..) => {}
    }
}

fn date_label(secs: u64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%b %-d, %Y")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn has_links(text: &str) -> bool {
    segments(text, &[])
        .iter()
        .any(|s| matches!(s, Seg::Mention(_) | Seg::Link(_)))
}

pub fn paragraphs(
    t: &mut Tree,
    part: &str,
    text: &str,
    name: &dyn Fn(&str) -> String,
    links: &Links,
    named: Option<&str>,
) {
    t.col().align(Align::Stretch);
    for (i, line) in text.split('\n').enumerate() {
        let segs = segments(line, &[]);
        let names = mentions(&segs, name);
        let mut pieces = body(&segs, &names, links, |_, _| plain(""));
        if pieces.is_empty() {
            pieces.push(plain("\u{a0}"));
        }
        let built = t.inline(part, &pieces);
        if let (0, Some(named)) = (i, named) {
            built.named(named);
        }
    }
    t.end();
}

pub fn mentions(segs: &[Seg], name: &dyn Fn(&str) -> String) -> Vec<String> {
    segs.iter()
        .filter_map(|s| match s {
            Seg::Mention(p) => Some(name(p)),
            _ => None,
        })
        .collect()
}

pub fn body<'a>(
    segs: &'a [Seg],
    names: &'a [String],
    links: &Links,
    emoji: impl Fn(usize, &'a str) -> Piece<'a>,
) -> Vec<Piece<'a>> {
    let mut names = names.iter();
    let mut seen = 0;
    segs.iter()
        .map(|s| match s {
            Seg::Text(x) | Seg::Unicode(x) => plain(x),
            Seg::Mention(key) => linked(
                names.next().map_or("", String::as_str),
                Some(Target::Profile(key.clone())),
                links,
            ),
            Seg::Link(u) => linked(u, Target::web(u), links),
            Seg::Emoji { url, .. } => {
                seen += 1;
                emoji(seen - 1, url)
            }
        })
        .collect()
}

fn plain(text: &str) -> Piece<'_> {
    Piece::Text(Run {
        text,
        part: None,
        id: None,
    })
}

fn linked<'a>(text: &'a str, target: Option<Target>, links: &Links) -> Piece<'a> {
    Piece::Text(Run {
        text,
        part: Some("chat_link"),
        id: target.map(|target| links.add(target)),
    })
}
