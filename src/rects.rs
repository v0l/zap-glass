use std::collections::BTreeMap;

use glass_bench::Color;
use glass_bench::render::TextEngine;
use glass_bench::widgets::{Kind, Ui};
use serde::Serialize;

use crate::app::{App, StillView, scale_for};
use crate::artwork::load_fonts;
use crate::browse::Social;
use crate::model::{RawEvent, streams_from};
use crate::screen::Page;
use crate::theme::app_look;

const SETTLE_FRAMES: usize = 4;
const WEB_NAMES: [(&str, &str); 7] = [
    ("bar", "header"),
    ("stats", "zaps"),
    ("unit", "sats"),
    ("value", "sats"),
    ("left", "status"),
    ("right", "zapped"),
    ("by", "host"),
];

#[derive(Clone, Default, Serialize)]
#[serde(default)]
pub struct Reported {
    pub rect: [f32; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
}

fn web_name(name: &str, page: &Page) -> String {
    let word = |w: &str| {
        let known = WEB_NAMES
            .iter()
            .filter(|n| matches!(page, Page::Home) || matches!(n.0, "left" | "right" | "by"))
            .find(|n| n.0 == w);
        known.map_or(w, |n| n.1).to_string()
    };
    let name = name.split('.').map(word).collect::<Vec<_>>().join(".");
    let name = match (page, name.strip_prefix("tabs.")) {
        (Page::Profile(_), Some(tab)) => format!("tabs.item.{tab}"),
        _ => name,
    };
    name.replace("hero.flag", "hero.live")
        .replace("hero.action", "hero.watch")
}

fn hex(c: Color) -> String {
    let v = |x: f32| (x * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", v(c.r), v(c.g), v(c.b))
}

fn collect(ui: &Ui, into: &mut BTreeMap<String, Reported>, page: &Page) {
    for shown in ui.named_parts() {
        let r = shown.node.rect;
        let mut out = Reported {
            rect: [r.x, r.y, r.w, r.h],
            radius: shown.style.radius,
            bg: shown.style.fill.map(hex),
            ..Reported::default()
        };
        match shown.node.kind {
            Kind::Label => {
                out.text = Some(ui.tree.node_text(shown.node).replace('\u{a0}', " "));
                out.color = Some(hex(shown.ink));
                if let Some(text) = shown.text {
                    out.family = text.family.or(Some(crate::artwork::BODY));
                    out.size = Some(text.size);
                    out.weight = Some(text.weight);
                }
            }
            Kind::Svg => out.color = Some(hex(shown.ink)),
            _ => {}
        }
        if matches!(page, Page::Upload) && shown.name == "dialog.close" {
            into.insert("dialog.action.0".to_string(), out.clone());
        }
        into.insert(web_name(shown.name, page), out);
    }
}

pub fn rects_from(
    events: &[RawEvent],
    now: u64,
    size: (f32, f32),
    page: Page,
    viewer: Option<&str>,
    view: Option<StillView>,
) -> BTreeMap<String, Reported> {
    let mut text = TextEngine::new(false);
    load_fonts(&mut text);
    let scale = scale_for(size.0, size.1, 1.0);
    let home = matches!(page, Page::Home);
    let mut app = App::with_view(app_look(), scale, page.clone(), streams_from(events), now);
    app.set_social(Social::from_events(events, now, viewer));
    app.seed_chat(events, viewer.is_some());
    if let Page::LiveIntro(step) = page {
        app.show(StillView::Live(step));
    }
    if let Some(view) = view {
        app.show(view);
    }
    app.sign_in_still(viewer);
    app.ui.inspect = true;
    let mut out = BTreeMap::new();
    let opens: &[Option<bool>] = if home {
        &[Some(false), Some(true)]
    } else {
        &[None]
    };
    for open in opens {
        if let Some(open) = *open {
            app.shell.flyout = open;
        }
        for _ in 0..SETTLE_FRAMES {
            app.frame(&[], 1.0 / 60.0, &mut text);
        }
        collect(&app.ui, &mut out, &page);
    }
    out
}
