mod common;

use std::time::Duration;

use common::{LocalRelay, loopback_only, need};
use nostr::key::{Keys, PublicKey};
use zap_glass::account::newest_everywhere;
use zap_glass::event_cache::EventCache;
use zap_glass::lists::{FOLLOWS, Held, ListChange, ListResult, MUTES, build, publish, read};
use zap_glass::signer::{FakeSigner, Signer};

fn change(kind: u16, who: &PublicKey, present: bool, create: bool) -> ListChange {
    ListChange {
        kind,
        target: who.to_hex(),
        present,
        create_if_missing: create,
        fallback: Vec::new(),
    }
}

fn published(r: ListResult) -> (nostr::event::Event, usize) {
    match r {
        ListResult::Published { event, entries } => (*event, entries.len()),
        other => panic!("not published: {other:?}"),
    }
}

#[tokio::test]
async fn a_missing_list_is_not_created_unless_asked() {
    let signer = FakeSigner::new();
    let who = Keys::generate().public_key();
    for kind in [FOLLOWS, MUTES] {
        let out = build(&signer, None, &change(kind, &who, true, false), 10).await;
        assert!(matches!(out.unwrap(), ListResult::NoList));
        let out = build(&signer, None, &change(kind, &who, true, true), 10).await;
        assert_eq!(published(out.unwrap()).1, 1);
    }
}

#[tokio::test]
async fn a_change_keeps_the_rest_of_the_list_and_mutes_are_encrypted() {
    let signer = FakeSigner::new();
    let (a, b) = (Keys::generate().public_key(), Keys::generate().public_key());
    for kind in [FOLLOWS, MUTES] {
        let first = build(&signer, None, &change(kind, &a, true, true), 100).await;
        let (first, _) = published(first.unwrap());
        let added = build(&signer, Some(&first), &change(kind, &b, true, false), 50).await;
        let (added, n) = published(added.unwrap());
        assert_eq!(n, 2);
        assert_eq!(added.created_at.as_secs(), 101);
        let removed = build(&signer, Some(&added), &change(kind, &a, false, false), 200).await;
        let (removed, n) = published(removed.unwrap());
        assert_eq!(n, 1);
        if kind == MUTES {
            assert_eq!(removed.tags.len(), 0);
            assert!(!removed.content.is_empty());
            assert!(!removed.content.contains(&b.to_hex()));
        } else {
            assert_eq!(removed.tags.len(), 1);
        }
    }
}

#[tokio::test]
async fn private_entries_that_cannot_be_read_are_left_alone() {
    let other = FakeSigner::new();
    let signer = FakeSigner::new();
    let who = Keys::generate().public_key();
    let theirs = build(&other, None, &change(MUTES, &who, true, true), 1).await;
    let (theirs, _) = published(theirs.unwrap());
    let out = build(
        &signer,
        Some(&theirs),
        &change(MUTES, &who, false, false),
        2,
    )
    .await;
    assert!(matches!(out.unwrap(), ListResult::Unreadable));
}

#[test]
fn follow_and_mute_round_trip_through_a_local_relay() {
    need("nak");
    let relay = LocalRelay::start(None);
    let urls = vec![relay.url.clone()];
    loopback_only(&urls);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let wait = Duration::from_secs(5);
    rt.block_on(async {
        let signer = FakeSigner::new();
        let me = signer.public_key().await.unwrap();
        let who = Keys::generate().public_key();
        for kind in [FOLLOWS, MUTES] {
            let out = publish(&signer, &urls, wait, &change(kind, &who, true, true)).await;
            published(out.unwrap());
        }
        let mut held = Held::default();
        let none = EventCache::none();
        read(&signer, &urls, wait, &none, |h| {
            held.follows = h.follows.or(held.follows.take());
            held.mutes = h.mutes.or(held.mutes.take());
        })
        .await
        .unwrap();
        assert!(held.follows.unwrap().contains(&who.to_hex()));
        assert!(held.mutes.unwrap().contains(&who.to_hex()));
        let out = publish(&signer, &urls, wait, &change(FOLLOWS, &who, false, false)).await;
        assert_eq!(published(out.unwrap()).1, 0);
        let kind = nostr::event::Kind::ContactList;
        let latest = newest_everywhere(&me, kind, &urls, wait).await;
        let latest = latest.unwrap().unwrap();
        assert_eq!(latest.tags.len(), 0);
    });
}

#[test]
fn no_reachable_relay_changes_nothing() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let signer = FakeSigner::new();
        let who = Keys::generate().public_key();
        let urls = vec!["ws://127.0.0.1:1".to_string()];
        let wait = Duration::from_millis(500);
        let out = publish(&signer, &urls, wait, &change(FOLLOWS, &who, true, true)).await;
        assert!(matches!(out.unwrap(), ListResult::Unreadable));
    });
}
