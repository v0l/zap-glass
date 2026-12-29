fn main() {
    let rev = git(&["rev-parse", "--short=10", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=ZAP_GLASS_REV={rev}");
    for arg in bundled_library_args(&std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default()) {
        println!("cargo:rustc-link-arg-bins={arg}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    for path in head_files() {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn bundled_library_args(target_os: &str) -> &'static [&'static str] {
    match target_os {
        "linux" => &[
            "-Wl,--disable-new-dtags",
            "-Wl,-rpath,$ORIGIN/lib",
            "-Wl,-rpath,$ORIGIN/../lib/zap-glass",
        ],
        "macos" => &[
            "-Wl,-rpath,@executable_path/lib",
            "-Wl,-rpath,@executable_path/../Frameworks",
        ],
        _ => &[],
    }
}

fn git(args: &[&str]) -> Option<String> {
    std::process::Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn head_files() -> Vec<String> {
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    ["HEAD", "packed-refs"]
        .into_iter()
        .map(str::to_string)
        .chain(branch)
        .filter_map(|name| git(&["rev-parse", "--git-path", &name]))
        .filter(|path| std::path::Path::new(path).exists())
        .collect()
}
