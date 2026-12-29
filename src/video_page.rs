use std::collections::BTreeSet;

use glasswork::core::flow::Justify;
use glasswork::widgets::{Align, Id, Piece, Run, Tree};

use crate::browse::Video;
use crate::chat_screen::ChatScreen;
use crate::comments;
use crate::home::{has_side, side_width};
use crate::screen::{Page, Thumb, View};
use crate::stream_page::{
    self, Stage, Timeline, VIDEO_ASPECT, Watch, about, can_pay, pill, summary_head,
};

const PAGE_DP: f32 = 1600.0;
const PAD_DP: f32 = 16.0;
const GAP_DP: f32 = 8.0;
const ASIDE_DP: f32 = 450.0;
const TALLEST_DVH: f32 = 0.8;
const UNKNOWN_ASPECT: f32 = 10.0 / 16.0;
const WIDE_INFO_DVW: f32 = 0.4;
const MORE: usize = 10;
const SAME_CHANNEL: usize = 3;
const KEPT_FOR_OTHERS: usize = 3;

pub fn scroll() -> Id {
    Id::new("clip-scroll")
}

pub fn owner() -> Id {
    Id::new("clip-owner")
}

pub fn more(i: usize) -> Id {
    Id::new("clip-more").index(i as u32)
}

pub fn height(width: f32, window: f32, video: &Video) -> f32 {
    let aspect = video.aspect().unwrap_or(UNKNOWN_ASPECT);
    (width / aspect.min(VIDEO_ASPECT)).min(window * TALLEST_DVH)
}

pub fn others<'a>(view: &'a View, video: &Video) -> Vec<&'a Video> {
    let mut pool = view.videos(false);
    pool.sort_by_key(|v| std::cmp::Reverse(v.published_at));
    let mut seen = BTreeSet::from([video.key.as_str()]);
    pool.retain(|v| seen.insert(v.key.as_str()));
    let (mut found, rest): (Vec<&Video>, Vec<&Video>) =
        pool.into_iter().partition(|v| v.host == video.host);
    let (mut followed, mut others): (Vec<&Video>, Vec<&Video>) = rest
        .into_iter()
        .partition(|v| view.social.follows.contains(&v.host));
    let spare = found.split_off(found.len().min(SAME_CHANNEL));
    let room = MORE - found.len();
    followed.truncate(room - others.len().min(KEPT_FOR_OTHERS));
    others.truncate(room - followed.len());
    found.extend(followed);
    found.extend(others);
    let left = MORE - found.len();
    found.extend(spare.into_iter().take(left));
    found
}

pub fn build(
    t: &mut Tree,
    view: &View,
    video: &Video,
    watch: Option<&Watch>,
    chat: Option<&ChatScreen>,
    thumbs: &mut Vec<Thumb>,
) {
    let default = Watch::new(&video.key);
    let w = watch.unwrap_or(&default);
    let desk = has_side(view.size_dp.0);
    let stage = |height| Stage {
        height,
        rounded: false,
        title: None,
        poster: video.image.as_deref(),
        timeline: Timeline::Clip { sizes: desk },
    };
    if w.theatre {
        t.col().expand().align(Align::Stretch);
        stream_page::player(t, &stage(None), w);
        t.end();
        return;
    }
    let room = view.size_dp.0 - side_width(view);
    let tall = |width| height(width, view.size_dp.1, video);
    t.scroll(scroll()).part("page_scroll").expand();
    if !desk {
        t.col().align(Align::Stretch);
        stream_page::player(t, &stage(Some(tall(room))), w);
        info(t, view, video, w, chat, thumbs, None);
        aside(t, view, video, None, thumbs);
        t.end();
    } else if w.wide {
        t.col().part("clip_page").align(Align::Stretch);
        stream_page::player(t, &stage(Some(tall(room - PAD_DP * 2.0))), w);
        t.row().align(Align::Start);
        t.row().flex(1.0).justify(Justify::Center);
        let width = view.size_dp.0 * WIDE_INFO_DVW;
        info(t, view, video, w, chat, thumbs, Some(width));
        t.end();
        aside(t, view, video, Some(ASIDE_DP), thumbs);
        t.end();
        t.end();
    } else {
        let page = room.min(PAGE_DP);
        let main = page - PAD_DP * 2.0 - GAP_DP - ASIDE_DP;
        t.row().justify(Justify::Center);
        t.row().part("clip_page").w(page).align(Align::Start);
        t.col().w(main).align(Align::Stretch);
        stream_page::player(t, &stage(Some(tall(main))), w);
        info(t, view, video, w, chat, thumbs, Some(main));
        t.end();
        aside(t, view, video, Some(ASIDE_DP), thumbs);
        t.end();
        t.end();
    }
    t.end();
}

