use std::sync::Arc;

use glass_bench::{Gpu, Renderer};
use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use zap_glass::app::{App, StillView, scale_for};
use zap_glass::chat::{CHAT_KIND, ChatLog, PACK_KIND, Scope};
use zap_glass::chat_screen::{ChatScreen, avatar, composer, emoji_node, suggestion_image};
use zap_glass::images::ImageStore;
use zap_glass::model::{RawEvent, streams_from};
use zap_glass::screen::{Page, SAMPLE_STREAM_ID};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";
const ADA_PICTURE: &str = "https://emoji.example/ada.png";
const EMOJI_URL: &str = "https://emoji.example/soon.png";

fn png(path: &std::path::Path, w: u32, h: u32) {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
        if edge {
            image::Rgba([255, 255, 255, 255])
        } else {
            image::Rgba([40, 160, 220, 255])
        }
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    std::fs::write(path, bytes.into_inner()).unwrap();
}

struct Fixture {
    app: App,
    r: Renderer,
    cache: tempfile::TempDir,
}

fn fixture(w: f32, h: f32, typed: &str) -> Fixture {
    let host = Keys::generate();
    let ada = Keys::generate();
    let coordinate = format!("{}:{}:x", 30311, host.public_key().to_hex());
    let scope = Scope::parse(&coordinate, None).unwrap();
    let raw = |b: EventBuilder, k: &Keys| -> RawEvent {
        let e = b
            .custom_created_at(nostr::types::Timestamp::from_secs(100))
            .finalize(k)
            .unwrap();
        zap_glass::fetch::raw(&e)
    };
    let mut log = ChatLog::new(scope);
    assert!(log.ingest(&raw(
        EventBuilder::new(
            Kind::Metadata,
            format!(r#"{{"display_name":"Ada","picture":"{ADA_PICTURE}"}}"#)
        ),
        &ada
    )));
    assert!(log.ingest(&raw(
        EventBuilder::new(Kind::Custom(PACK_KIND), "").tags([
            Tag::parse(["d", "pack"]).unwrap(),
            Tag::parse(["emoji", "soon", EMOJI_URL]).unwrap(),
        ]),
        &host
    )));
    assert!(log.ingest(&raw(
        EventBuilder::new(Kind::Custom(CHAT_KIND), "hi :soon:").tags([
            Tag::parse(["a", coordinate.as_str()]).unwrap(),
            Tag::parse(["emoji", "soon", EMOJI_URL]).unwrap(),
        ]),
        &ada
    )));

    let cache = tempfile::tempdir().unwrap();
    png(
        &cache.path().join(zap_glass::images::file_name(EMOJI_URL)),
        48,
        32,
    );
    png(
        &cache.path().join(zap_glass::images::file_name(ADA_PICTURE)),
        64,
        64,
    );

    let gpu = Arc::new(Gpu::software().unwrap());
    let mut r = Renderer::new(gpu).unwrap();
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/live_events.json")).unwrap();
    let now = events.iter().map(|e| e.created_at).max().unwrap();
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(w, h, 1.0),
        Page::Stream(SAMPLE_STREAM_ID.to_string()),
        streams_from(&events),
        now,
    );
    app.show(StillView::Chat);
    app.chat = ChatScreen {
        log,
        signed_in: true,
        stick: true,
        ..ChatScreen::default()
    };
    app.images = Some(ImageStore::new(cache.path(), &r));
    let id = composer();
    app.ui.field_mut(id).set_text(typed);
    app.ui.set_focus(id);
    app.chat.offer(typed, typed.len());
    for _ in 0..24 {
        app.frame(&[], 1.0 / 60.0, &mut r);
    }
    Fixture { app, r, cache }
}

fn area(app: &App, id: glass_bench::widgets::Id) -> glass_bench::Rect {
    app.ui.responses.get(id).rect
}

