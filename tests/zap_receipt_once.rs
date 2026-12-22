use std::collections::HashSet;
use zap_glass::chat::{ChatLog, Item, parse_zap, sample_events, sample_scope, zap_total_sats};
use zap_glass::model::RawEvent;

const ALLOWED: &[(&str, &str)] = &[
    ("src/chat.rs", "the one parser module"),
    (
        "src/live_stream.rs",
        "re-exports the one parser, no parsing",
    ),
    (
        "src/live_session.rs",
        "relay filter by kind, the total goes through zap_total_sats",
    ),
    (
        "src/chat_net.rs",
        "relay filters by kind, parsing goes through parse_zap",
    ),
];

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    files
        .iter()
        .map(|f| {
            let rel = f
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (rel, std::fs::read_to_string(f).unwrap())
        })
        .collect()
}

#[test]
fn only_the_zap_module_and_listed_sites_name_the_receipt_kind() {
    let allowed: HashSet<&str> = ALLOWED.iter().map(|(p, _)| *p).collect();
    let offenders: Vec<String> = sources()
        .into_iter()
        .filter(|(rel, text)| {
            (text.contains("9735") || text.contains("ZAP_RECEIPT_KIND"))
                && !allowed.contains(rel.as_str())
        })
        .map(|(rel, _)| rel)
        .collect();
    assert!(
        offenders.is_empty(),
        "unlisted receipt sites: {offenders:?}"
    );
}

#[test]
fn only_the_zap_module_reads_a_zap_request_from_a_receipt() {
    for (rel, text) in sources() {
        if rel != "src/chat.rs" {
            assert!(
                !text.contains("\"description\""),
                "{rel} reads a zap request"
            );
        }
    }
}

#[test]
fn the_live_summary_total_and_the_chat_badge_agree_over_one_event_set() {
    let scope = sample_scope();
    let mut events: Vec<RawEvent> = sample_events(&scope);
    let receipt = events.iter().find(|e| e.kind == 9735).unwrap().clone();
    events.push(receipt);
    let receipts: Vec<RawEvent> = events.iter().filter(|e| e.kind == 9735).cloned().collect();
    let mut log = ChatLog::new(scope);
    log.ingest_all(events.iter());
    let badge: u64 = log
        .all()
        .iter()
        .filter_map(|i| match i {
            Item::Zap(z) => Some(z.sats()),
            _ => None,
        })
        .sum();
    let mut seen = HashSet::new();
    let parsed: u64 = receipts
        .iter()
        .filter(|r| seen.insert(r.id.clone()))
        .filter_map(parse_zap)
        .map(|z| z.sats())
        .sum();
    assert_eq!(zap_total_sats(&receipts), 21_000);
    assert_eq!(badge, 21_000);
    assert_eq!(parsed, badge);
}
