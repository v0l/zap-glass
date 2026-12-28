use std::process::Command;

const MOBILE: [&str; 4] = [
    "aarch64-linux-android",
    "x86_64-linux-android",
    "aarch64-apple-ios",
    "aarch64-apple-ios-sim",
];

#[test]
fn the_renderer_is_built_with_colour_emoji() {
    let out = Command::new(env!("CARGO"))
        .args([
            "tree", "--locked", "--prefix", "none", "--format", "{p} {f}",
        ])
        .args(["-e", "normal"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tree = String::from_utf8_lossy(&out.stdout);
    let render = tree
        .lines()
        .find(|l| l.starts_with("glass_bench_render "))
        .expect("glass_bench_render in the tree");
    assert!(render.contains("color-emoji"), "{render}");
}

#[test]
fn mobile_builds_need_no_system_openssl() {
    for target in MOBILE {
        let out = Command::new(env!("CARGO"))
            .args(["tree", "--locked", "--prefix", "none", "--format", "{p}"])
            .args(["-e", "normal,build", "--target", target])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo tree");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let tree = String::from_utf8_lossy(&out.stdout);
        let found: Vec<&str> = tree
            .lines()
            .filter(|l| l.starts_with("openssl-sys ") || l.starts_with("native-tls "))
            .collect();
        assert!(found.is_empty(), "{target} pulls {found:?}");
    }
}
