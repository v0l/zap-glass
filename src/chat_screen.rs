use glass_bench::core::SizeClass;
use glass_bench::core::input::KeyName;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::ui::qr::QrModules;
use glass_bench::widgets::{Align, Id, Responses, Role, Space, Surface, Tree};

use crate::chat::{
    ChatLog, Item, Message, Seg, WEB_APP_CHAT_LIMIT_ROWS, Zap, emoji_only, format_sats, segments,
    unicode_label,
};
use crate::complete::{Completion, complete};
use crate::zap::WEB_APP_SATS_PRESETS;

pub const ZAP_SHEET_MAX_DP: f32 = 420.0;
pub const SHEET_MARGIN_DP: f32 = 16.0;
pub const BOTTOM_NAV_CLEARANCE_DP: f32 = 80.0;
pub const EMOJI_DP: f32 = 20.0;
pub const EMOJI_ONLY_DP: f32 = 40.0;
pub const QR_SIDE_DP: f32 = 220.0;
pub const LINK_RGB: u32 = 0x6EA8FE;
pub const MENTION_RGB: u32 = 0xFFB000;
pub const ZAP_RGB: u32 = 0xFFB000;
pub const MAX_TEXT_LINES: usize = u16::MAX as usize;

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
pub fn zap_open() -> Id {
    Id::new("chat-zap-open")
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
}

pub enum ZapState {
    Choose,
    Working(String),
    Invoice {
        bolt11: String,
        qr: Option<QrModules>,
        sats: u64,
    },
    Done(String),
    Failed(String),
}

pub struct ZapSheet {
    pub open: bool,
    pub sats: u64,
    pub state: ZapState,
}

impl Default for ZapSheet {
    fn default() -> Self {
        ZapSheet {
            open: false,
            sats: WEB_APP_SATS_PRESETS[0],
            state: ZapState::Choose,
        }
    }
}

