#[test]
fn the_logged_revision_is_the_commit_that_was_built() {
    let Ok(out) = std::process::Command::new("git")
        .args(["rev-parse", "--short=10", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
    else {
        eprintln!("skipped: git is not installed");
        return;
    };
    if !out.status.success() {
        eprintln!("skipped: not a git checkout");
        return;
    }
    assert_eq!(
        env!("ZAP_GLASS_REV"),
        String::from_utf8_lossy(&out.stdout).trim()
    );
}
