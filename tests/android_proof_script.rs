use std::path::PathBuf;

fn script() -> String {
    if let Ok(rev) = std::env::var("PROOF_REV") {
        let out = std::process::Command::new("git")
            .args(["show", &format!("{rev}:scripts/android-proof.sh")])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("git show");
        return String::from_utf8(out.stdout).expect("utf8");
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/android-proof.sh");
    std::fs::read_to_string(path).expect("proof script")
}

#[test]
fn taps_are_never_fixed_coordinates() {
    let s = script();
    let fixed: Vec<_> = s
        .lines()
        .filter(|l| {
            let mut w = l.split_whitespace();
            while let Some(t) = w.next() {
                if t == "tap"
                    && w.clone()
                        .next()
                        .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
                {
                    return true;
                }
            }
            false
        })
        .collect();
    assert!(fixed.is_empty(), "fixed pixel taps: {fixed:?}");
}

#[test]
fn waits_are_bounded_by_one_variable_not_fixed_sleeps() {
    let s = script();
    let long: Vec<_> = s
        .lines()
        .filter(|l| l.trim_start().starts_with("sleep ") && l.trim() != "sleep 1")
        .collect();
    assert!(long.is_empty(), "fixed sleeps: {long:?}");
    assert!(
        s.contains("WAIT_S=${WAIT_S:-"),
        "no single timeout variable"
    );
}

#[test]
fn amber_apk_is_pinned_by_sha256() {
    let s = script();
    assert!(s.contains("de17ea685621f5d946621f51a8aecbb8c396986d1a0feeea8585fe4d8bae9b1e"));
    assert!(s.contains("sha256sum \"$AMBER\""));
}
