use glass_bench::Theme;
use glass_bench::core::flow::Justify;
use glass_bench::ui::{ChartAxisStyle, ChartData, ChartSeries, ChartTipStyle};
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
const CHART_AXIS_TEXT: f32 = 16.0;
const CHART_LABEL_HEIGHT: f32 = 24.0;
const CHART_Y_WIDTH: f32 = 32.0;
const CHART_X_HEIGHT: f32 = 30.0;
const CHART_TICK: f32 = 6.0;
const CHART_TICK_TEXT_GAP: f32 = 2.0;
const CHART_LINE: f32 = 1.0;
const CHART_BAR_GAP: f32 = 0.2;
const CHART_TICKS: usize = 5;
const TIP_TEXT: f32 = 14.0;
const TIP_RADIUS: f32 = 12.0;
const TIP_LINE: f32 = 20.0;
const TIP_PAD: (f32, f32) = (17.0, 9.0);
const TIP_GAP: f32 = 4.0;
const TIP_OFFSET: f32 = 10.0;
const TIP_CURSOR_ALPHA: f32 = 0.06;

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

#[derive(Debug, Default, PartialEq)]
pub struct Activity {
    pub slots: Vec<u64>,
    pub messages: Vec<f32>,
    pub zaps: Vec<f32>,
}

pub fn activity(log: &ChatLog, (from, to): (u64, u64)) -> Activity {
    let width = if to - from > DAY_SECS {
        DAY_SECS
    } else {
        BUCKET_SECS
    };
    let inside = move |at: &u64| *at >= from && *at < to;
    let messages = || log.messages().map(|m| m.created_at).filter(inside);
    let zaps = || log.zaps().map(|z| z.created_at).filter(inside);
    let all = || messages().chain(zaps()).map(|at| at / width);
    let (Some(first), Some(last)) = (all().min(), all().max()) else {
        return Activity::default();
    };
    let count = |times: &mut dyn Iterator<Item = u64>| {
        let mut counts = vec![0.0; (last - first + 1) as usize];
        for at in times {
            counts[(at / width - first) as usize] += 1.0;
        }
        counts
    };
    Activity {
        slots: (first..=last).map(|slot| slot * width).collect(),
        messages: count(&mut messages()),
        zaps: count(&mut zaps()),
    }
}

fn slot_label(secs: u64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%-m/%-d/%y, %-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

fn chart_part(t: &mut Tree, theme: &Theme, log: &ChatLog, span: (u64, u64)) {
    if log.messages().next().is_none() && log.zaps().next().is_none() {
        return;
    }
    let color = |name: &str| theme.color(name).unwrap_or(theme.accent);
    let counts = activity(log, span);
    let labels: Vec<String> = counts.slots.iter().map(|at| slot_label(*at)).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let series = [
        ChartSeries {
            name: "Messages",
            values: &counts.messages,
            color: color("chart_messages"),
        },
        ChartSeries {
            name: "Zaps",
            values: &counts.zaps,
            color: color("chart_zaps"),
        },
    ];
    let data = ChartData::stacked(&series, &labels)
        .with_axis(ChartAxisStyle {
            line: color("layer_4"),
            base: color("layer_3"),
            text_size: CHART_AXIS_TEXT,
            label_h: CHART_LABEL_HEIGHT,
            width: CHART_Y_WIDTH,
            footer: CHART_X_HEIGHT,
            tick_len: CHART_TICK,
            text_gap: CHART_TICK_TEXT_GAP,
            line_w: CHART_LINE,
            bar_gap_ratio: CHART_BAR_GAP,
            ticks: CHART_TICKS,
        })
        .with_tip(ChartTipStyle {
            fill: color("layer_2"),
            border: color("layer_3"),
            text: color("text"),
            cursor: color("white").alpha(TIP_CURSOR_ALPHA),
            text_size: TIP_TEXT,
            line_h: TIP_LINE,
            radius: TIP_RADIUS,
            pad: TIP_PAD,
            gap: TIP_GAP,
            offset: TIP_OFFSET,
        });
    t.chart("summary_chart", chart(), &data).named("chart");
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
    body(t, view, s, log);
    t.end();
}

pub fn body(t: &mut Tree, view: &View, s: &Stream, log: &ChatLog) {
    t.col().part("summary_page").align(Align::Stretch);
    head(t, s);
    stats(t, s, log, view.now);
    chart_part(t, &view.theme, log, span(s, view.now));
    panels(t, view, log);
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
    t.row().part("summary_who").align(Align::Center).shrinks();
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
