use glass_bench::core::flow::Justify;
use glass_bench::core::text_focus::KeyboardHint;
use glass_bench::widgets::parted::Run;
use glass_bench::widgets::{Align, Id, Responses, Role, Space, Tree};

use crate::account_screen::{CopyField, copy_field, end_panel, panel, panel_with};
use crate::dashboard_live::{Around, end_stream, open_raid};
use crate::dialog::{self, Frame, Kind};
use crate::home::SM_DP;
use crate::live_screen::*;
use crate::model::Status;
use crate::screen::{View, grouped};

pub(crate) const TWO_COLUMN_DP: f32 = 1280.0;
pub(crate) const SIDE_COLUMN_DP: f32 = 400.0;
const CONFIRM_TALLEST_DP: f32 = 240.0;
const INFO_TALLEST_DP: f32 = 720.0;
const SETTINGS_TALLEST_DP: f32 = 520.0;
const TOPUP_TALLEST_DP: f32 = 520.0;
const RAID_TALLEST_DP: f32 = 520.0;
const PROVIDER_NAME: &str = "zap.stream";
const OBS_URL: &str = "https://obsproject.com/";
const WEB_DASHBOARD_URL: &str = "https://zap.stream/dashboard";
const SECRET_DOT: &str = "\u{2022}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Info,
    Settings,
    Topup,
    Raid,
}

pub fn edit_info() -> Id {
    Id::new("live-edit-info")
}
pub fn open_settings() -> Id {
    Id::new("live-open-settings")
}
pub fn open_topup() -> Id {
    Id::new("live-open-topup")
}
pub fn see_all() -> Id {
    Id::new("live-see-all")
}
pub fn own_host() -> Id {
    Id::new("live-own-host")
}
pub fn obs_link() -> Id {
    Id::new("live-obs-link")
}
pub fn tos_dialog() -> Id {
    Id::new("live-tos")
}
pub fn tos_check() -> Id {
    Id::new("live-tos-check")
}
pub fn tos_terms() -> Id {
    Id::new("live-tos-terms")
}
pub fn tos_decline() -> Id {
    Id::new("live-tos-decline")
}
pub fn modal_dialog() -> Id {
    Id::new("live-modal")
}
pub fn modal_close() -> Id {
    Id::new("live-modal-close")
}
fn modal_scroll() -> Id {
    Id::new("live-modal-scroll")
}

impl LiveScreen {
    pub fn asks_for_terms(&self) -> bool {
        self.signed_in
            && self.step == Step::Dashboard
            && self.account.as_ref().is_some_and(|a| !a.tos_accepted)
    }

    pub fn covered(&self) -> bool {
        self.confirm_key || self.modal.is_some() || self.asks_for_terms()
    }

    pub(crate) fn apply_dashboard(&mut self, r: &Responses) {
        if r.clicked(edit_info()) {
            self.modal = Some(Modal::Info);
            self.queue_fill();
        }
        if r.clicked(open_settings()) {
            self.modal = Some(Modal::Settings);
        }
        if r.clicked(open_topup()) {
            self.modal = Some(Modal::Topup);
        }
        if r.clicked(modal_close()) || r.cancelled(modal_dialog()) {
            if self.modal == Some(Modal::Topup) {
                self.topup_qr = None;
                self.intents.push(LiveIntent::Refresh);
            }
            self.modal = None;
        }
        if r.clicked(see_all()) || r.clicked(own_host()) {
            self.open_link = Some(WEB_DASHBOARD_URL.to_string());
        }
        if r.clicked(obs_link()) {
            self.open_link = Some(OBS_URL.to_string());
        }
        if r.clicked(tos_check()) {
            self.tos_checked = !self.tos_checked;
        }
        if r.clicked(tos_terms()) {
            self.open_link = self.account.as_ref().map(|a| a.tos_link.clone());
        }
        if r.clicked(tos_decline()) || r.cancelled(tos_dialog()) {
            self.leave = true;
        }
        if r.clicked(new_key()) {
            self.modal = None;
        }
    }

