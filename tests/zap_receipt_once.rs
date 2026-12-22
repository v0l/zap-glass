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

const SPEC_INVOICE: &str = "lnbc20m1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqhp58yjmdan79s6qqdhdzgynm4zwqd5d7xmw5fk98klysy043l2ahrqs9qrsgq7ea976txfraylvgzuxs8kgcw23ezlrszfnh8r6qtfpr6cxga50aj6txm9rxrydzd06dfeawfk6swupvz4erwnyutnjq7x39ymw6j38gp7ynn44";

fn variant(base: &RawEvent, id: &str, change: impl Fn(&mut Vec<Vec<String>>)) -> RawEvent {
    let mut e = base.clone();
    e.id = id.repeat(64);
    change(&mut e.tags);
    e
}

fn set_tag(tags: &mut Vec<Vec<String>>, name: &str, value: &str) {
    tags.retain(|t| t[0] != name);
    tags.push(vec![name.to_string(), value.to_string()]);
}

#[test]
fn the_live_summary_total_and_the_chat_badge_both_count_only_valid_zaps() {
    let scope = sample_scope();
    let mut events: Vec<RawEvent> = sample_events(&scope);
    let valid = events.iter().find(|e| e.kind == 9735).unwrap().clone();
    let forged = variant(&valid, "a", |t| {
        let d =
            t.iter().find(|t| t[0] == "description").unwrap()[1].replace("great stream", "forged");
        set_tag(t, "description", &d);
    });
    let mismatched_invoice = variant(&valid, "b", |t| set_tag(t, "bolt11", SPEC_INVOICE));
    let no_description = variant(&valid, "c", |t| t.retain(|t| t[0] != "description"));
    let malformed = variant(&valid, "d", |t| set_tag(t, "description", "not json"));
    events.push(valid.clone());
    events.extend([forged, mismatched_invoice, no_description, malformed]);
    let receipts: Vec<RawEvent> = events.iter().filter(|e| e.kind == 9735).cloned().collect();
    let other_stream = variant(&valid, "e", |t| set_tag(t, "a", "30311:other:elsewhere"));
    events.push(other_stream);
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
    assert_eq!(parsed, 21_000);
    assert_eq!(badge, 21_000);
    assert_eq!(zap_total_sats(&receipts), 21_000);
}
