#[test]
fn no_test_returns_early_when_its_tool_is_missing() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut wrong = Vec::new();
    let mut read = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("tool_skips.rs") {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        for skip in [
            "fn have(",
            "!have(",
            "if !ready()",
            "is not installed",
            "SOFTWARE_ICD).exists() {\n        return",
        ] {
            if text.contains(skip) {
                wrong.push(format!("{}: {skip}", path.display()));
            }
        }
    }
    assert!(read > 20);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
