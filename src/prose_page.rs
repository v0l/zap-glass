use glass_bench::core::flow::Justify;
use glass_bench::widgets::{Align, Id, Run, Tree};
use serde::Deserialize;

use crate::home::SM_DP;
use crate::screen::{View, list};

#[derive(Deserialize)]
pub struct Doc {
    pub page: String,
    #[serde(default)]
    pub layout: Option<String>,
    pub block: Vec<Block>,
}

#[derive(Deserialize)]
pub struct Block {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub runs: Vec<RunText>,
    #[serde(default)]
    pub gap: f32,
}

#[derive(Deserialize)]
pub struct RunText {
    pub text: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub link: Option<String>,
}

const PAGES: [(&str, &str); 5] = [
    ("tos", include_str!("../assets/pages/tos.toml")),
    ("privacy", include_str!("../assets/pages/privacy.toml")),
    (
        "privacy-youtube",
        include_str!("../assets/pages/privacy-youtube.toml"),
    ),
    (
        "delete-account",
        include_str!("../assets/pages/delete-account.toml"),
    ),
    ("faq", include_str!("../assets/pages/faq.toml")),
];

pub fn doc(name: &str) -> Option<Doc> {
    let (_, src) = PAGES.iter().find(|(key, _)| *key == name)?;
    toml::from_str(src).ok()
}

fn is_item(block: &Block) -> bool {
    matches!(block.kind.as_str(), "bullet" | "ordered")
}

fn runs_of(block: &Block) -> Vec<(String, Option<&'static str>, Option<Id>)> {
    if !block.runs.is_empty() {
        return block
            .runs
            .iter()
            .map(|r| {
                let part = if r.link.is_some() {
                    Some("prose_link")
                } else if r.bold {
                    Some("prose_bold")
                } else {
                    None
                };
                (r.text.clone(), part, None)
            })
            .collect();
    }
    block
        .text
        .clone()
        .map(|t| (t, None, None))
        .into_iter()
        .collect()
}

fn named(kind: &str, index: usize, total: usize) -> String {
    if total > 1 {
        format!("{kind}.{index}")
    } else {
        kind.to_string()
    }
}

struct Counts {
    h1: usize,
    h2: usize,
    h3: usize,
    h1s: usize,
    h2s: usize,
    h3s: usize,
    p: usize,
    item: usize,
    link: usize,
}

impl Counts {
    fn of(doc: &Doc) -> Counts {
        let count = |kind: &str| doc.block.iter().filter(|b| b.kind == kind).count();
        Counts {
            h1: 0,
            h2: 0,
            h3: 0,
            h1s: count("h1"),
            h2s: count("h2"),
            h3s: count("h3"),
            p: 0,
            item: 0,
            link: 0,
        }
    }
}

pub fn build(t: &mut Tree, view: &View, doc: &Doc) {
    let small = view.size_dp.0 < SM_DP;
    let mut counts = Counts::of(doc);
    t.scroll(list()).part("page_scroll").expand();
    let md = doc.layout.as_deref() == Some("md");
    if md {
        t.stack();
    } else {
        t.row().justify(Justify::Center);
    }
    let mut body = t.col();
    body = body.part(match (md, small) {
        (true, _) => "prose_md",
        (false, true) => "prose_small",
        (false, false) => "prose",
    });
    body = if md {
        body.align(Align::Stretch)
            .align_self(Align::Center, Align::Start)
    } else {
        body.flex(1.0).align(Align::Stretch)
    };
    body.named("body");
    let mut i = 0;
    while i < doc.block.len() {
        let block = &doc.block[i];
        if is_item(block) {
            let gap = block.gap;
            t.col()
                .part("prose_list")
                .align(Align::Stretch)
                .gaps(0.0, gap);
            while i < doc.block.len() && is_item(&doc.block[i]) {
                item(t, &doc.block[i], &mut counts);
                i += 1;
            }
            t.end();
            continue;
        }
        match block.kind.as_str() {
            "h1" => {
                let name = named("h1", counts.h1, counts.h1s);
                counts.h1 += 1;
                t.text("prose_h1", block.text.as_deref().unwrap_or_default())
                    .named(&name);
            }
            "h2" => {
                let name = named("h2", counts.h2, counts.h2s);
                counts.h2 += 1;
                t.text("prose_h2", block.text.as_deref().unwrap_or_default())
                    .named(&name);
            }
            "h3" => {
                let name = named("h3", counts.h3, counts.h3s);
                counts.h3 += 1;
                t.text("prose_h3", block.text.as_deref().unwrap_or_default())
                    .named(&name);
            }
            "p" => {
                let name = format!("p.{}", counts.p);
                counts.p += 1;
                let runs = runs_of(block);
                rich(t, "prose_p", &name, &runs, &mut counts, false);
            }
            _ => {}
        }
        i += 1;
    }
    t.end();
    t.end();
    t.end();
}

fn item(t: &mut Tree, block: &Block, counts: &mut Counts) {
    let name = format!("item.{}", counts.item);
    counts.item += 1;
    let runs = runs_of(block);
    t.row().part("prose_item_row");
    t.stack()
        .part("prose_marker")
        .align_self(Align::Start, Align::Start);
    t.stack().part("prose_bullet").named("marker");
    t.end();
    t.end();
    rich(t, "prose_item", &name, &runs, counts, true);
    t.end();
}

fn rich(
    t: &mut Tree,
    part: &str,
    name: &str,
    runs: &[(String, Option<&'static str>, Option<Id>)],
    counts: &mut Counts,
    grow: bool,
) {
    if runs.len() == 1 && runs[0].1.is_none() {
        let node = t.text(part, &runs[0].0);
        let node = if grow { node.flex(1.0) } else { node };
        node.named(name);
        return;
    }
    let mut prepared: Vec<(String, Option<&'static str>, Option<Id>)> = Vec::new();
    for (text, part, _) in runs {
        let id = match *part {
            Some("prose_link") => {
                let n = counts.link;
                counts.link += 1;
                Some(Id::new("prose-link").index(n as u32))
            }
            _ => None,
        };
        prepared.push((text.clone(), *part, id));
    }
    let refs: Vec<Run<'_>> = prepared
        .iter()
        .map(|(text, part, id)| Run {
            text,
            part: *part,
            id: *id,
        })
        .collect();
    let node = t.rich(part, &refs);
    let node = if grow { node.flex(1.0) } else { node };
    node.named(name);
}
