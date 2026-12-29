use std::collections::HashMap;

use glass_bench::core::flow::Justify;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::widgets::parted::Run;
use glass_bench::widgets::{Align, Id, Query, Responses, Tree};
use nostr::event::{Event, Kind as EventKind};
use nostr::nips::nip01::Coordinate;
use nostr::nips::nip19::{Nip19Coordinate, ToBech32};
use serde_json::json;
use zap_stream_api_common::HistoryEntry;

use crate::account_screen::{end_panel, panel_with};
use crate::chat_screen::{
    ZapSheet, ZapState, invoice_view, pay_button, zap_amount, zap_back, zap_copy, zap_pay,
};
use crate::dialog::{self, Kind};
use crate::home;
use crate::links::{Links, Target};
use crate::live_dashboard::{
    Modal, action, modal_close, modal_dialog, modal_scroll, one_decimal, open_topup, see_all,
};
use crate::live_screen::{AccountView, LiveIntent, LiveScreen};
use crate::loader::unix_now;
use crate::model::{LIVE_EVENT_KIND, Status};
use crate::screen::grouped;

pub const PANEL_ROWS: u32 = 4;
pub const ALL_ROWS: u32 = 50;
const BALANCE_BESIDE_MIN_DP: f32 = 430.0;
const PROVIDER_NAME: &str = "zap.stream";
const CREDIT: i32 = 0;
const SHORT_KEY_CHARS: usize = 12;
const WITHDRAW_MIN_CHARS: usize = 3;
const INVOICE_PREFIX: &str = "lnbc";
const TOPUP_TALLEST_DP: f32 = 520.0;
const WITHDRAW_TALLEST_DP: f32 = 360.0;
const ROW_TALLEST_DP: f32 = 77.0;
const TITLE_TALLEST_DP: f32 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub enum RowWhat {
    Text(String),
    PastStream(String),
    Zap { from: String, comment: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryRow {
    pub created: u64,
    pub credit: bool,
    pub amount: f64,
    pub what: RowWhat,
}

impl HistoryRow {
    pub fn of(entry: &HistoryEntry) -> HistoryRow {
        let credit = entry.entry_type == CREDIT;
        let desc = entry.desc.clone().unwrap_or_default();
        let event = desc
            .starts_with('{')
            .then(|| Event::from_json(&desc).ok())
            .flatten();
        let what = match &event {
            Some(e) => event_what(e),
            None if desc.is_empty() && credit => RowWhat::Text("Topup".to_string()),
            None => RowWhat::Text(desc),
        };
        HistoryRow {
            created: entry.created,
            credit,
            amount: entry.amount,
            what,
        }
    }

    pub fn signed_amount(&self) -> String {
        let sign = if self.credit { "+" } else { "-" };
        format!("{sign}{}", amount_text(self.amount))
    }

    pub fn json(&self) -> serde_json::Value {
        let (kind, text, from) = match &self.what {
            RowWhat::Text(t) => ("text", t.as_str(), None),
            RowWhat::PastStream(url) => ("past_stream", url.as_str(), None),
            RowWhat::Zap { from, comment } => ("zap", comment.as_str(), Some(from.as_str())),
        };
        json!({
            "created": self.created,
            "credit": self.credit,
            "amount": self.amount,
            "kind": kind,
            "text": text,
            "from": from,
        })
    }

    pub fn line(&self, now: u64) -> String {
        let what = match &self.what {
            RowWhat::Text(t) => t.clone(),
            RowWhat::PastStream(url) => format!("Past Stream {url}"),
            RowWhat::Zap { from, comment } => format!("Zap from {} {comment}", short_key(from))
                .trim_end()
                .to_string(),
        };
        format!(
            "{}\t{}\t{what}",
            self.signed_amount(),
            crate::browse::time_ago(self.created, now)
        )
    }
}

fn event_what(e: &Event) -> RowWhat {
    if e.kind == EventKind::ZapRequest {
        return RowWhat::Zap {
            from: e.pubkey.to_hex(),
            comment: e.content.clone(),
        };
    }
    match e.kind.as_u16() {
        LIVE_EVENT_KIND => {
            let d = e.tags.identifier().unwrap_or_default();
            let at = Coordinate::new(e.kind, e.pubkey).identifier(d);
            match Nip19Coordinate::new(at, []).to_bech32() {
                Ok(naddr) => {
                    RowWhat::PastStream(format!("https://{}/{naddr}", crate::share::web_host()))
                }
                Err(_) => RowWhat::Text(String::new()),
            }
        }
        _ => RowWhat::Text(String::new()),
    }
}

pub fn amount_text(amount: f64) -> String {
    let fixed = format!("{:.3}", amount.abs());
    let (whole, part) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let whole = grouped(whole.parse().unwrap_or(0));
    let part = part.trim_end_matches('0');
    if part.is_empty() {
        whole
    } else {
        format!("{whole}.{part}")
    }
}

pub fn short_key(pubkey: &str) -> String {
    let npub = nostr::key::PublicKey::parse(pubkey)
        .ok()
        .and_then(|k| k.to_bech32().ok())
        .unwrap_or_else(|| pubkey.to_string());
    npub.chars().take(SHORT_KEY_CHARS).collect()
}

pub fn withdraw_button() -> Id {
    Id::new("live-open-withdraw")
}
pub fn withdraw_to() -> Id {
    Id::new("live-withdraw-to")
}
pub fn withdraw_amount() -> Id {
    Id::new("live-withdraw-amount")
}

#[derive(Default)]
pub struct Wallet {
    pub history: Option<Vec<HistoryRow>>,
    pub all: Option<Vec<HistoryRow>>,
    pub names: HashMap<String, String>,
    pub can_withdraw: bool,
    pub topup: ZapSheet,
    pub destination: String,
    pub sats: u64,
    pub withdrawing: bool,
    pub error: String,
    pub links: Links,
}

impl Wallet {
    fn takes_amount(&self) -> bool {
        !self.destination.starts_with(INVOICE_PREFIX)
    }

    pub fn stills_rows() -> Vec<HistoryRow> {
        let row = |age: u64, credit, amount, what| HistoryRow {
            created: unix_now().saturating_sub(age),
            credit,
            amount,
            what,
        };
        vec![
            row(120, true, 21_000.0, RowWhat::Text("Topup".to_string())),
            row(
                7_300,
                false,
                150.5,
                RowWhat::PastStream("https://zap.stream".to_string()),
            ),
            row(
                90_000,
                true,
                2_100.0,
                RowWhat::Zap {
                    from: "0".repeat(63) + "2",
                    comment: "Great stream".to_string(),
                },
            ),
            row(
                700_000,
                false,
                1_000.0,
                RowWhat::Text("Withdrawal".to_string()),
            ),
        ]
    }
}

impl LiveScreen {
    pub(crate) fn apply_wallet(&mut self, r: &Responses, q: &Query) {
        if r.clicked(open_topup()) {
            self.modal = Some(Modal::Topup);
            self.wallet.topup = ZapSheet::default();
            self.copied = None;
        }
        if r.clicked(withdraw_button()) {
            self.open_withdraw();
        }
        if r.clicked(see_all()) {
            self.modal = Some(Modal::Transactions);
            self.wallet.all = None;
            self.intents.push(LiveIntent::History(ALL_ROWS));
        }
        match self.modal {
            Some(Modal::Topup) => self.apply_topup(r, q),
            Some(Modal::Withdraw) => self.apply_withdraw(r, q),
            _ => {}
        }
    }

    pub fn show_stills_invoice(&mut self) {
        self.modal = Some(Modal::Topup);
        self.wallet.topup.state = ZapState::Invoice {
            bolt11: "lnbc10u1p3unsignedmeasurementinvoicethatcannotbepaid".to_string(),
            sats: 1000,
        };
    }

    pub(crate) fn open_withdraw(&mut self) {
        self.modal = Some(Modal::Withdraw);
        self.wallet.destination.clear();
        self.wallet.sats = 0;
        self.wallet.error.clear();
        self.wallet.withdrawing = false;
        self.fill.push((withdraw_to(), String::new()));
        self.fill.push((withdraw_amount(), "0".to_string()));
    }

    fn apply_topup(&mut self, r: &Responses, q: &Query) {
        let typed = q.field_text(zap_amount()).to_string();
        let sheet = &mut self.wallet.topup;
        sheet.apply_amounts(r, &typed, &mut self.fill);
        let idle = matches!(sheet.state, ZapState::Choose | ZapState::Failed(_));
        if idle && r.clicked(zap_pay()) && sheet.sats > 0 {
            sheet.state = ZapState::Working("Getting an invoice".to_string());
            self.intents.push(LiveIntent::Topup(sheet.sats));
        }
        if r.clicked(zap_copy())
            && let ZapState::Invoice { bolt11, .. } = &sheet.state
        {
            self.copied = Some(zap_copy());
            self.intents.push(LiveIntent::Copy(bolt11.clone()));
        }
        if r.clicked(zap_back()) {
            self.intents.push(LiveIntent::Refresh);
        }
    }

    fn apply_withdraw(&mut self, r: &Responses, q: &Query) {
        if !self.fill.is_empty() {
            return;
        }
        let w = &mut self.wallet;
        w.destination = q.field_text(withdraw_to()).trim().to_string();
        if w.takes_amount() {
            w.sats = q.field_text(withdraw_amount()).trim().parse().unwrap_or(0);
        }
        if r.clicked(zap_pay())
            && !w.withdrawing
            && w.destination.chars().count() >= WITHDRAW_MIN_CHARS
        {
            w.withdrawing = true;
            w.error.clear();
            self.intents.push(LiveIntent::Withdraw {
                destination: w.destination.clone(),
                sats: if w.takes_amount() { w.sats } else { 0 },
            });
        }
    }

    pub(crate) fn wallet_panel(&self, t: &mut Tree, a: &AccountView, width: f32) {
        panel_with(t, 1, "Wallet", |t| {
            t.stack().flex(1.0);
            t.end();
            if self.status != Status::Live {
                t.text("settings_panel_label", PROVIDER_NAME);
            }
        });
        let stacked = self.wallet.can_withdraw && width < BALANCE_BESIDE_MIN_DP;
        if stacked {
            t.col().part("live_balance_stack").align(Align::Stretch);
            t.col().align(Align::Stretch);
        } else {
            t.row().part("live_balance_row").align(Align::End);
            t.col().flex(1.0).align(Align::Stretch);
        }
        t.row().part("live_balance_line").align(Align::End);
        t.text("live_balance", &grouped(a.balance.max(0) as u64));
        t.text("live_sats", "sats");
        t.end();
        if let Some(e) = self.current_key()
            && let Some(minutes) = a.minutes_of_streaming(self.endpoint)
        {
            let hours = minutes / 60.0;
            let shown = if hours < 10.0 {
                one_decimal(hours)
            } else {
                grouped(hours.round() as u64)
            };
            t.text(
                if hours < 1.0 {
                    "live_hours_low"
                } else {
                    "live_hours"
                },
                &format!("About {shown} hours of {} streaming", e.label()),
            );
        }
        t.end();
        let part = if home::compact_buttons(t.width) {
            "settings_copy_button_small"
        } else {
            "settings_copy_button"
        };
        t.row().part("live_actions").align(Align::Center);
        let mut button = 0;
        if self.wallet.can_withdraw {
            action(
                t,
                part,
                withdraw_button(),
                "panel.1.button.0",
                None,
                "Withdraw",
            );
            button += 1;
        }
        action(
            t,
            part,
            open_topup(),
            &format!("panel.1.button.{button}"),
            None,
            "Topup",
        );
        t.end();
        t.end();
        t.col().part("live_foot").align(Align::Stretch);
        t.row().part("live_activity_head").align(Align::Center);
        t.text("live_activity", "Recent activity");
        t.stack().flex(1.0);
        t.end();
        action(
            t,
            "live_link",
            see_all(),
            &format!("panel.1.button.{}", button + 1),
            None,
            "See all",
        );
        t.end();
        self.history_list(t, self.wallet.history.as_deref(), "panel.1");
        t.end();
        end_panel(t);
    }

    fn history_list(&self, t: &mut Tree, rows: Option<&[HistoryRow]>, name: &str) {
        let Some(rows) = rows else {
            t.busy();
            return;
        };
        if rows.is_empty() {
            t.text("settings_panel_label", "No balance changes yet.")
                .named(&format!("{name}.text"));
            return;
        }
        t.col().align(Align::Stretch);
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                t.stack().part("live_history_rule");
                t.end();
            }
            self.history_row(t, row, &format!("{name}.row.{i}"));
        }
        t.end();
    }

    fn history_row(&self, t: &mut Tree, row: &HistoryRow, name: &str) {
        t.row()
            .part("live_history_row")
            .align(Align::Start)
            .justify(Justify::SpaceBetween)
            .named(name);
        t.col().flex(1.0).align(Align::Stretch);
        let what = format!("{name}.what");
        match &row.what {
            RowWhat::Text(text) => {
                t.text("live_history_text", text).named(&what);
            }
            RowWhat::PastStream(url) => {
                let id = self.wallet.links.add(Target::Url(url.clone()));
                t.rich(
                    "live_history_text",
                    &[Run {
                        text: "Past Stream",
                        part: Some("prose_link"),
                        id: Some(id),
                    }],
                )
                .named(&what);
            }
            RowWhat::Zap { from, comment } => {
                let shown = self
                    .wallet
                    .names
                    .get(from)
                    .cloned()
                    .unwrap_or_else(|| short_key(from));
                let id = self.wallet.links.add(Target::Profile(from.clone()));
                t.rich(
                    "live_history_text",
                    &[
                        Run {
                            text: "Zap from ",
                            part: None,
                            id: None,
                        },
                        Run {
                            text: &shown,
                            part: Some("prose_link"),
                            id: Some(id),
                        },
                    ],
                )
                .named(&what);
                if !comment.is_empty() {
                    t.text("live_history_text", &format!("\u{201c}{comment}\u{201d}"));
                }
            }
        }
        t.text(
            "live_history_time",
            &crate::browse::time_ago(row.created, unix_now()),
        );
        t.end();
        t.text(
            if row.credit {
                "live_history_credit"
            } else {
                "live_history_debit"
            },
            &row.signed_amount(),
        )
        .named(&format!("{name}.amount"));
        t.end();
    }

    pub(crate) fn wallet_dialog(&self, t: &mut Tree, modal: Modal) {
        let rows = self.wallet.all.as_deref();
        let (width_dp, tallest_dp) = match modal {
            Modal::Topup => (dialog::CONFIRM_WIDTH_DP, TOPUP_TALLEST_DP),
            Modal::Withdraw => (dialog::CONFIRM_WIDTH_DP, WITHDRAW_TALLEST_DP),
            _ => (
                dialog::WIDTH_DP,
                TITLE_TALLEST_DP + rows.map_or(0, <[_]>::len) as f32 * ROW_TALLEST_DP,
            ),
        };
        let shell = dialog::Modal {
            id: modal_dialog(),
            kind: match modal {
                Modal::Topup => Kind::Closable(modal_close()),
                _ => Kind::Titled(modal_close()),
            },
            scroll: modal_scroll(),
            panel: "dialog_panel",
            sheet: "dialog_sheet",
            width_dp,
            tallest_dp,
        };
        dialog::modal(t, shell, |t| {
            let (title, icon) = match modal {
                Modal::Topup => (format!("Zap {PROVIDER_NAME}"), Some("zap-filled")),
                Modal::Withdraw => ("Withdraw funds".to_string(), None),
                _ => ("Transactions".to_string(), None),
            };
            dialog::title(t, "dialog_title_text", &title, icon);
            match modal {
                Modal::Topup => self.topup_body(t),
                Modal::Withdraw => self.withdraw_body(t),
                _ => self.history_list(t, rows, "dialog"),
            }
            self.notice_line(t);
        });
    }

    fn topup_body(&self, t: &mut Tree) {
        let sheet = &self.wallet.topup;
        match &sheet.state {
            ZapState::Choose | ZapState::Failed(_) => {
                sheet.amounts(t);
                pay_button(t, "Zap!", true);
                if let ZapState::Failed(e) = &sheet.state {
                    t.text("dialog_warning", e).named("dialog.error");
                }
            }
            ZapState::Working(s) => {
                t.busy();
                t.text("dialog_note", s);
            }
            ZapState::Invoice { bolt11, sats } => {
                if crate::zap::invoice_matches(bolt11, *sats) == Some(false) {
                    t.text(
                        "dialog_warning",
                        &format!(
                            "Warning: Invoice is not for the requested amount ({}). Double-check before paying.",
                            crate::chat::format_sats(*sats)
                        ),
                    );
                }
                invoice_view(t, bolt11, self.copied == Some(zap_copy()));
            }
            ZapState::Done(s) => {
                t.text("dialog_note", s);
            }
        }
    }

    fn withdraw_body(&self, t: &mut Tree) {
        let w = &self.wallet;
        let input = |t: &mut Tree, label: &str, id: Id, hint: &str, keyboard, name: &str| {
            t.col().part("dialog_group").align(Align::Stretch);
            t.text("dialog_label_muted", label);
            t.col()
                .part("dialog_number")
                .align(Align::Stretch)
                .named(name);
            t.field(id, hint)
                .part("dialog_number_field")
                .surface_none()
                .keyboard(keyboard);
            t.end();
            t.end();
        };
        input(
            t,
            "Destination",
            withdraw_to(),
            "LNURL or invoice",
            KeyboardHint::Url,
            "dialog.input.0",
        );
        if w.takes_amount() {
            input(
                t,
                "Amount",
                withdraw_amount(),
                "",
                KeyboardHint::Number,
                "dialog.input.1",
            );
        }
        pay_button(
            t,
            "Withdraw",
            w.destination.chars().count() >= WITHDRAW_MIN_CHARS && !w.withdrawing,
        );
        if !w.error.is_empty() {
            t.text("dialog_warning", &w.error).named("dialog.error");
        }
    }
}
