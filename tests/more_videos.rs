use zap_glass::browse::Video;
use zap_glass::screen::{Page, View};
use zap_glass::video_page::others;

fn video(key: &str, host: &str, at: u64) -> Video {
    Video {
        id: format!("id-{key}"),
        key: key.into(),
        kind: 21,
        summary: String::new(),
        published_at: at,
        sources: Vec::new(),
        host: host.into(),
        title: key.into(),
        image: None,
        short: false,
        duration: None,
        created_at: at,
        tags: Vec::new(),
        content_warning: false,
    }
}

fn picked(videos: Vec<Video>, follows: &[&str]) -> Vec<String> {
    let mut view = View::new(Page::Videos, Vec::new(), 1000);
    view.social.follows = follows.iter().map(|f| f.to_string()).collect();
    let current = videos[0].clone();
    view.social.videos = videos;
    others(&view, &current)
        .iter()
        .map(|v| v.key.clone())
        .collect()
}

#[test]
fn more_videos_mixes_the_channel_then_follows_then_others() {
    let mut short = video("short", "other", 999);
    short.short = true;
    let mut addressed = video("addressed", "other", 5);
    addressed.kind = 34235;
    let mut videos = vec![video("current", "host", 500)];
    videos.extend((1..=5).map(|i| video(&format!("same{i}"), "host", 100 + i)));
    videos.extend([
        video("friend", "friend", 10),
        video("new", "other", 400),
        video("new", "other", 400),
        video("current", "host", 500),
        addressed,
        short,
    ]);
    assert_eq!(
        picked(videos, &["friend", "host"]),
        [
            "same5",
            "same4",
            "same3",
            "friend",
            "new",
            "addressed",
            "same2",
            "same1"
        ]
    );
}

#[test]
fn the_same_channel_fills_what_nobody_else_can() {
    let mut videos = vec![video("current", "host", 500)];
    videos.extend((1..=20).map(|i| video(&format!("same{i}"), "host", 100 + i)));
    assert_eq!(picked(videos.clone(), &[]).len(), 10);
    videos.push(video("new", "other", 1));
    let got = picked(videos, &[]);
    assert_eq!((got.len(), got[3].as_str()), (10, "new"));
}

#[test]
fn a_long_follow_list_still_leaves_room_for_others() {
    let mut videos = vec![video("current", "host", 500)];
    videos.extend((1..=20).map(|i| video(&format!("friend{i}"), "friend", 100 + i)));
    videos.extend((1..=5).map(|i| video(&format!("new{i}"), "other", i)));
    let got = picked(videos.clone(), &["friend"]);
    assert_eq!(got.len(), 10);
    assert_eq!(got[7..], ["new5", "new4", "new3"]);
    videos.truncate(21);
    assert_eq!(picked(videos, &["friend"]).len(), 10);
}
