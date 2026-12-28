use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use zap_glass::chat::{
    CHAT_KIND, ChatLog, Item, Scope, Seg, format_sats, message_builder, sample_events,
    sample_scope, segments,
};
use zap_glass::model::RawEvent;
use zap_glass::signer::FakeSigner;
use zap_glass::zap;

fn scope() -> Scope {
    sample_scope()
}

fn chat(keys: &Keys, scope: &Scope, text: &str, at: u64) -> RawEvent {
    let e = EventBuilder::new(Kind::Custom(CHAT_KIND), text)
        .tag(Tag::parse(["a", scope.coordinate.as_str()]).unwrap())
        .custom_created_at(nostr::types::Timestamp::from_secs(at))
        .finalize(keys)
        .unwrap();
    zap_glass::fetch::raw(&e)
}

#[test]
fn chat_is_ordered_by_time_then_id_whatever_order_events_arrive_in() {
    let s = scope();
    let keys = Keys::generate();
    let events: Vec<RawEvent> = (0..40)
        .map(|i| chat(&keys, &s, &format!("m{i}"), 1000 + (i * 7 % 13)))
        .collect();
    let mut forward = ChatLog::new(s.clone());
    forward.ingest_all(events.iter());
    let mut backward = ChatLog::new(s.clone());
    backward.ingest_all(events.iter().rev());
    let mut shuffled = ChatLog::new(s.clone());
    let mut mixed = events.clone();
    mixed.sort_by(|a, b| a.content.len().cmp(&b.content.len()).then(b.id.cmp(&a.id)));
    shuffled.ingest_all(mixed.iter());
    let ids = |l: &ChatLog| {
        l.all()
            .iter()
            .map(|i| i.id().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&forward), ids(&backward));
    assert_eq!(ids(&forward), ids(&shuffled));
    let times: Vec<u64> = forward.all().iter().map(|i| i.created_at()).collect();
    assert!(times.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn an_event_seen_from_two_relays_is_kept_once() {
    let s = scope();
    let keys = Keys::generate();
    let e = chat(&keys, &s, "hi", 5);
    let mut log = ChatLog::new(s);
    assert!(log.ingest(&e));
    assert!(!log.ingest(&e));
    assert_eq!(log.len(), 1);
}

#[test]
fn chat_for_another_stream_is_ignored() {
    let s = scope();
    let other = Scope::parse(&format!("30311:{}:other", "2".repeat(64)), None).unwrap();
    let keys = Keys::generate();
    let mut log = ChatLog::new(s);
    assert!(!log.ingest(&chat(&keys, &other, "elsewhere", 5)));
}

#[test]
fn sample_chat_has_messages_a_valid_zap_and_names() {
    let s = scope();
    let mut log = ChatLog::new(s.clone());
    log.ingest_all(sample_events(&s).iter());
    let zaps: Vec<_> = log
        .all()
        .iter()
        .filter_map(|i| match i {
            Item::Zap(z) => Some(z),
            _ => None,
        })
        .collect();
    assert_eq!(zaps.len(), 1);
    assert_eq!(zaps[0].sats(), 21_000);
    assert_eq!(zaps[0].message, "great stream, keep it up");
    assert!(log.all().len() >= 5);
}

#[test]
fn a_forged_zap_receipt_is_dropped() {
    let s = scope();
    let mut events = sample_events(&s);
    let receipt = events.iter_mut().find(|e| e.kind == 9735).unwrap();
    for t in receipt.tags.iter_mut() {
        if t[0] == "description" {
            t[1] = t[1].replace("great stream", "forged stream");
        }
    }
    let mut log = ChatLog::new(s);
    log.ingest_all(events.iter());
    assert!(!log.all().iter().any(|i| matches!(i, Item::Zap(_))));
}

#[test]
fn a_muted_author_is_hidden_and_unmuting_restores_them() {
    let s = scope();
    let host = Keys::generate();
    let spammer = Keys::generate();
    let mut log = ChatLog::new(s.clone());
    log.ingest(&chat(&spammer, &s, "buy now", 10));
    log.ingest(&chat(&host, &s, "welcome", 11));
    assert_eq!(log.visible().len(), 2);
    let mute = |tags: Vec<Tag>, at: u64| {
        let e = EventBuilder::new(Kind::MuteList, "")
            .tags(tags)
            .custom_created_at(nostr::types::Timestamp::from_secs(at))
            .finalize(&host)
            .unwrap();
        zap_glass::fetch::raw(&e)
    };
    log.ingest(&mute(vec![Tag::public_key(spammer.public_key())], 20));
    assert_eq!(log.visible().len(), 1);
    assert!(log.is_muted(&spammer.public_key().to_hex()));
    log.ingest(&mute(vec![], 30));
    assert_eq!(log.visible().len(), 2);
}

#[test]
fn reactions_count_once_per_author_and_show_dislikes_apart() {
    let s = scope();
    let a = Keys::generate();
    let b = Keys::generate();
    let mut log = ChatLog::new(s.clone());
    let m = chat(&a, &s, "x", 1);
    log.ingest(&m);
    let react = |k: &Keys, c: &str, at: u64| {
        let e = EventBuilder::new(Kind::Reaction, c)
            .tag(Tag::parse(["e", m.id.as_str()]).unwrap())
            .custom_created_at(nostr::types::Timestamp::from_secs(at))
            .finalize(k)
            .unwrap();
        zap_glass::fetch::raw(&e)
    };
    log.ingest(&react(&a, "+", 2));
    log.ingest(&react(&a, "", 3));
    log.ingest(&react(&b, "+", 4));
    log.ingest(&react(&b, "-", 5));
    assert_eq!(
        log.reactions_for(&m.id),
        vec![("+".to_string(), 2), ("-".to_string(), 1)]
    );
}

#[test]
fn text_splits_into_mentions_links_custom_emoji_and_unicode_emoji() {
    let keys = Keys::generate();
    let npub = nostr::nips::nip19::ToBech32::to_bech32(&keys.public_key()).unwrap();
    let emoji = vec![("soon".to_string(), "https://e.example/soon.png".to_string())];
    let segs = segments(
        &format!("hi nostr:{npub} see https://zap.stream/x. :soon: \u{1F389} :unknown:"),
        &emoji,
    );
    assert!(segs.contains(&Seg::Mention(keys.public_key().to_hex())));
    assert!(segs.contains(&Seg::Link("https://zap.stream/x".to_string())));
    assert!(segs.contains(&Seg::Emoji {
        code: "soon".to_string(),
        url: "https://e.example/soon.png".to_string()
    }));
    assert!(segs.contains(&Seg::Unicode("\u{1F389}".to_string())));
    assert!(
        segs.iter()
            .any(|s| matches!(s, Seg::Text(t) if t.contains(":unknown:")))
    );
}

#[test]
fn punctuation_around_a_mention_is_kept() {
    let keys = Keys::generate();
    let npub = nostr::nips::nip19::ToBech32::to_bech32(&keys.public_key()).unwrap();
    let segs = segments(&format!("(nostr:{npub}), hi"), &[]);
    assert_eq!(
        segs,
        vec![
            Seg::Text("(".to_string()),
            Seg::Mention(keys.public_key().to_hex()),
            Seg::Text("), hi".to_string()),
        ]
    );
}

#[test]
fn zappers_with_equal_totals_list_the_newest_first_like_the_site() {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/site/stream.events.json")).unwrap();
    let scope = Scope::of(&zap_glass::model::streams_from(&events)[0]);
    let mut screen = zap_glass::chat_screen::ChatScreen {
        log: zap_glass::chat::ChatLog::new(scope),
        ..Default::default()
    };
    screen.log.ingest_all(events.iter());
    let latest = |who: &Option<String>| {
        screen
            .log
            .visible()
            .iter()
            .filter_map(|i| match i {
                zap_glass::chat::Item::Zap(z) if &z.sender == who => Some(z.created_at),
                _ => None,
            })
            .max()
    };
    let top = screen.top_zappers();
    let mut ties = 0;
    for pair in top.windows(2).filter(|p| p[0].1 == p[1].1) {
        ties += 1;
        assert!(latest(&pair[0].0) > latest(&pair[1].0), "{top:?}");
    }
    assert!(ties > 0, "{top:?}");
}

#[test]
fn a_chat_name_is_the_handle_then_a_short_npub_like_the_site() {
    let events: Vec<RawEvent> =
        serde_json::from_str(include_str!("fixtures/site/ended.events.json")).unwrap();
    let scope = Scope::of(&zap_glass::model::streams_from(&events)[0]);
    let mut log = ChatLog::new(scope);
    log.ingest_all(events.iter());
    let host = log.scope().unwrap().host.clone();
    assert_eq!(log.display_name(&host), "laingerxeshear");
    let nobody = Keys::generate().public_key();
    let npub = nostr::nips::nip19::ToBech32::to_bech32(&nobody).unwrap();
    assert_eq!(log.display_name(&nobody.to_hex()), npub[..12]);
}

#[test]
fn amounts_parse_and_format() {
    assert_eq!(zap::parse_amount("2,100").unwrap(), 2100);
    assert!(zap::parse_amount("0").is_err());
    assert!(zap::parse_amount("abc").is_err());
    assert_eq!(format_sats(21), "21");
    assert_eq!(format_sats(1500), "1,500");
    assert_eq!(format_sats(21_000), "21K");
    assert_eq!(format_sats(2_550), "2.55K");
    assert_eq!(format_sats(1_000_000), "1M");
}

#[test]
fn a_chat_message_carries_the_stream_coordinate_and_only_used_emoji() {
    let s = scope();
    let emoji = vec![
        ("soon".to_string(), "https://e.example/soon.png".to_string()),
        ("unused".to_string(), "https://e.example/u.png".to_string()),
    ];
    let signer = FakeSigner::new();
    let ev = pollster::block_on(zap_glass::chat::sign_builder(
        &signer,
        message_builder(&s, "hello :soon:", &emoji).unwrap(),
    ))
    .unwrap();
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
    assert_eq!(ev.kind.as_u16(), CHAT_KIND);
    assert!(tags.iter().any(|t| t[0] == "a" && t[1] == s.coordinate));
    assert!(tags.iter().any(|t| t[0] == "emoji" && t[1] == "soon"));
    assert!(
        !tags
            .iter()
            .any(|t| t.get(1).map(String::as_str) == Some("unused"))
    );
}

fn target(relays: Vec<String>) -> zap::ZapTarget {
    zap::ZapTarget {
        recipient: Keys::generate().public_key(),
        coordinate: Some(nostr::nips::nip01::Coordinate::parse(&scope().coordinate).unwrap()),
        event: None,
        pay: "streamer@example.com".to_string(),
        relays,
    }
}

#[test]
fn a_zap_request_is_a_signed_9734_with_amount_relays_lnurl_and_coordinate() {
    let t = target(vec!["wss://relay.example.com".to_string()]);
    let url = zap::lnurl_url("streamer@example.com").unwrap();
    assert_eq!(url, "https://example.com/.well-known/lnurlp/streamer");
    let plan = zap::plan(&t, 21_000, "gm", Some(&url));
    let signer = FakeSigner::new();
    let ev = pollster::block_on(zap::sign_request(&signer, &plan, &t)).unwrap();
    assert_eq!(ev.kind.as_u16(), 9734);
    assert_eq!(ev.content, "gm");
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|x| x.clone().to_vec()).collect();
    assert!(tags.iter().any(|x| x[0] == "amount" && x[1] == "21000"));
    assert!(
        tags.iter()
            .any(|x| x[0] == "relays" && x[1].starts_with("wss://relay.example.com"))
    );
    assert!(
        tags.iter()
            .any(|x| x[0] == "a" && x[1] == scope().coordinate)
    );
    assert!(tags.iter().any(|x| x[0] == "lnurl"));
    assert!(ev.verify().is_ok());
}

#[test]
fn a_zap_on_a_plain_event_names_its_id_and_no_address() {
    let id = "5befded4745d6e494868b5146117a3a29a7424c1376f5f36951c5124ab2dbfd0";
    let t = zap::ZapTarget {
        coordinate: None,
        event: nostr::event::EventId::parse(id).ok(),
        ..target(vec!["wss://relay.example.com".to_string()])
    };
    let plan = zap::plan(&t, 21_000, "", None);
    let ev = pollster::block_on(zap::sign_request(&FakeSigner::new(), &plan, &t)).unwrap();
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|x| x.clone().to_vec()).collect();
    assert!(tags.iter().any(|x| x[0] == "e" && x[1] == id));
    assert!(!tags.iter().any(|x| x[0] == "a"));
}

#[test]
fn a_zap_request_without_relays_is_refused() {
    let t = target(vec![]);
    let plan = zap::plan(&t, 1000, "", None);
    let signer = FakeSigner::new();
    assert!(pollster::block_on(zap::sign_request(&signer, &plan, &t)).is_err());
}

#[test]
fn lnurl_bech32_and_address_forms_resolve_to_the_same_url() {
    let url = "https://example.com/.well-known/lnurlp/streamer";
    let bech = zap::lnurl_bech32(url);
    assert!(bech.starts_with("lnurl1"));
    assert_eq!(zap::lnurl_url(&bech).unwrap(), url);
    assert_eq!(zap::lnurl_url(&format!("lightning:{bech}")).unwrap(), url);
}
