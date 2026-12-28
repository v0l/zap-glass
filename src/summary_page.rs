use glass_bench::core::flow::Justify;
use glass_bench::ui::ChartData;
use glass_bench::widgets::{Align, Id, Tree};

use crate::chat::{ChatLog, picture_of};
use crate::chat_screen::ChatScreen;
use crate::model::{Status, Stream};
use crate::screen::{View, grouped, list, not_found};

const TOP_ROWS: usize = 5;
const MINUTE_SECS: u64 = 60;
const HOUR_SECS: u64 = 60 * MINUTE_SECS;
const DAY_SECS: u64 = 24 * HOUR_SECS;
const BUCKET_SECS: u64 = 10 * MINUTE_SECS;
const BESIDE_MIN_DP: f32 = 1024.0;

pub fn chart() -> Id {
    Id::new("summary-chart")
}

pub fn span(s: &Stream, now: u64) -> (u64, u64) {
    let from = if s.starts > 0 { s.starts } else { s.created_at };
    let to = if s.status == Status::Live {
        now
    } else {
        s.created_at
    };
    (from, to.max(from))
}

pub fn duration(secs: u64) -> String {
    let days = secs / DAY_SECS;
    let hours = secs % DAY_SECS / HOUR_SECS;
    let minutes = secs % HOUR_SECS / MINUTE_SECS;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn activity(log: &ChatLog, (from, to): (u64, u64)) -> Vec<f32> {
    let width = if to - from > DAY_SECS {
        DAY_SECS
    } else {
        BUCKET_SECS
    };
    let slots: Vec<u64> = log
        .messages()
        .map(|m| m.created_at)
        .chain(log.zaps().map(|z| z.created_at))
        .filter(|at| *at >= from && *at < to)
        .map(|at| at / width)
        .collect();
    let (Some(first), Some(last)) = (slots.iter().min(), slots.iter().max()) else {
        return Vec::new();
    };
    let mut counts = vec![0.0; (last - first + 1) as usize];
    for slot in &slots {
        counts[(slot - first) as usize] += 1.0;
    }
    counts
}

pub fn build(t: &mut Tree, view: &View, id: &str, chat: Option<&ChatScreen>) {
    let Some(s) = view.streams.iter().find(|s| s.id == id) else {
        if view.loading {
            t.label("Loading stream").dim();
        } else {
            not_found(t, view);
        }
        return;
    };
    let empty = ChatLog::default();
    let log = chat.map_or(&empty, |c| &c.log);
    t.scroll(list()).part("page_scroll").expand();
    t.col().part("summary_page").align(Align::Stretch);
    head(t, s);
    stats(t, s, log, view.now);
    let counts = activity(log, span(s, view.now));
    if !counts.is_empty() {
        t.chart("summary_chart", chart(), &ChartData::new(&counts, &[]))
            .named("chart");
    }
    panels(t, view, log);
    t.end();
    t.end();
}

fn head(t: &mut Tree, s: &Stream) {
    t.col().part("summary_head").align(Align::Stretch);
    t.text("summary_title", s.display_title()).named("title");
    if !s.summary.is_empty() {
        t.text("summary_text", &s.summary).named("text");
    }
    t.end();
}

fn stats(t: &mut Tree, s: &Stream, log: &ChatLog, now: u64) {
    let (from, to) = span(s, now);
    let zapped: u64 = log.zaps().map(|z| z.sats()).sum();
    let mut shown = Vec::new();
    if to > from {
        shown.push(("Duration", "summary_value", duration(to - from)));
    }
    shown.push(("Zapped", "summary_zapped", grouped(zapped)));
    let messages = grouped(log.messages().count() as u64);
    shown.push(("Chat messages", "summary_value", messages));
    t.wrap().part("summary_stats").named("stats");
    for (i, (label, part, value)) in shown.iter().enumerate() {
        t.col().align(Align::Stretch);
        t.text("summary_label", label)
            .named(&format!("stats.label.{i}"));
        t.text(part, value).named(&format!("stats.value.{i}"));
        t.end();
    }
    t.end();
}

enum Amount {
    Messages(u64),
    Sats(u64),
}

struct Row {
    who: Option<String>,
    amount: Amount,
}

fn panels(t: &mut Tree, view: &View, log: &ChatLog) {
    let chatters = log.top_chatters().into_iter().map(|(who, n)| Row {
        who: Some(who),
        amount: Amount::Messages(n),
    });
    let zappers = log.top_zappers().into_iter().map(|(who, sats)| Row {
        who,
        amount: Amount::Sats(sats),
    });
    let lists: Vec<(&str, Vec<Row>)> = [
        ("Top chatters", chatters.take(TOP_ROWS).collect::<Vec<_>>()),
        ("Top zappers", zappers.take(TOP_ROWS).collect()),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .collect();
    let columns = if view.size_dp.0 >= BESIDE_MIN_DP {
        2
    } else {
        1
    };
    t.grid(columns).part("summary_panels");
    for (i, (title, rows)) in lists.iter().enumerate() {
        panel(t, log, &format!("panel.{i}"), title, rows);
    }
    t.end();
}

fn panel(t: &mut Tree, log: &ChatLog, name: &str, title: &str, rows: &[Row]) {
    t.col()
        .part("summary_panel")
        .align(Align::Stretch)
        .named(name);
    t.row()
        .part("summary_panel_title")
        .align(Align::Center)
        .named(&format!("{name}.title"));
    t.text("summary_panel_heading", title)
        .named(&format!("{name}.title.text"));
    t.end();
    for (i, row) in rows.iter().enumerate() {
        let part = if i + 1 == rows.len() {
            "summary_row"
        } else {
            "summary_row_ruled"
        };
        let line = t
            .row()
            .part(part)
            .align(Align::Center)
            .justify(Justify::SpaceBetween);
        let first = i == 0;
        if first {
            line.named(&format!("{name}.row"));
        }
        person(t, log, row.who.as_deref(), first.then_some(name));
        let value = t.row();
        if first {
            value.named(&format!("{name}.value"));
        }
        match row.amount {
            Amount::Messages(n) => t.text("summary_count", &format!("{} messages", grouped(n))),
            Amount::Sats(n) => t.text(
                "summary_sats",
                &format!("{} sats", crate::chat::format_sats(n)),
            ),
        };
        t.end();
        t.end();
    }
    t.end();
}

fn person(t: &mut Tree, log: &ChatLog, who: Option<&str>, name: Option<&str>) {
    t.row().part("summary_who").align(Align::Center);
    let source = who.map(|w| picture_of(log.person(w), w));
    let face = t.picture("summary_face", source.as_deref());
    if let Some(name) = name {
        face.named(&format!("{name}.picture"));
    }
    let shown = who.map_or_else(|| "Anon".to_string(), |w| log.display_name(w));
    let label = t.text("summary_name", &shown).shrinks();
    if let Some(name) = name {
        label.named(&format!("{name}.name"));
    }
    t.end();
}
