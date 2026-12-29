mod common;

use common::need_file;

use std::sync::Arc;

use glass_bench::widgets::Id;
use glass_bench::{Gpu, Renderer};
use zap_glass::app::{App, scale_for};
use zap_glass::images::{ImageStore, file_name};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID, header_profile, video_avatar};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";
const W: u32 = 412;
const H: u32 = 900;
const MARK: [u8; 3] = [255, 0, 255];
const ROBOTS: &str = "https://nostr-rs-api.v0l.io/avatar/robots/";

fn events() -> Vec<RawEvent> {
    let mut all: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let videos: Vec<RawEvent> = serde_json::from_str(include_str!("fixtures/videos.json")).unwrap();
    all.extend(videos);
    all.into_iter().filter(|e| e.kind != 0).collect()
}

fn robots(cache: &std::path::Path, events: &[RawEvent]) {
    let mark = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 255, 255]));
    let keys = events.iter().flat_map(|e| {
        std::iter::once(e.pubkey.clone()).chain(
            e.tags
                .iter()
                .filter(|t| t.len() > 1 && t[0] == "p")
                .map(|t| t[1].clone()),
        )
    });
    for k in keys.chain([viewer()]) {
        mark.save_with_format(
            cache.join(file_name(&format!("{ROBOTS}{k}.webp"))),
            image::ImageFormat::Png,
        )
        .unwrap();
    }
}

fn viewer() -> String {
    "7".repeat(63) + "e"
}

struct Shot {
    app: App,
    pixels: Vec<u8>,
}

impl Shot {
    fn marked_at(&self, id: Id) -> bool {
        let r = self.app.ui.responses.get(id).rect;
        let (x, y) = ((r.x + r.w / 2.0) as u32, (r.y + r.h / 2.0) as u32);
        let i = ((y * W + x) * 4) as usize;
        r.w > 0.0 && self.pixels[i..i + 3] == MARK
    }

    fn marked(&self) -> usize {
        self.pixels.chunks(4).filter(|p| p[..3] == MARK).count()
    }
}

fn shot(page: Page, signed_in: bool) -> Shot {
    need_file(SOFTWARE_ICD, "a software Vulkan driver");
    let cache = tempfile::tempdir().unwrap();
    let events = events();
    robots(cache.path(), &events);
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(W as f32, H as f32, 1.0),
        page,
        streams_from(&events),
        now,
    );
    app.view.social = zap_glass::browse::Social::from_events(&events, now, None);
    app.view.social.follows = app
        .view
        .social
        .videos
        .iter()
        .map(|v| v.host.clone())
        .collect();
    if signed_in {
        app.account.session = Some(zap_glass::account_screen::SessionView {
            method: "local".to_string(),
            npub: viewer(),
        });
    }
    app.images = Some(ImageStore::new(cache.path(), &r));
    for _ in 0..24 {
        app.drive(&[], 1.0 / 60.0, &mut r);
        let p = app.paint(W as f32, H as f32, Some(&mut r));
        r.render(&p).unwrap();
    }
    let pixels = r.read_rgba().unwrap().2;
    Shot { app, pixels }
}

#[test]
fn a_video_host_without_a_picture_gets_the_robot() {
    assert!(shot(Page::Videos, false).marked_at(video_avatar(0)));
}

#[test]
fn a_signed_in_account_without_a_picture_gets_its_robot_in_the_header() {
    assert!(shot(Page::Videos, true).marked_at(header_profile()));
}

#[test]
fn people_without_a_picture_get_the_robot_on_every_page() {
    let host = streams_from(&events())[0].host.clone();
    for page in [
        Page::Stream(SAMPLE_STREAM_ID.to_string()),
        Page::Profile(host),
        Page::Videos,
    ] {
        let name = format!("{page:?}");
        assert!(shot(page, false).marked() > 100, "{name}");
    }
}
