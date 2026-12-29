use glasswork::core::flow::Justify;
use glasswork::widgets::parted::Run;

use crate::dashboard_editor::Mode;
use glasswork::widgets::{Align, Id, Query, Responses, Space, Tree};

use crate::account_screen::{CopyField, copy_field, end_panel, panel};
use crate::dashboard_live::{Around, end_stream, open_raid};
use crate::dashboard_settings::{Outside, Tab, start_time};
use crate::dialog::{self, Frame, Kind};
use crate::home::{self, SM_DP, compact_buttons};
use crate::live_screen::*;
use crate::model::Status;
use crate::screen::grouped;

pub(crate) const TWO_COLUMN_DP: f32 = 1280.0;
pub(crate) const SIDE_COLUMN_DP: f32 = 400.0;
const CONFIRM_TALLEST_DP: f32 = 240.0;
const RAID_TALLEST_DP: f32 = 520.0;
const PROVIDER_NAME: &str = "zap.stream";
const OBS_URL: &str = "https://obsproject.com/";
const SECRET_DOT: &str = "\u{2022}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Info,
    Settings,
    Topup,
    Raid,
    Withdraw,
    Transactions,
}

pub fn stream_choice(i: usize) -> Id {
    Id::new("live-stream").index(i as u32)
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
pub(crate) fn site_check(t: &mut Tree, on: bool) {
    t.row()
        .part(if on { "live_check_on" } else { "live_check" })
        .align(Align::Center)
        .justify(Justify::Center);
    if on {
        t.svg("live_check_icon", "check");
    }
    t.end();
}
pub(crate) fn modal_scroll() -> Id {
    Id::new("live-modal-scroll")
}

impl LiveScreen {
    pub fn asks_for_terms(&self) -> bool {
        self.signed_in
            && self.step == Step::Dashboard
            && self.account.as_ref().is_some_and(|a| !a.tos_accepted)
    }

    pub fn covered(&self) -> bool {
        self.modal.is_some() || self.asks_for_terms()
    }

    pub(crate) fn apply_dashboard(&mut self, r: &Responses, q: &Query) {
        self.apply_editor(r, q);
        if r.clicked(edit_info()) {
            let mode = match &self.current {
                Some(c) if c.manual => Mode::Manual(Box::new(c.event.clone())),
                _ => Mode::Provider,
            };
            self.open_editor(mode);
        }
        if r.clicked(open_settings()) {
            self.open_settings_tab(Tab::Restream);
        }
        if r.clicked(modal_close()) || r.cancelled(modal_dialog()) {
            self.close_modal();
        }
        if r.clicked(own_host()) {
            self.open_editor(Mode::New);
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
        self.stream_choices(t);
        if self.status == Status::Live && self.current.is_some() {
            self.live_view(t, a, around);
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
            let column = if two {
                SIDE_COLUMN_DP
            } else {
                around.view.size_dp.0 - home::side_width(around.view)
            };
            self.wallet_panel(t, a, column);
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

    fn stream_choices(&self, t: &mut Tree) {
        if self.live_streams.len() < 2 {
            return;
        }
        let shown = self.current.as_ref().map(|c| &c.coordinate);
        t.grid(1).gaps(8.0, 8.0).named("live.streams");
        for (i, c) in self.live_streams.iter().enumerate() {
            let on = shown == Some(&c.coordinate);
            t.col()
                .part(if on {
                    "live_quality_on"
                } else {
                    "live_quality"
                })
                .id(stream_choice(i))
                .focusable()
                .selected(on)
                .named(&format!("live.streams.{i}"));
            let title = match c.stream.title.as_str() {
                "" => "Untitled stream",
                title => title,
            };
            t.text("live_quality_name", title);
            let started = i64::try_from(c.stream.starts)
                .ok()
                .filter(|s| *s > 0)
                .and_then(start_time)
                .map_or_else(|| "No start time".to_string(), |at| format!("Started {at}"));
            t.text("live_quality_rate", &started);
            t.end();
        }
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
        let compact = compact_buttons(t.width);
        let part = if compact {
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
            let part = if compact {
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

    pub(crate) fn dashboard_dialogs(&self, t: &mut Tree, outside: Outside<'_>) {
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
        let settings_title = self.settings_title();
        let (title, tallest_dp) = match modal {
            Modal::Info => return self.editor_dialog(t),
            Modal::Settings => (
                settings_title.as_str(),
                self.settings_tallest_dp(t.width < SM_DP, outside.view.social.providers.len()),
            ),
            Modal::Topup | Modal::Withdraw | Modal::Transactions => {
                return self.wallet_dialog(t, modal);
            }
            Modal::Raid => ("Start Raid", RAID_TALLEST_DP),
        };
        let frame = Frame {
            id: modal_dialog(),
            kind: Kind::Titled(modal_close()),
            scroll: modal_scroll(),
            title,
            title_part: "dialog_title_text",
            icon: None,
            tallest_dp,
        };
        dialog::dialog(t, frame, |t| {
            t.col().gap(Space::Sm).align(Align::Stretch);
            match modal {
                Modal::Settings => self.settings_body(t, a, outside),
                Modal::Raid => self.raid_form(t, outside.view),
                Modal::Info | Modal::Topup | Modal::Withdraw | Modal::Transactions => {}
            }
            self.notice_line(t);
            t.end();
        });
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
            site_check(t, self.tos_checked);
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

pub(crate) fn one_decimal(v: f64) -> String {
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