    pub(crate) fn dashboard(&self, t: &mut Tree, around: &Around) {
        let Some(a) = &self.account else {
            return;
        };
        let small = t.width < SM_DP;
        let two = t.width >= TWO_COLUMN_DP;
        let fills = self.fills_window(t.width);
        let page = t
            .col()
            .part(if small {
                "live_page_small"
            } else {
                "live_page"
            })
            .align(Align::Stretch);
        if fills {
            page.expand();
        }
        self.header(t, small);
        if self.status == Status::Live && self.current.is_some() {
            self.live_view(t, a, around, small);
            self.notice_line(t);
            t.end();
            return;
        }
        if two {
            t.row().part("live_columns").align(Align::Start);
            t.col()
                .part("live_column")
                .w(SIDE_COLUMN_DP)
                .align(Align::Stretch);
        } else {
            t.col().part("live_column").align(Align::Stretch);
        }
        let manual = self.current.as_ref().is_some_and(|c| c.manual);
        if self.status == Status::Planned && manual {
            self.player_card(t, around);
        }
        if !matches!(self.status, Status::Live | Status::Planned) {
            self.go_live_panel(t, a);
        }
        if !manual {
            self.wallet_panel(t, a, small);
        }
        if two {
            t.end();
            t.col().part("live_column").flex(1.0).align(Align::Stretch);
        }
        self.stream_panel(t, around);
        t.end();
        if two {
            t.end();
        }
        self.notice_line(t);
        t.end();
    }

    fn header(&self, t: &mut Tree, small: bool) {
        if small {
            t.col().part("live_header_small");
        } else {
            t.row()
                .part("live_header")
                .align(Align::End)
                .justify(Justify::SpaceBetween);
        }
        let current = self
            .current
            .as_ref()
            .filter(|_| matches!(self.status, Status::Live | Status::Planned));
        t.col()
            .part("live_heading")
            .align(Align::Stretch)
            .align_self(Align::Start, Align::Inherit);
        t.row()
            .part("live_status_row")
            .align(Align::Center)
            .named("status");
        t.stack().part(match self.status {
            Status::Live => "live_dot_on",
            Status::Planned => "live_dot_planned",
            _ => "live_dot",
        });
        t.end();
        let (part, label) = match self.status {
            Status::Live => ("live_status_on", "You're live"),
            Status::Planned => ("live_status_on", "Planned"),
            _ => ("live_status", "Offline"),
        };
        t.text(part, label).named("status.label");
        t.end();
        let size = (t.width * 0.026).clamp(24.0, 34.0);
        let title = current
            .map(|c| c.stream.title.as_str())
            .filter(|title| !title.is_empty())
            .unwrap_or("Creator dashboard");
        t.text("settings_title", title)
            .text_size(size)
            .named("title");
        t.end();
        t.wrap().part("live_actions").align(Align::Center);
        let part = if small {
            "settings_copy_button_small"
        } else {
            "settings_copy_button"
        };
        if current.is_some() {
            action(t, part, open_raid(), "header.raid", None, "Raid");
        }
        action(
            t,
            part,
            edit_info(),
            "header.button.0",
            None,
            "Edit stream info",
        );
        let manual = self.current.as_ref().is_some_and(|c| c.manual);
        if !manual {
            action(
                t,
                part,
                open_settings(),
                "header.button.1",
                Some("settings"),
                "Settings",
            );
        }
        if manual && current.is_some() {
            let part = if small {
                "live_warning_small"
            } else {
                "live_warning"
            };
            action(t, part, end_stream(), "header.end", None, "End stream");
        }
        t.end();
        t.end();
    }

    fn go_live_panel(&self, t: &mut Tree, a: &AccountView) {
        panel(t, 0, "Go live");
        t.rich(
            "live_text",
            &[
                run(
                    "Paste the server URL and stream key into your streaming software, then start streaming. We recommend ",
                    None,
                    None,
                ),
                run("OBS", Some("prose_link"), Some(obs_link())),
                run(".", None, None),
            ],
        )
        .named("panel.0.text");
        let mut label = 0;
        if a.endpoints.len() > 1 {
            self.quality(t, a);
            label = a.endpoints.len() + 1;
        }
        if let Some(e) = self.current_key() {
            t.col().part("live_fields").align(Align::Stretch);
            let hidden = SECRET_DOT.repeat(e.key.chars().count());
            for (i, (name, value, id)) in [
                ("Server URL", e.url.as_str(), copy_url()),
                ("Stream key", hidden.as_str(), copy_key()),
            ]
            .into_iter()
            .enumerate()
            {
                t.col().part("settings_field_group").align(Align::Stretch);
                t.text("settings_panel_label", name)
                    .named(&format!("panel.0.label.{}", label + i));
                copy_field(
                    t,
                    &CopyField {
                        part: "settings_copy_text",
                        value,
                        show_end: false,
                        id,
                        done: self.copied == Some(id),
                        name: &format!("panel.0.input.{i}"),
                    },
                );
                t.end();
            }
            t.end();
        } else {
            t.text(
                "settings_panel_hint",
                "This server offers no stream endpoints",
            );
        }
        t.col().part("live_foot");
        action(
            t,
            "live_link_large",
            own_host(),
            "panel.0.button",
            None,
            "I have my own stream host",
        );
        t.end();
        end_panel(t);
    }