#[test]
fn a_custom_emoji_keeps_the_whole_image_and_no_corner_radius_in_a_message_and_a_suggestion() {
    if !std::path::Path::new(SOFTWARE_ICD).exists() {
        return;
    }
    let mut f = fixture(390.0, 844.0, ":so");
    assert_eq!(f.app.chat.emoji_overlays().len(), 1);
    assert_eq!(f.app.chat.suggestion_overlays().len(), 1);
    let _ = f.app.frame(&[], 1.0 / 60.0, &mut f.r);

    let msg_emoji = emoji_node(0, 0);
    let sug_emoji = suggestion_image(0);
    let msg_area = area(&f.app, msg_emoji);
    let sug_area = area(&f.app, sug_emoji);
    assert!(msg_area.w > 0.0 && sug_area.w > 0.0);

    let w = 390.0;
    let h = 844.0;
    let painter = f.app.paint(w, h, Some(&mut f.r));
    let cache = f.cache.path();
    let _ = cache;
    let ops = painter.image_ops();

    for (name, node) in [("message", msg_area), ("suggestion", sug_area)] {
        let hit: Vec<_> = ops
            .iter()
            .filter(|o| {
                o.rect.x >= node.x - 0.5
                    && o.rect.y >= node.y - 0.5
                    && o.rect.right() <= node.right() + 0.5
                    && o.rect.bottom() <= node.bottom() + 0.5
                    && o.rect.w > 0.0
            })
            .collect();
        assert_eq!(hit.len(), 1, "{name}: {ops:?} in {node:?}");
        let op = hit[0];
        assert_eq!(op.radius, 0.0, "{name}: {op:?}");
        assert_eq!(
            op.uv,
            glass_bench::Rect::new(0.0, 0.0, 1.0, 1.0),
            "{name}: {op:?}"
        );
        let shown = op.rect.w / op.rect.h;
        assert!(
            (shown - 48.0 / 32.0).abs() < 0.02,
            "{name}: shown aspect {shown} is not the whole image"
        );
        let touches_w = (op.rect.w - node.w).abs() < 0.5;
        let touches_h = (op.rect.h - node.h).abs() < 0.5;
        assert!(touches_w || touches_h, "{name}: {op:?} in {node:?}");
    }
}

#[test]
fn a_chat_avatar_keeps_its_round_crop_in_a_message_and_a_suggestion() {
    if !std::path::Path::new(SOFTWARE_ICD).exists() {
        return;
    }
    let mut f = fixture(1280.0, 800.0, "hi @ad");
    assert_eq!(f.app.chat.avatar_overlays().len(), 1, "avatar overlay");
    assert_eq!(f.app.chat.suggestion_overlays().len(), 1, "person row");
    let msg_avatar = area(&f.app, avatar(0));
    let sug_avatar = area(&f.app, suggestion_image(0));
    assert!(msg_avatar.w > 0.0 && sug_avatar.w > 0.0);

    let painter = f.app.paint(1280.0, 800.0, Some(&mut f.r));
    let ops = painter.image_ops();
    for (name, node) in [("message", msg_avatar), ("suggestion", sug_avatar)] {
        let hit: Vec<_> = ops
            .iter()
            .filter(|o| {
                o.rect.x >= node.x - 1.0
                    && o.rect.y >= node.y - 1.0
                    && o.rect.right() <= node.right() + 1.0
                    && o.rect.bottom() <= node.bottom() + 1.0
                    && o.rect.w > 0.0
            })
            .collect();
        assert_eq!(hit.len(), 1, "{name}: {ops:?} in {node:?}");
        let op = hit[0];
        assert!(
            (op.radius - op.rect.w * 0.5).abs() < 0.5,
            "{name}: radius {} in {:?}",
            op.radius,
            op.rect
        );
        assert!(
            op.uv.w < 1.0 || op.uv.h < 1.0 || op.uv == glass_bench::Rect::new(0.0, 0.0, 1.0, 1.0),
            "{name}: {op:?}"
        );
        let shown = (op.uv.w * 64.0) / (op.uv.h * 64.0);
        assert!(
            (shown - op.rect.w / op.rect.h).abs() < 0.05,
            "{name}: cover aspect {shown} vs {:?}",
            op.rect
        );
    }
}

#[test]
fn chat_images_paint_at_phone_and_desktop_widths() {
    if !std::path::Path::new(SOFTWARE_ICD).exists() {
        return;
    }
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        let mut f = fixture(w, h, ":so");
        f.app.frame(&[], 1.0 / 60.0, &mut f.r);
        let painter = f.app.paint(w, h, Some(&mut f.r));
        let ops = painter.image_ops();
        let emoji = ops
            .iter()
            .filter(|o| o.radius == 0.0 && o.uv == glass_bench::Rect::new(0.0, 0.0, 1.0, 1.0))
            .count();
        assert!(emoji >= 2, "{w}: {ops:?}");
    }
}
