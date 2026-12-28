use glass_bench::widgets::{Align, Id, Piece, Run, Tree};

use crate::browse::{Video, age, compact_sats};
use crate::chat::{picture_of, segments};
use crate::chat_screen::{ChatScreen, body};
use crate::model::RawEvent;
use crate::screen::{Page, Thumb, View};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Zap,
    Like,
    Repost,
}

pub const ACTS: [Act; 3] = [Act::Zap, Act::Like, Act::Repost];
const BLANK_COUNT_DP: f32 = 3.2;

pub fn act(i: usize, act: Act) -> Id {
    let name = match act {
        Act::Zap => "comment-zap",
        Act::Like => "comment-like",
        Act::Repost => "comment-repost",
    };
    Id::new(name).index(i as u32)
}

fn author(i: usize) -> Id {
    Id::new("comment-author").index(i as u32)
}

pub fn of<'a>(view: &'a View, video: &Video) -> Vec<&'a RawEvent> {
    view.social.talk.comments(&video.names())
}

pub fn prose(
    t: &mut Tree,
    view: &View,
    part: &str,
    text: &str,
    emoji: &[(String, String)],
    after: &[Piece<'_>],
) {
    let segs = segments(text, emoji);
    let named = |key: &str| view.social.name(key);
    let names = crate::chat_screen::mentions(&segs, &named);
    let mut pieces = body(&segs, &names, |_, url| Piece::Picture {
        part: "chat_emoji",
        source: Some(url),
        id: None,
    });
    pieces.extend_from_slice(after);
    if pieces.is_empty() {
        pieces.push(Piece::Text(Run {
            text: "\u{a0}",
            part: None,
            id: None,
        }));
    }
    t.inline(part, &pieces);
}

fn custom_emoji(e: &RawEvent) -> Vec<(String, String)> {
    e.tags
        .iter()
        .filter(|t| t.len() > 2 && t[0] == "emoji" && crate::chat::safe_image_url(&t[2]))
        .map(|t| (t[1].clone(), t[2].clone()))
        .collect()
}

fn row(t: &mut Tree, view: &View, kit: &str, i: usize, e: &RawEvent, thumbs: &mut Vec<Thumb>) {
    let name = format!("comment.{i}");
    let part = |of: &str| format!("{kit}_{of}");
    let person = view.social.people.get(&e.pubkey);
    t.row()
        .part(&part("row"))
        .align(Align::Center)
        .named(&name);
    t.picture(&part("picture"), Some(&picture_of(person, &e.pubkey)))
        .id(author(i))
        .focusable()
        .named(&format!("{name}.picture"));
    thumbs.push(Thumb::link(author(i), Page::Profile(e.pubkey.clone())));
    t.col()
        .part(&part("body"))
        .flex(1.0)
        .align(Align::Stretch);
    t.row().part(&part("head")).align(Align::Center);
    t.text(&part("name"), &view.social.name(&e.pubkey))
        .shrinks()
        .named(&format!("{name}.name"));
    t.text(&part("age"), &age(e.created_at, view.now))
        .named(&format!("{name}.age"));
    t.end();
    t.col().align(Align::Stretch).named(&format!("{name}.text"));
    prose(t, view, &part("text"), &e.content, &custom_emoji(e), &[]);
    t.end();
    acts(t, view, i, e, &name);
    t.end();
    t.end();
}

fn acts(t: &mut Tree, view: &View, i: usize, e: &RawEvent, name: &str) {
    let echo = view.social.talk.echo(&[&e.id]);
    let mine = |who: &std::collections::BTreeSet<String>| {
        view.social.viewer.as_ref().is_some_and(|v| who.contains(v))
    };
    t.row().part("comment_acts").align(Align::Center);
    for (k, what) in ACTS.into_iter().enumerate() {
        let (icon, tone, n) = match what {
            Act::Zap if mine(&echo.zappers) => ("zap-filled", "comment_zapped", echo.sats()),
            Act::Zap => ("zap", "comment_icon", echo.sats()),
            Act::Like if mine(&echo.likes) => {
                ("heart-solid", "comment_liked", echo.likes.len() as u64)
            }
            Act::Like => ("heart", "comment_icon", echo.likes.len() as u64),
            Act::Repost => ("repost", "comment_icon", echo.reposts.len() as u64),
        };
        let shown = compact_sats(n);
        t.row()
            .part("comment_act")
            .id(act(i, what))
            .focusable()
            .align(Align::Center)
            .named(&format!("{name}.action.{k}"));
        t.svg(tone, icon);
        t.text("comment_count", if n > 0 { &shown } else { "" })
            .min_w(BLANK_COUNT_DP);
        t.end();
    }
    t.end();
}

pub fn list(t: &mut Tree, view: &View, kit: &str, video: &Video, thumbs: &mut Vec<Thumb>) {
    t.col().part(&format!("{kit}_list")).align(Align::Stretch);
    for (i, e) in of(view, video).into_iter().enumerate() {
        row(t, view, kit, i, e, thumbs);
    }
    t.end();
}

pub fn input(t: &mut Tree, chat: Option<&ChatScreen>, placeholder: &str) {
    match chat {
        Some(c) => c.input(t, placeholder, "comments"),
        None => ChatScreen::default().input(t, placeholder, "comments"),
    }
}
