use glass_bench::core::flow::Justify;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::widgets::{Align, Id, Query, Responses, Tree};

use crate::account_screen::{AccountScreen, CopyField, Intent, copy_field, end_panel, panel};
use crate::browse::{ZapRow, compact_sats};
use crate::chat::picture_of;
use crate::home::SM_DP;
use crate::model::{Status, Stream, coordinate};
use crate::screen::{View, grouped, list};

const SITE: &str = "https://zap.stream";
const COLUMNS_MIN_DP: f32 = 1024.0;
const XL_MIN_DP: f32 = 1280.0;
const PREVIEW_MIN_DP: f32 = 112.0;
const ACCOUNTS: [&str; 2] = ["Connect Twitch", "Connect YouTube"];
const SAMPLE_ZAP_SATS: u64 = 21_000;
const HIDDEN: &str = "•";

pub fn copy_url(i: usize) -> Id {
    Id::new("widget-copy").index(i as u32)
}

pub fn show_badges() -> Id {
    Id::new("widget-badges")
}

pub fn decay_field() -> Id {
    Id::new("widget-decay")
}

pub fn channel_field() -> Id {
    Id::new("widget-channel")
}

pub fn connect_account(i: usize) -> Id {
    Id::new("widget-connect").index(i as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    ZapAlert,
    Viewers,
    Music,
    Chat,
    TopZappers,
}

impl Overlay {
    pub const ALL: [Overlay; 5] = [
        Overlay::ZapAlert,
        Overlay::Viewers,
        Overlay::Music,
        Overlay::Chat,
        Overlay::TopZappers,
    ];

    pub fn url(self, npub: &str, badges: bool, decay: &str) -> String {
        match self {
            Overlay::ZapAlert => format!("{SITE}/alert/{npub}/zaps?volume=1"),
            Overlay::Viewers => format!("{SITE}/alert/{npub}/views"),
            Overlay::Music => format!("{SITE}/alert/{npub}/music"),
            Overlay::TopZappers => format!("{SITE}/alert/{npub}/top-zappers"),
            Overlay::Chat => {
                let mut url = format!("{SITE}/chat/{npub}#badges={badges}");
                if let Ok(seconds) = decay.trim().parse::<u64>()
                    && seconds > 0
                {
                    url.push_str(&format!("&decay={seconds}"));
                }
                url
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetsState {
    pub badges: bool,
}

impl Default for WidgetsState {
    fn default() -> Self {
        WidgetsState { badges: true }
    }
}

impl WidgetsState {
    pub fn apply(&mut self, r: &Responses, q: &Query, account: &mut AccountScreen) {
        let Some(session) = &account.session else {
            return;
        };
        if r.clicked(show_badges()) {
            self.badges = !self.badges;
            account.copied = None;
        }
        let decay = q.field_text(decay_field());
        for (i, overlay) in Overlay::ALL.into_iter().enumerate() {
            if r.clicked(copy_url(i)) {
                let url = overlay.url(&session.npub, self.badges, decay);
                account.intents.push(Intent::Copy(copy_url(i), url));
            }
        }
    }
}

pub fn build(t: &mut Tree, q: &Query, view: &View, account: &AccountScreen, state: &WidgetsState) {
    let width = view.size_dp.0;
    let small = width < SM_DP;
    t.scroll(list()).part("page_scroll").expand();
    t.row();
    t.col()
        .part(if small {
            "widgets_page_small"
        } else {
            "widgets_page"
        })
        .flex(1.0);
    let viewer = account
        .session
        .as_ref()
        .and_then(|s| nostr::key::PublicKey::parse(&s.npub).ok().map(|k| (s, k)));
    let Some((session, key)) = viewer else {
        t.text("widgets_login", "Please login first.")
            .named("title");
        t.end();
        t.end();
        t.end();
        return;
    };
    let viewer = key.to_hex();
    let page = Page {
        view,
        account,
        state,
        npub: &session.npub,
        decay: q.field_text(decay_field()),
        live: view
            .streams
            .iter()
            .find(|s| s.host == viewer && s.status == Status::Live),
        viewer: &viewer,
    };
    t.col().part("widgets_head");
    t.text("settings_title", "Stream widgets")
        .text_size((width * 0.026).clamp(24.0, 34.0))
        .named("title");
    t.text(
        "widgets_subtitle",
        "Add these to OBS as a Browser Source. Each one follows whichever stream you are live on.",
    )
    .named("subtitle");
    t.end();
    if width >= COLUMNS_MIN_DP {
        t.row().part("widgets_columns");
        t.col().part("widgets_column").flex(1.0);
        page.left(t);
        t.end();
        t.col().part("widgets_column").flex(1.0);
        page.right(t);
        t.end();
        t.end();
    } else {
        t.col().part("widgets_column");
        page.left(t);
        page.right(t);
        t.end();
    }
    account.notice_line(t);
    t.end();
    t.end();
    t.end();
}

struct Page<'a> {
    view: &'a View,
    account: &'a AccountScreen,
    state: &'a WidgetsState,
    npub: &'a str,
    viewer: &'a str,
    decay: &'a str,
    live: Option<&'a Stream>,
}

impl Page<'_> {
    fn left(&self, t: &mut Tree) {
        self.zap_alert(t);
        self.overlay(
            t,
            Overlay::Viewers,
            "Viewer count",
            "How many people are watching right now.",
            viewers,
        );
        self.overlay(
            t,
            Overlay::Music,
            "Now playing",
            "The track from your music status, for music apps that publish one.",
            |_, _| {},
        );
    }

    fn right(&self, t: &mut Tree) {
        self.chat(t);
        self.overlay(
            t,
            Overlay::TopZappers,
            "Top zappers",
            "The three biggest zappers on your current stream.",
            |t, s| self.top_zappers(t, s),
        );
    }

    fn url(&self, t: &mut Tree, overlay: Overlay, name: &str) {
        let i = overlay as usize;
        let url = overlay.url(self.npub, self.state.badges, self.decay);
        let secret = overlay == Overlay::Chat;
        let shown = if secret {
            HIDDEN.repeat(url.len())
        } else {
            url
        };
        let done = self.account.copied == Some(copy_url(i));
        let field = CopyField {
            part: "widgets_url_text",
            value: &shown,
            show_end: true,
            id: copy_url(i),
            done,
            name,
        };
        copy_field(t, &field);
    }

    fn overlay(
        &self,
        t: &mut Tree,
        overlay: Overlay,
        title: &str,
        description: &str,
        preview: impl FnOnce(&mut Tree, &Stream),
    ) {
        let n = overlay as usize;
        panel(t, n, title);
        t.text("settings_panel_text", description)
            .named(&format!("panel.{n}.text"));
        self.url(t, overlay, &format!("panel.{n}.input"));
        preview_box(t);
        match self.live {
            Some(s) => preview(t, s),
            None => {
                t.text("widgets_muted_small", "Shows here while you are live");
            }
        }
        t.end();
        end_panel(t);
    }

    fn zap_alert(&self, t: &mut Tree) {
        panel(t, 0, "Zap alert");
        t.text(
            "settings_panel_text",
            "Pops up for 10 seconds each time someone zaps your stream.",
        )
        .named("panel.0.text.0");
        self.url(t, Overlay::ZapAlert, "panel.0.input");
        preview_box(t);
        t.row().part("widgets_alert").align(Align::Center);
        let face = picture_of(self.view.social.people.get(self.viewer), self.viewer);
        t.picture("widgets_alert_face", Some(&face));
        t.col().part("widgets_alert_body").shrinks();
        t.row().part("widgets_alert_kicker").align(Align::Center);
        t.svg("widgets_alert_icon", "zap-filled");
        t.text("widgets_alert_label", "INCOMING ZAP");
        t.end();
        let name = self.view.social.name(self.viewer);
        let amount = format!("{}\u{a0}sats", compact_sats(SAMPLE_ZAP_SATS));
        t.wrap().part("widgets_alert_line");
        t.text("widgets_alert_title", &name);
        t.text("widgets_alert_title", "zapped");
        t.text("widgets_alert_amount", &amount);
        t.end();
        t.end();
        t.end();
        t.end();
        section(t, "TEXT TO SPEECH");
        t.text(
            "widgets_muted_small",
            "Text to speech is not available in this browser.",
        )
        .named("panel.0.text.1");
        t.end();
        end_panel(t);
    }

    fn chat(&self, t: &mut Tree) {
        let n = 3;
        let xl = self.view.size_dp.0 >= XL_MIN_DP;
        panel(t, n, "Chat");
        t.text(
            "settings_panel_text",
            "Your zap.stream chat, merged with any accounts you link below.",
        )
        .named("panel.3.text.0");
        self.url(t, Overlay::Chat, "panel.3.input.0");
        t.text(
            "widgets_warning",
            "Keep this link private. It holds the login tokens of your linked accounts.",
        )
        .named("panel.3.text.1");
        t.row()
            .part("widgets_check_row")
            .align(Align::Center)
            .id(show_badges())
            .focusable();
        t.row()
            .part(if self.state.badges {
                "widgets_check_on"
            } else {
                "widgets_check"
            })
            .align(Align::Center)
            .justify(Justify::Center);
        if self.state.badges {
            t.svg("widgets_check_icon", "check");
        }
        t.end();
        t.text("widgets_check_label", "Show badges");
        t.end();
        t.col().part("widgets_labelled");
        t.text("widgets_check_label", "Hide messages after (seconds)");
        t.row()
            .part("settings_input")
            .align(Align::Center)
            .named("panel.3.input.1");
        t.field(decay_field(), "")
            .keyboard(KeyboardHint::Number)
            .part("settings_field")
            .flex(1.0);
        t.end();
        t.end();
        section(t, "LINKED ACCOUNTS");
        t.col().part("widgets_accounts");
        for (i, label) in ACCOUNTS.into_iter().enumerate() {
            let part = if xl {
                "widgets_connect"
            } else {
                "widgets_connect_small"
            };
            disabled_button(t, part, i, label);
        }
        t.row().part("widgets_channel").align(Align::Center);
        t.row()
            .part("settings_input")
            .align(Align::Center)
            .flex(1.0)
            .named("panel.3.input.2");
        t.field(channel_field(), "Kick channel name")
            .part("settings_field")
            .flex(1.0);
        t.end();
        let part = if xl {
            "widgets_channel_connect"
        } else {
            "widgets_channel_connect_small"
        };
        disabled_button(t, part, ACCOUNTS.len(), "Connect");
        t.end();
        t.end();
        t.end();
        end_panel(t);
    }

    fn top_zappers(&self, t: &mut Tree, s: &Stream) {
        let top = top_three(self.view.social.zaps.rows(&coordinate(s)));
        t.wrap().part("widgets_overlay").align(Align::Center);
        t.row().part("widgets_alert_kicker").align(Align::Center);
        t.svg("widgets_alert_icon", "zap-filled");
        t.text("widgets_overlay_label", "TOP ZAPPERS");
        t.end();
        if top.is_empty() {
            t.text("widgets_muted", "No zaps yet");
        }
        for (sender, sats) in top {
            let name = sender
                .as_deref()
                .map_or_else(|| "Anon".to_string(), |p| self.view.social.name(p));
            let who = sender.as_deref().unwrap_or_default();
            let picture = picture_of(self.view.social.people.get(who), who);
            t.row().part("widgets_zapper").align(Align::Center);
            t.picture("widgets_zapper_face", Some(&picture));
            t.text("widgets_zapper_text", &name);
            t.svg("widgets_alert_icon", "zap-filled");
            t.text("widgets_zapper_text", &compact_sats(sats));
            t.end();
        }
        t.end();
    }
}

fn top_three(rows: &[ZapRow]) -> Vec<(Option<String>, u64)> {
    let mut totals: Vec<(Option<String>, u64)> = Vec::new();
    for row in rows {
        match totals.iter_mut().find(|t| t.0 == row.sender) {
            Some(t) => t.1 += row.sats(),
            None => totals.push((row.sender.clone(), row.sats())),
        }
    }
    totals.sort_by_key(|t| std::cmp::Reverse(t.1));
    totals.truncate(3);
    totals
}

fn viewers(t: &mut Tree, s: &Stream) {
    t.row().part("widgets_overlay").align(Align::Center);
    t.row().part("widgets_live_dot");
    t.end();
    match s.watching {
        Some(n) => {
            t.text("widgets_overlay_count", &grouped(n));
            t.text("widgets_overlay_text", "watching");
        }
        None => {
            t.text("widgets_muted", "No viewer data available");
        }
    }
    t.end();
}

fn preview_box(t: &mut Tree) {
    t.row()
        .part("widgets_preview")
        .min_h(PREVIEW_MIN_DP)
        .align(Align::Center)
        .justify(Justify::Center);
}

fn section(t: &mut Tree, title: &str) {
    t.col().part("widgets_section");
    t.text("widgets_section_title", title);
}

fn disabled_button(t: &mut Tree, part: &str, i: usize, label: &str) {
    let mut row = t.row().part(part).align(Align::Center);
    if i < ACCOUNTS.len() {
        row = row.justify(Justify::Center);
    }
    row.id(connect_account(i))
        .disabled(true)
        .named(&format!("panel.3.button.{i}"));
    t.text(&format!("{part}_text"), label)
        .named(&format!("panel.3.button.{i}.text"));
    t.end();
}

#[cfg(test)]
mod tests {
    use super::*;

    const NPUB: &str = "npub1x";

    #[test]
    fn every_overlay_url_points_at_the_site_with_the_viewer() {
        for o in Overlay::ALL {
            let url = o.url(NPUB, true, "");
            assert!(url.starts_with("https://zap.stream/"), "{url}");
            assert!(url.contains(NPUB), "{url}");
        }
    }

    #[test]
    fn the_chat_url_carries_badges_and_a_positive_decay() {
        let chat = |badges, decay| Overlay::Chat.url(NPUB, badges, decay);
        assert_eq!(chat(true, ""), "https://zap.stream/chat/npub1x#badges=true");
        assert_eq!(
            chat(false, "30"),
            "https://zap.stream/chat/npub1x#badges=false&decay=30"
        );
        assert_eq!(chat(true, "0"), chat(true, ""));
        assert_eq!(chat(true, "-4"), chat(true, ""));
    }
}
