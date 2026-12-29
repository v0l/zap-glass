use glass_bench::core::flow::{Inset, Justify};
use glass_bench::widgets::{Align, Id, Tree};

use crate::home::SM_DP;

pub const WIDTH_DP: f32 = 600.0;
pub const OUTER_PAD_DP: f32 = 24.0;
const CLOSE_INSET_DP: f32 = 17.0;
const TITLED_CLOSE_TOP_DP: f32 = 21.0;
const TITLED_CLOSE_RIGHT_DP: f32 = 25.0;
const SHEET_FOOT_DP: f32 = 16.0;
const SHEET_MAX_SHARE: f32 = 0.92;
const PANEL_MAX_DP: f32 = 860.0;

pub const CONFIRM_WIDTH_DP: f32 = 440.0;

#[derive(Clone, Copy)]
pub enum Kind {
    Closable(Id),
    Titled(Id),
    Headed,
    Confirm,
}

pub struct Frame<'a> {
    pub id: Id,
    pub kind: Kind,
    pub scroll: Id,
    pub title: &'a str,
    pub title_part: &'a str,
    pub icon: Option<&'a str>,
    pub tallest_dp: f32,
}

pub struct Modal<'a> {
    pub id: Id,
    pub kind: Kind,
    pub scroll: Id,
    pub panel: &'a str,
    pub sheet: &'a str,
    pub width_dp: f32,
    pub tallest_dp: f32,
}

pub fn dialog(t: &mut Tree, frame: Frame<'_>, body: impl FnOnce(&mut Tree)) {
    let (width_dp, panel, sheet) = match frame.kind {
        Kind::Closable(_) | Kind::Titled(_) | Kind::Headed => {
            (WIDTH_DP, "dialog_panel", "dialog_sheet")
        }
        Kind::Confirm => (
            CONFIRM_WIDTH_DP,
            "dialog_confirm_panel",
            "dialog_confirm_sheet",
        ),
    };
    let shell = Modal {
        id: frame.id,
        kind: frame.kind,
        scroll: frame.scroll,
        panel,
        sheet,
        width_dp,
        tallest_dp: frame.tallest_dp,
    };
    modal(t, shell, |t| {
        title(t, frame.title_part, frame.title, frame.icon);
        body(t);
    });
}

pub fn title(t: &mut Tree, part: &str, text: &str, icon: Option<&str>) {
    t.row()
        .part("dialog_title")
        .align(Align::Center)
        .named("dialog.title");
    t.text(part, text).shrinks().named("dialog.title.text");
    if let Some(icon) = icon {
        t.svg("dialog_title_icon", icon);
    }
    t.end();
}

pub struct Checkbox<'a> {
    pub id: Id,
    pub on: bool,
    pub label: &'a str,
    pub row: &'a str,
    pub holder: Option<&'a str>,
    pub unchecked: &'a str,
    pub label_part: &'a str,
}

pub fn checkbox(t: &mut Tree, c: Checkbox<'_>) {
    t.row()
        .part(c.row)
        .align(if c.holder.is_some() {
            Align::Start
        } else {
            Align::Center
        })
        .id(c.id)
        .focusable();
    if let Some(holder) = c.holder {
        t.col().part(holder);
    }
    t.row()
        .part(if c.on {
            "widgets_check_on"
        } else {
            c.unchecked
        })
        .align(Align::Center)
        .justify(Justify::Center);
    if c.on {
        t.svg("widgets_check_icon", "check");
    }
    t.end();
    if c.holder.is_some() {
        t.end();
    }
    t.text(c.label_part, c.label).flex(1.0);
    t.end();
}

pub fn modal(t: &mut Tree, frame: Modal<'_>, body: impl FnOnce(&mut Tree)) {
    let sheet = t.width < SM_DP;
    let (width, panel) = if sheet {
        (t.width, frame.sheet)
    } else {
        (
            (t.width - OUTER_PAD_DP * 2.0).clamp(0.0, frame.width_dp),
            frame.panel,
        )
    };
    let room = if sheet {
        t.height * SHEET_MAX_SHARE
    } else {
        (t.height - 2.0 * OUTER_PAD_DP).clamp(0.0, PANEL_MAX_DP)
    };
    let scrolls = room < frame.tallest_dp;
    let y = if sheet { Align::End } else { Align::Center };
    let opened = t.dialog(frame.id);
    if let Kind::Closable(_) | Kind::Titled(_) | Kind::Headed = frame.kind {
        opened.dismissable();
    }
    let stack = t
        .stack()
        .w(width)
        .align_self(Align::Center, y)
        .align(Align::Stretch);
    if scrolls {
        stack.h(room);
        t.scroll(frame.scroll);
    }
    t.col().part(panel).align(Align::Stretch).named("dialog");
    body(t);
    t.end();
    if scrolls {
        t.end();
    }
    if sheet {
        t.stack()
            .part("dialog_sheet_foot")
            .h(SHEET_FOOT_DP)
            .inset(Inset {
                left: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                top: None,
            });
        t.end();
    }
    let close = match frame.kind {
        Kind::Closable(id) => Some((id, CLOSE_INSET_DP, CLOSE_INSET_DP)),
        Kind::Titled(id) => Some((id, TITLED_CLOSE_TOP_DP, TITLED_CLOSE_RIGHT_DP)),
        Kind::Headed | Kind::Confirm => None,
    };
    if let Some((close, top, right)) = close {
        t.row()
            .part("dialog_close")
            .id(close)
            .focusable()
            .align(Align::Center)
            .justify(Justify::Center)
            .inset(Inset {
                top: Some(top),
                right: Some(right),
                left: None,
                bottom: None,
            })
            .named("dialog.close");
        t.svg("dialog_close_icon", "x");
        t.end();
    }
    t.end();
    t.end();
}

pub fn button(t: &mut Tree, part: &str, id: Id, name: &str, label: &str, on: bool, fill: bool) {
    let row = t
        .row()
        .part(part)
        .id(id)
        .focusable()
        .align(Align::Center)
        .selected(on)
        .named(name);
    if fill {
        row.justify(Justify::Center);
    } else {
        row.align_self(Align::Start, Align::Start);
    }
    t.text(&format!("{part}_text"), label)
        .named(&format!("{name}.text"));
    t.end();
}
