const CHANGELOG: &str = include_str!("../CHANGELOG.md");
const WORKFLOW: &str = include_str!("../.github/workflows/release.yml");
const PKGBUILD: &str = include_str!("../packaging/aur/PKGBUILD.in");
const README: &str = include_str!("../README.md");

#[test]
fn the_changelog_has_a_section_for_the_version() {
    let heading = format!("\n## [{}] - ", env!("CARGO_PKG_VERSION"));
    assert!(CHANGELOG.contains(&heading), "no {heading:?}");
}

#[test]
fn every_linux_target_is_in_the_aur_recipe() {
    let targets: Vec<&str> = WORKFLOW
        .lines()
        .filter_map(|line| line.trim().strip_prefix("target: "))
        .filter(|target| target.ends_with("linux-gnu"))
        .collect();
    assert!(!targets.is_empty());
    for target in targets {
        assert!(
            PKGBUILD.contains(&format!("$_asset-{target}.tar.gz")),
            "{target}"
        );
    }
}

#[test]
fn the_readme_names_every_package_the_release_builds() {
    for name in [".deb", ".dmg", ".msi", ".apk", "zap-glass-bin"] {
        assert!(README.contains(name), "README does not name {name}");
    }
}
