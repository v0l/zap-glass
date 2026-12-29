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
    let player = [include_str!("../src/lumina.rs"), include_str!("../src/play.rs")];
    for source in player {
        assert!(!source.contains("#[cfg(not("), "a platform stub is back");
    }
    for source in [
        include_str!("../src/picker.rs"),
        include_str!("../src/video_file.rs"),
        include_str!("../src/clipboard.rs"),
    ] {
        assert!(!source.contains("not supported on phones"));
        assert!(!source.contains("NoClipboard;\n    }"));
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
