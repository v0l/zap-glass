use std::process::Command;

#[test]
fn history_prints_each_page_and_when_back_leaves() {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home.path())
        .args(["history", "videos", "back", "back"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "videos -> videos (depth 2)\nback -> home (depth 1)\nback -> home (depth 1), leaves the app\n"
    );
}

fn run(args: &[&str]) -> (i32, String, String) {
    let home = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home.path())
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn version_exits_zero() {
    let (code, out, _) = run(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("zap-glass "));
}

#[test]
fn help_exits_zero_without_a_window() {
    let (code, out, _) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("check"));
}

#[test]
fn an_unknown_argument_exits_two_without_a_window() {
    let (code, _, err) = run(&["--bogus"]);
    assert_eq!(code, 2);
    assert!(err.contains("--bogus"));
    let (code, _, _) = run(&["frobnicate"]);
    assert_eq!(code, 2);
}

#[test]
fn check_prints_the_size_class_as_json() {
    let (code, out, _) = run(&[
        "check", "--width", "390", "--height", "844", "--no-gpu", "--json",
    ]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["size_class"], "compact");
    assert_eq!(v["side_nav"], false);
    let (_, out, _) = run(&["check", "--width", "1920", "--height", "1080", "--no-gpu"]);
    assert!(out.contains("size class: large"));
}

#[test]
fn config_set_get_list_and_a_bad_value_exit_codes() {
    let home = tempfile::tempdir().unwrap();
    let run_in = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
            .arg("--home")
            .arg(home.path())
            .args(args)
            .output()
            .unwrap();
        (
            o.status.code().unwrap(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    assert_eq!(run_in(&["config", "set", "ui.theme", "daylight"]).0, 0);
    assert_eq!(
        run_in(&["config", "get", "ui.theme"]),
        (0, "daylight\n".to_string())
    );
    assert_eq!(
        run_in(&["config", "get", "log.level"]),
        (0, "info\n".to_string())
    );
    assert_eq!(run_in(&["config", "set", "ui.theme", "neon"]).0, 1);
    let (code, export) = run_in(&["config", "export"]);
    assert_eq!(code, 0);
    assert!(export.contains("\"ui.theme\": \"daylight\""));
}

#[test]
fn log_of_an_empty_home_is_empty_and_ok() {
    let (code, out, _) = run(&["log"]);
    assert_eq!(code, 0);
    assert!(out.is_empty());
}

#[test]
fn rects_takes_a_page_with_an_argument() {
    let (code, out, err) = run(&[
        "rects",
        "--fixture",
        "tests/fixtures/site/tag.events.json",
        "--width",
        "1280",
        "--height",
        "800",
        "--page",
        "tag:bitcoin",
    ]);
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(v.as_object().is_some_and(|o| o.contains_key("bar")));
}
