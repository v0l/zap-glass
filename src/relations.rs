use std::collections::BTreeSet;

use glasswork::core::flow::Justify;
use glasswork::widgets::{Align, Id, Responses, Tree};

use crate::dialog::{self, Kind, Modal};
use crate::lists::{FOLLOWS, Held, ListChange, ListResult, MUTES};

const CONFIRM_TALLEST_DP: f32 = 200.0;

pub fn follow() -> Id {
    Id::new("profile-follow")
}

pub fn mute() -> Id {
    Id::new("profile-mute")
}

pub fn list_dialog() -> Id {
    Id::new("list-change")
}

pub fn list_close() -> Id {
    Id::new("list-change-close")
}

pub fn list_create() -> Id {
    Id::new("list-change-create")
}

fn scroll() -> Id {
    Id::new("list-change-scroll")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    Failed,
    NoList(ListChange),
}

impl Problem {
    pub fn text(&self) -> &'static str {
        match self {
            Problem::Failed => "Your list could not be updated, so nothing was changed.",
            Problem::NoList(c) if c.kind == FOLLOWS => {
                "No follow list found on your relays. Create a new one with just this follow?"
            }
            Problem::NoList(_) => {
                "No list found on your relays. Create a new one with just this entry?"
            }
        }
    }
}

#[derive(Debug)]
pub enum Reply {
    Read {
        viewer: String,
        held: Held,
    },
    Changed {
        viewer: String,
        change: ListChange,
        result: Result<ListResult, String>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct MyLists {
    viewer: Option<String>,
    pub follows: Option<BTreeSet<String>>,
    pub mutes: BTreeSet<String>,
    pub busy: BTreeSet<u16>,
    changed: BTreeSet<u16>,
    pub problem: Option<Problem>,
}

impl MyLists {
    pub fn adopt(&mut self, viewer: Option<&str>) -> bool {
        if self.viewer.as_deref() == viewer {
            return false;
        }
        *self = MyLists {
            viewer: viewer.map(str::to_string),
            ..MyLists::default()
        };
        viewer.is_some()
    }

    pub fn following(&self, who: &str, loaded: &BTreeSet<String>) -> bool {
        self.follows.as_ref().unwrap_or(loaded).contains(who)
    }

    pub fn clicked(
        &mut self,
        r: &Responses,
        who: &str,
        loaded: &BTreeSet<String>,
    ) -> Option<ListChange> {
        if r.clicked(list_close()) || r.cancelled(list_dialog()) {
            self.problem = None;
        }
        let change = if r.clicked(list_create()) {
            match self.problem.take() {
                Some(Problem::NoList(c)) => Some(ListChange {
                    create_if_missing: true,
                    ..c
                }),
                _ => None,
            }
        } else if r.clicked(follow()) {
            Some(ListChange {
                kind: FOLLOWS,
                target: who.to_string(),
                present: !self.following(who, loaded),
                create_if_missing: false,
                fallback: self
                    .follows
                    .as_ref()
                    .unwrap_or(loaded)
                    .iter()
                    .cloned()
                    .collect(),
            })
        } else if r.clicked(mute()) {
            Some(self.mute_change(who))
        } else {
            None
        }?;
        self.start(change)
    }

    pub fn toggle_mute(&mut self, who: &str) -> Option<ListChange> {
        let change = self.mute_change(who);
        self.start(change)
    }

    fn mute_change(&self, who: &str) -> ListChange {
        ListChange {
            kind: MUTES,
            target: who.to_string(),
            present: !self.mutes.contains(who),
            create_if_missing: false,
            fallback: Vec::new(),
        }
    }

    fn start(&mut self, change: ListChange) -> Option<ListChange> {
        if !self.busy.insert(change.kind) {
            return None;
        }
        self.problem = None;
        Some(change)
    }

    pub fn take(&mut self, reply: Reply) {
        match reply {
            Reply::Read { viewer, held } if self.viewer.as_ref() == Some(&viewer) => {
                if held.follows.is_some() && !self.changed.contains(&FOLLOWS) {
                    self.follows = held.follows;
                }
                if let Some(mutes) = held.mutes
                    && !self.changed.contains(&MUTES)
                {
                    self.mutes = mutes;
                }
            }
            Reply::Changed {
                viewer,
                change,
                result,
            } if self.viewer.as_ref() == Some(&viewer) => {
                self.busy.remove(&change.kind);
                match result {
                    Ok(ListResult::Published { entries, .. }) => {
                        self.changed.insert(change.kind);
                        if change.kind == FOLLOWS {
                            self.follows = Some(entries);
                        } else {
                            self.mutes = entries;
                        }
                    }
                    Ok(ListResult::NoList) if change.present => {
                        self.problem = Some(Problem::NoList(change));
                    }
                    Ok(_) => self.problem = Some(Problem::Failed),
                    Err(cause) => {
                        tracing::error!(kind = change.kind, "list change: {cause}");
                        self.problem = Some(Problem::Failed);
                    }
                }
            }
            _ => {}
        }
    }
}

fn button(
    t: &mut Tree,
    part: &str,
    id: Id,
    name: &str,
    icon: Option<&str>,
    label: &str,
    busy: bool,
) {
    t.row()
        .part(part)
        .id(id)
        .focusable()
        .disabled(busy)
        .align(Align::Center)
        .align_self(Align::Start, Align::Center)
        .named(name);
    if let Some(icon) = icon {
        t.svg("profile_action_icon", icon);
    }
    t.text(&format!("{part}_text"), label)
        .named(&format!("{name}.text"));
    t.end();
}

pub fn buttons(t: &mut Tree, lists: &MyLists, who: &str, loaded: &BTreeSet<String>, small: bool) {
    let size = if small { "_small" } else { "" };
    let part = format!("profile_action{size}");
    let following = lists.following(who, loaded);
    button(
        t,
        &part,
        follow(),
        "follow",
        (!following).then_some("plus"),
        if following { "Unfollow" } else { "Follow" },
        lists.busy.contains(&FOLLOWS),
    );
    button(
        t,
        &part,
        mute(),
        "mute",
        None,
        if lists.mutes.contains(who) {
            "Unmute"
        } else {
            "Mute"
        },
        lists.busy.contains(&MUTES),
    );
}

pub fn dialog(t: &mut Tree, lists: &MyLists) {
    let Some(problem) = &lists.problem else {
        return;
    };
    let frame = Modal {
        id: list_dialog(),
        kind: Kind::Confirm,
        scroll: scroll(),
        panel: "dialog_confirm_panel",
        sheet: "dialog_confirm_sheet",
        width_dp: dialog::CONFIRM_WIDTH_DP,
        tallest_dp: CONFIRM_TALLEST_DP,
    };
    let creates = matches!(problem, Problem::NoList(_));
    dialog::modal(t, frame, |t| {
        t.col().part("list_body").align(Align::Stretch);
        t.text("list_text", problem.text()).named("dialog.text");
        t.row().part("list_buttons").justify(Justify::End);
        let close = if creates { "Cancel" } else { "Close" };
        button(
            t,
            "list_action",
            list_close(),
            "dialog.close",
            None,
            close,
            false,
        );
        if creates {
            button(
                t,
                "list_create",
                list_create(),
                "dialog.create",
                None,
                "Create list",
                false,
            );
        }
        t.end();
        t.end();
    });
}
