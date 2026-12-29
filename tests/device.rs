use std::time::Duration;

use zap_glass::clipboard::MemorySink;
use zap_glass::device_cli::{self, DeviceCommand};
use zap_glass::picker::{self, Kind, Picking, PickingFile, PicturePicker};
use zap_glass::video_file::{self, VideoInfo};

#[test]
fn a_video_report_is_turned_upright_and_a_zero_length_is_unknown() {
    let report = |rotation: i32, ms: u64| {
        video_file::from_report(&format!(
            r#"{{"width":1920,"height":1080,"rotation":{rotation},"duration_ms":{ms}}}"#
        ))
        .unwrap()
    };
    for rotation in [0, 180, -180, 360] {
        assert_eq!(
            (report(rotation, 1).width, report(rotation, 1).height),
            (1920, 1080)
        );
    }
    for rotation in [90, 270, -90] {
        assert_eq!(
            (report(rotation, 1).width, report(rotation, 1).height),
            (1080, 1920)
        );
    }
    assert_eq!(report(0, 0).duration, None);
    assert_eq!(report(0, 2500).duration, Some(Duration::from_millis(2500)));
    assert_eq!(
        video_file::poster_time(Duration::from_secs(20)),
        Duration::from_secs(2)
    );
}

#[test]
fn a_video_report_without_a_picture_or_with_an_error_is_refused() {
    let no_picture = video_file::from_report(r#"{"width":0,"height":0,"duration_ms":900}"#);
    assert!(
        no_picture
            .unwrap_err()
            .to_string()
            .contains("no video picture")
    );
    let failed = video_file::from_report(r#"{"error":"setDataSource failed"}"#);
    assert_eq!(failed.unwrap_err().to_string(), "setDataSource failed");
    assert!(VideoInfo::upright(0, 10, 0, None).is_err());
}

#[test]
fn a_picker_report_is_a_file_a_cancel_or_an_error() {
    assert_eq!(
        picker::from_report(r#"{"path":"/a/clip.mp4"}"#).unwrap(),
        Some("/a/clip.mp4".into())
    );
    assert_eq!(picker::from_report(r#"{"cancelled":true}"#).unwrap(), None);
    assert_eq!(
        picker::from_report(r#"{"error":"no app can open files"}"#)
            .unwrap_err()
            .to_string(),
        "no app can open files"
    );
    assert!(picker::from_report("{}").is_err());
}

#[test]
fn only_the_last_picked_file_of_each_kind_is_kept() {
    let base = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    let put = |name: &str, kind| {
        let from = source.path().join(name);
        std::fs::write(&from, name).unwrap();
        picker::keep(&from, base.path(), kind).unwrap()
    };
    let first = put("one.mp4", Kind::Video);
    let picture = put("face.png", Kind::Picture);
    let second = put("two.mp4", Kind::Video);
    assert!(!first.exists());
    assert_eq!(std::fs::read_to_string(second).unwrap(), "two.mp4");
    assert_eq!(std::fs::read_to_string(picture).unwrap(), "face.png");
}

struct Cancels;

impl PicturePicker for Cancels {
    fn pick(&self) -> Picking {
        Box::pin(async { Ok(None) })
    }

    fn pick_video(&self) -> PickingFile {
        Box::pin(async { Ok(None) })
    }
}

#[test]
fn the_device_command_copies_the_text_and_reports_a_cancelled_pick() {
    let sink = MemorySink::default();
    let run = |action, input: &str| {
        let mut out = Vec::new();
        device_cli::run(&action, &sink, &Cancels, &mut input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    };
    let copied = run(DeviceCommand::Copy, "npub-to-copy");
    assert_eq!(copied, "{\"copied_chars\":12}\n");
    assert_eq!(sink.last.lock().unwrap().as_deref(), Some("npub-to-copy"));
    for kind in [Kind::Picture, Kind::Video] {
        let out = run(DeviceCommand::Pick { kind }, "");
        assert_eq!(out, "{\"cancelled\":true}\n");
    }
}
