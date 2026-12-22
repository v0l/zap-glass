use nostr::event::{Event, FinalizeEvent};
use nostr::key::Keys;
use nostr::nips::nip19::ToBech32;
use zap_glass::chat::{Seg, message_builder, sample_scope, segments};

fn publish(content: &str, emoji: &[(String, String)]) -> Event {
    message_builder(&sample_scope(), content, emoji)
        .unwrap()
        .finalize(&Keys::generate())
        .unwrap()
}

fn tags(e: &Event) -> Vec<Vec<String>> {
    e.tags.iter().map(|t| t.as_slice().to_vec()).collect()
}

#[test]
fn a_mention_and_a_custom_emoji_are_published_as_the_web_app_publishes_them() {
    let who = Keys::generate().public_key();
    let npub = who.to_bech32().unwrap();
    let emoji = vec![
        ("soon".to_string(), "https://e.example/soon.png".to_string()),
        (
            "unused".to_string(),
            "https://e.example/unused.png".to_string(),
        ),
    ];
    let e = publish(&format!("hi @{npub} :soon: @{npub} @nobody"), &emoji);
    assert_eq!(
        e.content,
        format!("hi nostr:{npub} :soon: nostr:{npub} @nobody")
    );
    assert_eq!(
        tags(&e)[1..],
        [
            vec!["p".to_string(), who.to_hex()],
            vec![
                "emoji".to_string(),
                "soon".to_string(),
                "https://e.example/soon.png".to_string()
            ],
        ]
    );
    assert!(segments(&e.content, &emoji).contains(&Seg::Mention(who.to_hex())));
}
