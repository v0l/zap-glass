use std::path::Path;
use std::sync::Arc;

use glass_bench::{Gpu, Renderer};
use zap_glass::app::{App, Canned, scale_for};
use zap_glass::images::{ImageStore, file_name};
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID, ThumbSource};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";
const W: u32 = 412;
const H: u32 = 900;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn app(page: Page) -> App {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    App::with_view(
        zap_glass::theme::app_look(),
        scale_for(W as f32, H as f32, 1.0),
        page,
        streams_from(&events),
        now,
    )
}

fn settle(app: &mut App, r: &mut Renderer) -> Vec<u8> {
    for _ in 0..24 {
        app.drive(&[], 1.0 / 60.0, r);
        let p = app.paint(W as f32, H as f32, Some(r));
        r.render(&p).unwrap();
    }
    r.read_rgba().unwrap().2
}

fn cache_pictures(app: &App, dir: &Path) {
    assert!(!app.thumbs.is_empty());
    for t in &app.thumbs {
        let url = match &t.source {
            ThumbSource::Stream(url) | ThumbSource::ImageCard { url, .. } => url.as_ref(),
            ThumbSource::Avatar { url, .. } => url.as_ref(),
            _ => None,
        };
        if let Some(url) = url {
            image::RgbaImage::from_pixel(64, 36, image::Rgba([200, 30, 30, 255]))
                .save_with_format(dir.join(file_name(url)), image::ImageFormat::Png)
                .unwrap();
        }
    }
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count()
}

#[test]
fn pictures_stay_after_the_renderer_is_replaced() {
    if !Path::new(SOFTWARE_ICD).exists() {
        return;
    }
    let cache = tempfile::tempdir().unwrap();
    let mut r = renderer();
    let mut app = app(Page::Home);
    let blank = settle(&mut app, &mut r);
    cache_pictures(&app, cache.path());
    app.images = Some(ImageStore::new(cache.path(), &r));
    let before = settle(&mut app, &mut r);
    assert!(changed(&blank, &before) > 10_000);

    drop(r);
    let mut r = renderer();
    let after = settle(&mut app, &mut r);
    assert_eq!(changed(&before, &after), 0);
}

#[test]
fn a_still_video_stays_after_the_renderer_is_replaced() {
    if !Path::new(SOFTWARE_ICD).exists() {
        return;
    }
    let mut r = renderer();
    let mut app = app(Page::Stream(SAMPLE_STREAM_ID.to_string()));
    settle(&mut app, &mut r);
    app.show_canned(Canned::gradient(320, 180));
    let before = settle(&mut app, &mut r);

    drop(r);
    let mut r = renderer();
    let after = settle(&mut app, &mut r);
    assert_eq!(changed(&before, &after), 0);
}
