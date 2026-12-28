use nostr::event::{Event, EventBuilder, FinalizeEvent, Kind, Tag};
use nostr::key::Keys;
use zap_glass::chat::{comment_builder, follow_builder, note_builder, repost_builder};
use zap_glass::talk::Subject;

const ID: &str = "5befded4745d6e494868b5146117a3a29a7424c1376f5f36951c5124ab2dbfd0";

fn signed(builder: EventBuilder) -> Event {
    builder.finalize(&Keys::generate()).unwrap()
}

fn tags(e: &Event) -> Vec<Vec<String>> {
    e.tags.iter().map(|t| t.as_slice().to_vec()).collect()
}

fn person() -> String {
    Keys::generate().public_key().to_hex()
}

#[test]
fn following_keeps_every_other_contact_and_the_content() {
    let (first, second, new) = (person(), person(), person());
    let held = signed(
        EventBuilder::new(Kind::ContactList, "relay settings").tags([
            Tag::parse(["p", &first, "wss://relay.example.com", "petname"]).unwrap(),
            Tag::parse(["p", &second]).unwrap(),
            Tag::parse(["t", "bitcoin"]).unwrap(),
        ]),
    );
    let on = signed(follow_builder(Some(&held), &new, true).unwrap());
    assert_eq!(on.content, "relay settings");
    let mut wanted = tags(&held);
    wanted.push(vec!["p".into(), new.clone()]);
    assert_eq!(tags(&on), wanted);
    let again = signed(follow_builder(Some(&on), &new, true).unwrap());
    assert_eq!(tags(&again), wanted);
    let off = signed(follow_builder(Some(&on), &new, false).unwrap());
    assert_eq!(tags(&off), tags(&held));
}

#[test]
fn a_comment_answers_the_event_or_its_address_and_names_the_author() {
    let author = person();
    let plain = Subject {
        id: ID.into(),
        key: ID.into(),
        author: author.clone(),
    };
    let e = signed(comment_builder(&plain, "Nice", &[]).unwrap());
    assert_eq!((e.kind, e.content.as_str()), (Kind::TextNote, "Nice"));
    assert_eq!(tags(&e)[0], ["e", ID, "", "root"]);
    assert_eq!(tags(&e)[1], ["p", author.as_str()]);
    let key = format!("34236:{author}:clip");
    let addressed = Subject {
        key: key.clone(),
        ..plain
    };
    let e = signed(comment_builder(&addressed, "Nice", &[]).unwrap());
    assert_eq!(tags(&e)[0], ["a", key.as_str(), "", "root"]);
}

#[test]
fn a_repost_and_a_share_point_at_the_video() {
    let author = person();
    let repost = signed(repost_builder(ID, &author).unwrap());
    assert_eq!(repost.kind, Kind::Repost);
    assert_eq!(tags(&repost)[0], ["e", ID]);
    let share = signed(note_builder("look", ID).unwrap());
    assert_eq!(tags(&share)[0], ["e", ID, "", "mention"]);
}
