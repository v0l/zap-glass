mod common;

use common::need_file;

use std::process::Command;

use zap_glass::screen::{PAGE_NAMES, sample_arg};

const SOFTWARE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";

fn still(page: &str, w: &str, h: &str, out: &std::path::Path) -> (i32, String) {
    let home = tempfile::tempdir().unwrap();
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/live_events.json"
    );
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_zap-glass"));
    cmd.arg("--home")
        .arg(home.path())
        .args(["still", "--page", page])
        .args(["--fixture", fixture])
        .args(["--width", w, "--height", h, "--software", "--out"])
        .arg(out)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    if let Some(a) = sample_arg(page) {
        cmd.args(["--arg", a]);
    }
    if std::path::Path::new(SOFTWARE_ICD).exists() {
        cmd.env("VK_ICD_FILENAMES", SOFTWARE_ICD);
    }
    let o = cmd.output().unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[test]
fn every_page_renders_a_still_at_phone_and_desktop_size() {
    need_file(SOFTWARE_ICD, "a software Vulkan driver");
    let dir = tempfile::tempdir().unwrap();
    for page in PAGE_NAMES {
        for (w, h) in [("390", "844"), ("1280", "800")] {
            let out = dir.path().join(format!("{page}-{w}.png"));
            let (code, err) = still(page, w, h, &out);
            assert_eq!(code, 0, "{page} {w}: {err}");
            assert!(out.metadata().unwrap().len() > 1000, "{page} {w}");
        }
    }
}

#[test]
fn a_still_takes_the_argument_after_a_colon_in_the_page() {
    need_file(SOFTWARE_ICD, "a software Vulkan driver");
    let dir = tempfile::tempdir().unwrap();
    let fixture = include_str!("fixtures/live_events.json");
    let events: Vec<zap_glass::model::RawEvent> = serde_json::from_str(fixture).unwrap();
    let title = zap_glass::model::streams_from(&events)[0].title.clone();
    let out = dir.path().join("x.png");
    let (code, err) = still(&format!("stream:{title}"), "390", "844", &out);
    assert_eq!(code, 0, "{err}");
    assert!(out.metadata().unwrap().len() > 1000);
}

#[test]
fn an_unknown_page_exits_one_without_a_window() {
    let dir = tempfile::tempdir().unwrap();
    let (code, err) = still("nope", "390", "844", &dir.path().join("x.png"));
    assert_eq!(code, 1, "{err}");
}

#[test]
fn events_help_lists_the_relay_and_json_flags() {
    let o = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .args(["events", "--help"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success());
    assert!(out.contains("--relay") && out.contains("--json") && out.contains("--kind"));
}
