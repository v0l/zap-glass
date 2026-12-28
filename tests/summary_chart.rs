use zap_glass::chat::{ChatLog, sample_events, sample_scope};
use zap_glass::summary_page::activity;

#[test]
fn activity_counts_messages_and_zaps_apart_in_the_same_slots() {
    let mut log = ChatLog::new(sample_scope());
    log.ingest_all(&sample_events(&sample_scope()));
    let a = activity(&log, (0, u64::MAX));
    assert!(!a.slots.is_empty());
    assert_eq!(a.messages.len(), a.slots.len());
    assert_eq!(a.zaps.len(), a.slots.len());
    assert_eq!(
        a.messages.iter().sum::<f32>() as usize,
        log.messages().count()
    );
    assert_eq!(a.zaps.iter().sum::<f32>() as usize, log.zaps().count());
    let width = a.slots.get(1).map_or(0, |second| second - a.slots[0]);
    assert!(a.slots.windows(2).all(|w| w[1] - w[0] == width));
}

#[test]
fn activity_outside_the_stream_span_is_empty() {
    let mut log = ChatLog::new(sample_scope());
    log.ingest_all(&sample_events(&sample_scope()));
    assert!(activity(&log, (0, 1)).slots.is_empty());
}