#[derive(Default)]
pub struct ChatScreen {
    pub log: ChatLog,
    pub stream: Option<String>,
    pub notice: String,
    pub zap: ZapSheet,
    pub intents: Vec<ChatIntent>,
    pub signed_in: bool,
    pub wallet: bool,
    pub clear_composer: bool,
    pub avatar_dp: f32,
    pub stick: bool,
    pub max_len: Option<usize>,
    pub last_rows: usize,
    pub stick_frames: u8,
    pub picker: Option<usize>,
    pub suggest: Completion,
    pub highlighted: usize,
    pub accept: Option<usize>,
    pub dismissed: Option<String>,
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
        let all = self.log.visible();
        let from = all.len().saturating_sub(WEB_APP_CHAT_LIMIT_ROWS);
        all[from..].to_vec()
    }

    pub fn note_rows(&mut self) -> bool {
        let n = self.rows().len();
        let grew = n != self.last_rows;
        self.last_rows = n;
        grew
    }

    pub fn avatar_overlays(&self) -> Vec<(Id, String)> {
        self.rows()
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let who = item.sender()?;
                let url = self.log.person(who)?.picture.clone()?;
                Some((avatar(i), url))
            })
            .collect()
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
        for (i, (id, author)) in rows.iter().enumerate() {
            if r.clicked(like(i)) {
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
        if r.clicked(zap_open()) {
            self.zap.open = true;
            self.zap.state = ZapState::Choose;
        }
        if r.clicked(zap_close()) || r.cancelled(zap_dialog()) {
            self.zap.open = false;
        }
        for (i, sats) in WEB_APP_SATS_PRESETS.iter().enumerate() {
            if r.clicked(zap_preset(i)) {
                self.zap.sats = *sats;
            }
        }
        if (r.changed(zap_amount()) || r.clicked(zap_pay()))
            && let Ok(s) = crate::zap::parse_amount(&field(zap_amount()))
        {
            self.zap.sats = s;
        }
        if r.clicked(zap_pay()) {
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

    pub fn build(&self, t: &mut Tree, width: Option<f32>) {
        let b = t
            .panel()
            .id(crate::stream_page::chat())
            .gap(Space::Sm)
            .align(Align::Stretch);
        match width {
            Some(w) => b.w(w),
            None => b.expand(),
        };
        self.goal(t);
        t.scroll(list()).expand();
        t.col().gap(Space::Sm).pad(Space::Xs).align(Align::Stretch);
        let rows = self.rows();
        if rows.is_empty() {
            t.label("No messages yet").dim();
        }
        for (i, item) in rows.iter().enumerate() {
            match item {
                Item::Message(m) => self.message(t, i, m),
                Item::Zap(z) => self.zap_row(t, i, z),
            }
        }
        t.end();
        t.end();
        self.composer(t);
        if !self.notice.is_empty() {
            t.label(&self.notice).role(Role::Hint).wrap_lines(3);
        }
        t.end();
    }

    fn goal(&self, t: &mut Tree) {
        let Some(g) = self.log.goal() else { return };
        t.col().id(goal_bar()).gap(Space::Xs).align(Align::Stretch);
        if !g.description.is_empty() {
            t.label(&g.description).wrap_lines(2);
        }
        t.progress(self.log.goal_progress().unwrap_or(0.0));
        t.label(&format!(
            "{} of {} sats",
            format_sats(self.log.raised_msat() / 1000),
            format_sats(g.target_msat / 1000)
        ))
        .role(Role::Hint);
        t.end();
    }

    fn name(&self, who: &str) -> String {
        self.log.display_name(who)
    }

    fn message(&self, t: &mut Tree, i: usize, m: &Message) {
        let segs = segments(&m.content, &m.emoji);
        let big = emoji_only(&segs);
        t.row().gap(Space::Sm).align(Align::Start);
        let name = self.name(&m.pubkey);
        t.tile(&name.chars().next().map(String::from).unwrap_or_default())
            .id(avatar(i))
            .size(self.avatar_dp, self.avatar_dp);
        t.col().expand().gap(Space::Xs).align(Align::Stretch);
        t.label(&name).role(Role::Hint).wrap_lines(1);
        self.body(t, i, &segs, big);
        let reactions = self.log.reactions_for(&m.id);
        t.wrap().gap(Space::Xs).align(Align::Center);
        t.button(like(i), "React").disabled(!self.signed_in);
        if self.picker == Some(i) {
            for (j, c) in self.reaction_choices().iter().enumerate() {
                t.button(pick(i, j), &c.label);
            }
        }
        for (content, n) in reactions {
            let shown = match content.as_str() {
                "+" => format!("{WEB_APP_LIKE_LABEL} {n}"),
                "-" => format!("{WEB_APP_DISLIKE_LABEL} {n}"),
                other => format!("{} {n}", unicode_or_text(other)),
            };
            t.badge(&shown);
        }
        t.end();
        t.end();
        t.end();
    }

    fn body(&self, t: &mut Tree, i: usize, segs: &[Seg], big: bool) {
        if segs.iter().all(|s| matches!(s, Seg::Text(_))) {
            let text: String = segs
                .iter()
                .map(|s| match s {
                    Seg::Text(x) => x.as_str(),
                    _ => "",
                })
                .collect();
            t.label(&text).wrap_lines(MAX_TEXT_LINES);
            return;
        }
        t.wrap().gap(Space::Xs).align(Align::Center);
        let mut j = 0;
        for s in segs {
            match s {
                Seg::Text(x) => {
                    for w in x.split_whitespace() {
                        t.label(w).wrap_lines(1);
                    }
                }
                Seg::Mention(p) => {
                    t.label(&format!("@{}", self.name(p)))
                        .tint(MENTION_RGB)
                        .wrap_lines(1);
                }
                Seg::Link(u) => {
                    t.label(u).tint(LINK_RGB).wrap_lines(1);
                }
                Seg::Emoji { code, .. } => {
                    let side = if big { EMOJI_ONLY_DP } else { EMOJI_DP };
                    t.custom(emoji_node(i, j), side, side);
                    let _ = code;
                    j += 1;
                }
                Seg::Unicode(g) => {
                    let l = t.label(&unicode_label(g)).wrap_lines(1);
                    if big {
                        l.text_size(20.0);
                    }
                }
            }
        }
        t.end();
    }

    fn zap_row(&self, t: &mut Tree, i: usize, z: &Zap) {
        let who = match &z.sender {
            Some(s) => self.name(s),
            None => "Anonymous".to_string(),
        };
        let b = t
            .col()
            .gap(Space::Xs)
            .pad(Space::Sm)
            .surface(Surface::Raised)
            .align(Align::Stretch);
        if z.big() {
            b.tint(ZAP_RGB);
        }
        t.row().gap(Space::Sm).align(Align::Center);
        t.label(&who).wrap_lines(1).expand();
        t.badge(&format!("{} sats", format_sats(z.sats())));
        t.end();
        if !z.message.is_empty() {
            t.label(&z.message).wrap_lines(MAX_TEXT_LINES);
        }
        let _ = i;
        t.end();
    }

    fn composer(&self, t: &mut Tree) {
        if !self.signed_in {
            t.label("Sign in to chat and zap")
                .role(Role::Hint)
                .wrap_lines(2);
            return;
        }
        self.suggestions(t);
        t.row().gap(Space::Sm).align(Align::Center);
        t.field(composer(), "Write a message").expand();
        t.button(send(), "Send");
        t.button(zap_open(), "Zap");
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

    pub fn sheet(&self, t: &mut Tree, class: SizeClass) {
        if !self.zap.open {
            return;
        }
        let _ = class;
        let w = (t.width - SHEET_MARGIN_DP * 2.0).clamp(0.0, ZAP_SHEET_MAX_DP);
        let nav = if class.side_nav() {
            0.0
        } else {
            BOTTOM_NAV_CLEARANCE_DP
        };
        let h = (t.height - SHEET_MARGIN_DP * 2.0 - nav).max(0.0);
        t.dialog(zap_dialog()).dismissable();
        t.panel()
            .w(w)
            .max_h(h)
            .gap(Space::Sm)
            .pad(Space::Md)
            .align_self(Align::Center, Align::Start)
            .align(Align::Stretch);
        t.row().gap(Space::Sm).align(Align::Center);
        t.label("Send a zap").role(Role::Title).expand();
        t.button(zap_close(), "Close");
        t.end();
        match &self.zap.state {
            ZapState::Choose | ZapState::Failed(_) => self.choose(t, class),
            ZapState::Working(s) => {
                t.busy();
                t.label(s).wrap_lines(3);
            }
            ZapState::Invoice { bolt11, sats, .. } => {
                t.label(&format!(
                    "Pay {} sats with any lightning wallet",
                    format_sats(*sats)
                ))
                .wrap_lines(3);
                t.custom(zap_qr(), QR_SIDE_DP, QR_SIDE_DP)
                    .align_self(Align::Center, Align::Start);
                t.label(bolt11).dim().wrap_lines(2);
                t.button(zap_copy(), "Copy invoice");
            }
            ZapState::Done(s) => {
                t.label(s).wrap_lines(3);
            }
        }
        t.end();
        t.end();
    }

    fn choose(&self, t: &mut Tree, class: SizeClass) {
        t.wrap().gap(Space::Xs).align(Align::Center);
        let shown = if class.side_nav() {
            WEB_APP_SATS_PRESETS.len()
        } else {
            crate::zap::PRESET_COUNT_COMPACT
        };
        for (i, sats) in WEB_APP_SATS_PRESETS.iter().enumerate().take(shown) {
            t.button(zap_preset(i), &format_sats(*sats))
                .selected(*sats == self.zap.sats);
        }
        t.end();
        t.field(zap_amount(), "Custom amount in sats")
            .keyboard(KeyboardHint::Number);
        t.field(zap_comment(), "Comment");
        let pay = format!("Zap {} sats", format_sats(self.zap.sats));
        t.button(zap_pay(), &pay).disabled(!self.signed_in);
        if self.wallet {
            t.label("Paying with your connected wallet")
                .role(Role::Hint);
        } else {
            t.label("No wallet connected: you will get an invoice to scan")
                .role(Role::Hint)
                .wrap_lines(2);
        }
        if let ZapState::Failed(e) = &self.zap.state {
            t.label(e).role(Role::Hint).wrap_lines(4);
        }
    }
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

fn unicode_or_text(content: &str) -> String {
    if emojis::get(content).is_some() {
        unicode_label(content)
    } else {
        content.to_string()
    }
}