    fn quality(&self, t: &mut Tree, a: &AccountView) {
        t.col().align(Align::Stretch);
        t.row()
            .part("live_legend")
            .align_self(Align::Start, Align::Inherit)
            .named("panel.0.label.0");
        t.text("settings_panel_label", "Quality")
            .named("panel.0.label.0.text");
        t.end();
        t.grid(2).gaps(8.0, 8.0);
        for (i, e) in a.endpoints.iter().enumerate() {
            t.col()
                .part(if i == self.endpoint {
                    "live_quality_on"
                } else {
                    "live_quality"
                })
                .id(endpoint_chip(i))
                .focusable()
                .selected(i == self.endpoint);
            t.row().part("live_quality_head").align(Align::Center);
            t.text("live_quality_name", e.label());
            if let Some(top) = e.top_quality() {
                t.text("settings_panel_label", &top);
            }
            t.end();
            t.text(
                "live_quality_rate",
                &format!("{} sats/hour", one_decimal(e.sats_per_hour())),
            )
            .named(&format!("panel.0.label.{}", i + 1));
            t.end();
        }
        t.end();
        t.end();
    }

    pub(crate) fn wallet_panel(&self, t: &mut Tree, a: &AccountView, small: bool) {
        panel_with(t, 1, "Wallet", |t| {
            t.stack().flex(1.0);
            t.end();
            t.text("settings_panel_label", PROVIDER_NAME);
        });
        t.row().part("live_balance_row").align(Align::End);
        t.col().flex(1.0).align(Align::Stretch);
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
        let part = if small {
            "settings_copy_button_small"
        } else {
            "settings_copy_button"
        };
        action(t, part, open_topup(), "panel.1.button.0", None, "Topup");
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
            "panel.1.button.1",
            None,
            "See all",
        );
        t.end();
        if a.no_activity {
            t.text("settings_panel_label", "No balance changes yet.")
                .named("panel.1.text");
        }
        t.end();
        end_panel(t);
    }

    pub(crate) fn dashboard_dialogs(&self, t: &mut Tree, view: &View) {
        if !self.signed_in || self.step != Step::Dashboard {
            return;
        }
        let Some(a) = &self.account else {
            return;
        };
        if !a.tos_accepted {
            self.terms(t);
            return;
        }
        let Some(modal) = self.modal else {
            return;
        };
        let (title, tallest_dp) = match modal {
            Modal::Info => ("Edit Stream", INFO_TALLEST_DP),
            Modal::Settings => ("Settings", SETTINGS_TALLEST_DP),
            Modal::Topup => ("Topup", TOPUP_TALLEST_DP),
            Modal::Raid => ("Start Raid", RAID_TALLEST_DP),
        };
        let frame = Frame {
            id: modal_dialog(),
            kind: Kind::Closable(modal_close()),
            scroll: modal_scroll(),
            title,
            title_part: "dialog_title_text",
            icon: None,
            tallest_dp,
        };
        dialog::dialog(t, frame, |t| {
            t.col().gap(Space::Sm).align(Align::Stretch);
            match modal {
                Modal::Info => self.info_form(t),
                Modal::Settings => self.settings_form(t, a),
                Modal::Topup => self.topup_form(t),
                Modal::Raid => self.raid_form(t, view),
            }
            self.notice_line(t);
            t.end();
        });
    }

    fn info_form(&self, t: &mut Tree) {
        t.field(title_field(), "Stream title");
        t.field(summary_field(), "Description");
        t.field(image_field(), "Cover image URL")
            .keyboard(KeyboardHint::Url);
        t.field(tags_field(), "Tags, separated by commas");
        t.label("Category").role(Role::Hint);
        self.category_chips(t);
        t.field(goal_field(), "Goal event id");
        t.row().gap(Space::Sm).align(Align::Center);
        t.toggle(warning_toggle(), self.form.content_warning);
        t.label("Content warning").flex(1.0);
        t.end();
        t.button(save(), "Save");
    }

    fn settings_form(&self, t: &mut Tree, a: &AccountView) {
        t.label("Stream forwarding").role(Role::Title);
        self.forwards(t, a);
        t.label("Stream keys").role(Role::Title);
        if a.extra_keys > 0 {
            t.label(&format!("{} additional keys on this account", a.extra_keys))
                .role(Role::Caption)
                .wrap_lines(2);
        }
        t.button(new_key(), "Create another key");
    }

    fn topup_form(&self, t: &mut Tree) {
        t.field(topup_field(), "Top up in sats")
            .keyboard(KeyboardHint::Number);
        t.button(topup_go(), "Get invoice");
        if self.topup_qr.is_some() {
            t.label("Pay this Lightning invoice").role(Role::Hint);
            t.custom(topup_qr(), QR_SIDE_DP, QR_SIDE_DP);
        }
    }

    fn terms(&self, t: &mut Tree) {
        let frame = Frame {
            id: tos_dialog(),
            kind: Kind::Confirm,
            scroll: modal_scroll(),
            title: "Accept the terms of service to continue",
            title_part: "dialog_title_text",
            icon: None,
            tallest_dp: CONFIRM_TALLEST_DP,
        };
        let small = t.width < SM_DP;
        dialog::dialog(t, frame, |t| {
            t.col().part("live_tos_body").align(Align::Stretch);
            t.row()
                .part("live_tos_label")
                .align(Align::Stretch)
                .named("dialog.label");
            t.row()
                .part("live_tos_check")
                .id(tos_check())
                .focusable()
                .align(Align::Center)
                .selected(self.tos_checked)
                .named("dialog.input")
                .named("tos.check");
            t.row()
                .part(if self.tos_checked {
                    "live_check_on"
                } else {
                    "live_check"
                })
                .align(Align::Center)
                .justify(Justify::Center);
            if self.tos_checked {
                t.svg("live_check_icon", "check");
            }
            t.end();
            t.end();
            let provider = format!("I have read and agree with {PROVIDER_NAME}'s ");
            t.rich(
                "live_tos_text",
                &[
                    run(&provider, None, None),
                    run(
                        "terms\u{a0}and\u{a0}conditions",
                        Some("prose_link"),
                        Some(tos_terms()),
                    ),
                    run(".", None, None),
                ],
            )
            .flex(1.0)
            .named("dialog.text");
            t.end();
            t.row().part("live_tos_buttons").justify(Justify::End);
            let (decline, accept) = match (small, self.tos_checked) {
                (true, true) => ("settings_copy_button_small", "live_primary_small"),
                (true, false) => ("settings_copy_button_small", "live_primary_small_off"),
                (false, true) => ("settings_copy_button", "live_primary"),
                (false, false) => ("settings_copy_button", "live_primary_off"),
            };
            action(
                t,
                decline,
                tos_decline(),
                "dialog.decline",
                None,
                "No thanks",
            );
            t.row()
                .part(accept)
                .id(accept_tos())
                .focusable()
                .disabled(!self.tos_checked)
                .align(Align::Center)
                .named("dialog.accept");
            t.text(&format!("{accept}_text"), "Accept");
            t.end();
            t.end();
            t.end();
        });
    }
}

fn run<'a>(text: &'a str, part: Option<&'a str>, id: Option<Id>) -> Run<'a> {
    Run { text, part, id }
}

fn one_decimal(v: f64) -> String {
    let rounded = (v * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        grouped(rounded as u64)
    } else {
        format!("{rounded:.1}")
    }
}

pub(crate) fn action(
    t: &mut Tree,
    part: &str,
    id: Id,
    name: &str,
    icon: Option<&str>,
    label: &str,
) {
    t.row()
        .part(part)
        .id(id)
        .focusable()
        .align(Align::Center)
        .align_self(Align::Start, Align::Inherit)
        .named(name);
    if let Some(icon) = icon {
        t.svg("live_action_icon", icon);
    }
    t.text(&format!("{part}_text"), label)
        .named(&format!("{name}.text"));
    t.end();
}
