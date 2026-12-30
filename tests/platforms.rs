const CARGO: &str = include_str!("../Cargo.toml");
const CI: &str = include_str!("../.github/workflows/ci.yml");

const SHIPPED: [&str; 5] = ["linux", "macos", "windows", "android", "ios"];

#[test]
fn every_platform_links_the_video_player() {
    for os in SHIPPED {
        let table = format!("[target.'cfg(target_os = \"{os}\")'.dependencies]");
        let body = CARGO
            .split_once(&table)
            .unwrap_or_else(|| panic!("no dependency table for {os}"))
            .1;
        let body = body.split("\n[").next().unwrap_or_default();
        assert!(body.contains("lumina-video-core"), "{os} has no player");
    }
}

#[test]
fn no_source_switches_a_feature_off_on_a_phone() {
    let mut dirs = vec![std::path::PathBuf::from("src")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap_or_default();
            for stub in [
                "on phones yet",
                "needs a desktop build",
                "no lumina-video player",
                "NoClipboard)\n    }",
            ] {
                assert!(
                    !source.contains(stub),
                    "{path:?} holds a phone stub: {stub}"
                );
            }
        }
    }
}

#[test]
fn ci_sets_the_ios_deployment_target_only_for_ios_builds() {
    let steps: Vec<&str> = CI
        .split("\n      - ")
        .filter(|step| step.contains("IPHONEOS_DEPLOYMENT_TARGET"))
        .collect();
    assert!(!steps.is_empty(), "CI never sets the iOS deployment target");
    for step in steps {
        assert!(
            step.contains("if: contains(matrix.target, '-apple-ios')"),
            "a macOS build would be compiled for iOS by:\n{step}"
        );
    }
}

#[test]
fn ci_builds_every_platform() {
    for target in [
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
        "aarch64-apple-ios",
        "aarch64-linux-android",
        "ubuntu-24.04",
    ] {
        assert!(CI.contains(target), "CI never builds {target}");
    }
}