fn info(
    t: &mut Tree,
    view: &View,
    video: &Video,
    w: &Watch,
    chat: Option<&ChatScreen>,
    thumbs: &mut Vec<Thumb>,
    width: Option<f32>,
) {
    let part = if width.is_some() {
        "clip_info"
    } else {
        "clip_info_small"
    };
    let col = t.col().part(part).align(Align::Stretch);
    if let Some(width) = width {
        col.w(width);
    }
    t.text("clip_title", &video.title).named("title");
    people(t, view, video, thumbs);
    summary(t, view, video, w.summary_open);
    t.text("clip_heading", "Comments").named("comments.title");
    comments::input(t, chat, "Message");
    if let Some(note) = chat.map(|c| &c.notice).filter(|n| !n.is_empty()) {
        t.text("notice", note);
    }
    comments::list(t, view, "comment", video, thumbs);
    t.end();
}

fn people(t: &mut Tree, view: &View, video: &Video, thumbs: &mut Vec<Thumb>) {
    let small = !has_side(view.size_dp.0);
    let sized = |part: &str| {
        if small {
            format!("{part}_small")
        } else {
            part.to_string()
        }
    };
    let person = view.social.people.get(&video.host);
    t.row().part("clip_people").align(Align::Center);
    t.row().part("clip_owner").flex(1.0).align(Align::Center);
    t.row()
        .part("clip_host")
        .id(owner())
        .focusable()
        .align(Align::Center)
        .shrinks()
        .named("host");
    thumbs.push(Thumb::link(owner(), Page::Profile(video.host.clone())));
    let picture = crate::chat::picture_of(person, &video.host);
    t.picture("clip_host_picture", Some(&picture))
        .named("host.picture");
    t.text("clip_host_name", &view.social.name(&video.host))
        .shrinks()
        .named("host.name");
    t.end();
    if view.signed_in {
        let (icon, label) = if view.social.follows.contains(&video.host) {
            ("", "Unfollow")
        } else {
            ("plus", "Follow")
        };
        let part = sized("clip_share");
        pill(t, &part, stream_page::follow(), "follow", icon, label);
    }
    t.end();
    let part = sized("clip_share");
    pill(t, &part, stream_page::share(), "action.0", "share", "Share");
    if can_pay(view, &video.host) {
        let part = sized("clip_zap");
        pill(
            t,
            &part,
            stream_page::zap(),
            "action.1",
            "zap-filled",
            "Zap",
        );
    }
    t.end();
}

fn summary(t: &mut Tree, view: &View, video: &Video, open: bool) {
    let full = video.summary.as_str();
    if full.is_empty() {
        return;
    }
    let head = summary_head(full);
    let cut = head.len() < full.len();
    let shown = if open { full } else { head };
    let more = [Piece::Text(Run {
        text: if open { " Hide" } else { " ...more" },
        part: Some("clip_more"),
        id: Some(about()),
    })];
    t.col().align(Align::Stretch).named("summary");
    let lines: Vec<&str> = shown.split('\n').collect();
    for (i, line) in lines.iter().enumerate() {
        let after: &[Piece] = if cut && i + 1 == lines.len() {
            &more
        } else {
            &[]
        };
        if cut && !open {
            let mut pieces = vec![Piece::Text(Run {
                text: line,
                part: None,
                id: None,
            })];
            pieces.extend_from_slice(after);
            t.inline("clip_summary", &pieces);
        } else {
            comments::prose(t, view, "clip_summary", line, &[], after);
        }
    }
    t.end();
}

fn aside(t: &mut Tree, view: &View, video: &Video, width: Option<f32>, thumbs: &mut Vec<Thumb>) {
    let col = t.col().part("clip_aside").align(Align::Stretch);
    if let Some(width) = width {
        col.w(width);
    }
    t.text("clip_heading", "More Videos").named("more.title");
    for (i, v) in others(view, video).into_iter().enumerate() {
        let name = format!("more.{i}");
        t.row()
            .part("clip_card")
            .id(more(i))
            .focusable()
            .align(Align::Start)
            .named(&name);
        thumbs.push(Thumb::link(more(i), Page::watching(v)));
        t.stack()
            .part("clip_card_media")
            .named(&format!("{name}.thumb"));
        let picture =
            crate::home::tile_picture(view, v.image.as_deref(), v.content_warning, more(i));
        match picture.as_deref() {
            Some(image) => t.picture("video_picture", Some(image)),
            None => t
                .svg("clip_card_logo", "logo")
                .align_self(Align::Center, Align::Stretch),
        };
        t.end();
        t.col()
            .part("clip_card_words")
            .shrinks()
            .align(Align::Stretch);
        t.text("card_title", &v.title)
            .named(&format!("{name}.title"));
        t.text("card_by", &view.social.name(&v.host))
            .named(&format!("{name}.host"));
        if v.host == video.host {
            t.text("card_by", "Same channel")
                .named(&format!("{name}.same"));
        }
        t.end();
        t.end();
    }
    t.end();
}

pub fn loading(t: &mut Tree) {
    t.col()
        .expand()
        .align(Align::Center)
        .justify(Justify::Center);
    t.busy();
    t.end();
}
