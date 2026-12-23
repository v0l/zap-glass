fn main() {
    let rev = git(&["rev-parse", "--short=10", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=ZAP_GLASS_REV={rev}");
    println!("cargo:rerun-if-changed=build.rs");
    for path in head_files() {
        println!("cargo:rerun-if-changed={path}");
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
