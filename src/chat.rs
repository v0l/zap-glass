use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::str::FromStr;

use lightning_invoice::Bolt11Invoice;
use linkify::{LinkFinder, LinkKind};
use nostr::event::Event;
use nostr::key::PublicKey;
use nostr::nips::nip19::{FromBech32, Nip19};
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::model::{RawEvent, Stream};

pub const CHAT_KIND: u16 = 1311;
pub const REACTION_KIND: u16 = 7;
pub const PACK_KIND: u16 = 30030;
pub const EMOJI_LIST_KIND: u16 = 10030;
pub const MUTE_KIND: u16 = 10000;
pub const ZAP_REQUEST_KIND: u16 = 9734;
pub const ZAP_RECEIPT_KIND: u16 = 9735;
pub const GOAL_KIND: u16 = 9041;
pub const WEB_APP_CHAT_LIMIT_ROWS: usize = 200;
pub const BIG_ZAP_SATS: u64 = 50_000;
pub const LIVE_EVENT_KIND: u16 = crate::model::LIVE_EVENT_KIND;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Message {
    pub id: String,
    pub created_at: u64,
    pub pubkey: String,
    pub content: String,
    pub emoji: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Zap {
    pub id: String,
    pub created_at: u64,
    pub sender: Option<String>,
    pub recipient: String,
    pub amount_msat: u64,
    pub message: String,
    pub goal: bool,
}

impl Zap {
    pub fn sats(&self) -> u64 {
        self.amount_msat / 1000
    }

    pub fn big(&self) -> bool {
        self.sats() >= BIG_ZAP_SATS
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Item {
    Message(Message),
    Zap(Zap),
}

impl Item {
    pub fn id(&self) -> &str {
        match self {
            Item::Message(m) => &m.id,
            Item::Zap(z) => &z.id,
        }
    }

    pub fn created_at(&self) -> u64 {
        match self {
            Item::Message(m) => m.created_at,
            Item::Zap(z) => z.created_at,
        }
    }

    pub fn sender(&self) -> Option<&str> {
        match self {
            Item::Message(m) => Some(&m.pubkey),
            Item::Zap(z) => z.sender.as_deref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub coordinate: String,
    pub host: String,
    pub goal: Option<String>,
}

impl Scope {
    pub fn of(s: &Stream) -> Scope {
        Scope {
            coordinate: format!("{LIVE_EVENT_KIND}:{}:{}", s.author, s.d),
            host: s.host.clone(),
            goal: s.goal.clone(),
        }
    }

    pub fn parse(coordinate: &str, goal: Option<&str>) -> Option<Scope> {
        let mut parts = coordinate.splitn(3, ':');
        let kind = parts.next()?;
        let author = parts.next()?;
        parts.next()?;
        (kind == LIVE_EVENT_KIND.to_string() && author.len() == 64).then(|| Scope {
            coordinate: coordinate.to_string(),
            host: author.to_string(),
            goal: goal.map(str::to_string),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Goal {
    pub id: String,
    pub target_msat: u64,
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Sending,
    Sent,
    Failed,
}

#[derive(Clone, Debug, Default)]
pub struct ChatLog {
    scope: Option<Scope>,
    delivery: HashMap<String, Delivery>,
    items: Vec<Item>,
    ids: HashSet<String>,
    reactions: HashMap<String, BTreeMap<String, BTreeSet<String>>>,
    reaction_ids: HashSet<String>,
    mutes: HashMap<String, (u64, BTreeSet<String>)>,
    pub own_mutes: BTreeSet<String>,
    goal: Option<Goal>,
    goal_raised_msat: u64,
    goal_zap_ids: HashSet<String>,
    people: HashMap<String, (u64, Person)>,
    packs: HashMap<String, (u64, Vec<(String, String)>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Person {
    pub name: String,
    pub username: Option<String>,
    pub nip05: Option<String>,
    pub picture: Option<String>,
    pub lud16: Option<String>,
    pub banner: Option<String>,
    pub about: Option<String>,
    pub website: Option<String>,
}

fn tag_value<'a>(e: &'a RawEvent, name: &str) -> Option<&'a str> {
    e.tags
        .iter()
        .find(|t| t.len() > 1 && t[0] == name)
        .map(|t| t[1].as_str())
}

pub fn safe_image_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "http"
            && matches!(
                u.host_str(),
                Some("127.0.0.1") | Some("localhost") | Some("[::1]")
            )
    })
}

fn emoji_tags(e: &RawEvent) -> Vec<(String, String)> {
    e.tags
        .iter()
        .filter(|t| t.len() > 2 && t[0] == "emoji" && safe_image_url(&t[2]))
        .map(|t| (t[1].clone(), t[2].clone()))
        .collect()
}

pub fn request_amount_msat(receipt: &RawEvent) -> Option<u64> {
    let description = tag_value(receipt, "description")?;
    let request: serde_json::Value = serde_json::from_str(description).ok()?;
    request["tags"]
        .as_array()?
        .iter()
        .find(|t| t.get(0).and_then(serde_json::Value::as_str) == Some("amount"))?
        .get(1)?
        .as_str()?
        .parse()
        .ok()
}

pub fn is_receipt(e: &RawEvent) -> bool {
    e.kind == ZAP_RECEIPT_KIND
}

pub fn zap_total_sats(receipts: &[RawEvent]) -> u64 {
    let mut seen: HashSet<&str> = HashSet::new();
    let msat = receipts
        .iter()
        .filter(|r| seen.insert(r.id.as_str()))
        .filter_map(parse_zap)
        .fold(0u64, |sum, z| sum.saturating_add(z.amount_msat));
    msat / 1000
}

pub fn parse_zap(e: &RawEvent) -> Option<Zap> {
    if e.kind != ZAP_RECEIPT_KIND {
        return None;
    }
    let description = tag_value(e, "description")?;
    let request = Event::from_json(description).ok()?;
    if request.kind.as_u16() != ZAP_REQUEST_KIND || request.verify().is_err() {
        return None;
    }
    let request_p = request
        .tags
        .iter()
        .find(|t| t.as_slice().first().map(String::as_str) == Some("p"))
        .and_then(|t| t.as_slice().get(1).cloned())?;
    let recipient = tag_value(e, "p")?;
    if recipient != request_p {
        return None;
    }
    let requested = request_amount_msat(e);
    let invoiced = tag_value(e, "bolt11")
        .and_then(|b| Bolt11Invoice::from_str(b).ok())
        .and_then(|i| i.amount_milli_satoshis());
    let amount_msat = match (invoiced, requested) {
        (Some(a), Some(b)) if a != b => return None,
        (Some(a), _) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    if amount_msat == 0 {
        return None;
    }
    let anon = request
        .tags
        .iter()
        .any(|t| t.as_slice().first().map(String::as_str) == Some("anon"));
    Some(Zap {
        id: e.id.clone(),
        created_at: e.created_at,
        sender: (!anon).then(|| request.pubkey.to_hex()),
        recipient: recipient.to_string(),
        amount_msat,
        message: request.content.clone(),
        goal: false,
    })
}

pub fn parse_person(e: &RawEvent) -> Option<Person> {
    if e.kind != 0 {
        return None;
    }
    let m = nostr::nips::nip01::Metadata::from_json(&e.content).ok()?;
    let name = m
        .display_name
        .filter(|n| !n.trim().is_empty())
        .or_else(|| m.name.clone())
        .unwrap_or_default();
    Some(Person {
        name,
        username: m.name,
        nip05: m.nip05,
        picture: m.picture.filter(|p| safe_image_url(p)),
        lud16: m.lud16,
        banner: m.banner.filter(|p| safe_image_url(p)),
        about: m.about.filter(|a| !a.trim().is_empty()),
        website: m.website.filter(|w| !w.trim().is_empty()),
    })
}

pub fn parse_goal(e: &RawEvent) -> Option<Goal> {
    if e.kind != GOAL_KIND {
        return None;
    }
    Some(Goal {
        id: e.id.clone(),
        target_msat: tag_value(e, "amount")?.parse().ok()?,
        description: e.content.clone(),
    })
}

impl ChatLog {
    pub fn new(scope: Scope) -> ChatLog {
        ChatLog {
            scope: Some(scope),
            ..ChatLog::default()
        }
    }

    pub fn scope(&self) -> Option<&Scope> {
        self.scope.as_ref()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn goal(&self) -> Option<&Goal> {
        self.goal.as_ref()
    }

    pub fn raised_msat(&self) -> u64 {
        self.goal_raised_msat
    }

    pub fn goal_progress(&self) -> Option<f32> {
        let g = self.goal.as_ref()?;
        (g.target_msat > 0)
            .then(|| (self.goal_raised_msat as f64 / g.target_msat as f64).min(1.0) as f32)
    }

    pub fn muted(&self) -> BTreeSet<String> {
        self.mutes
            .values()
            .flat_map(|(_, s)| s.iter().cloned())
            .chain(self.own_mutes.iter().cloned())
            .collect()
    }

    pub fn is_muted(&self, pubkey: &str) -> bool {
        self.own_mutes.contains(pubkey) || self.mutes.values().any(|(_, s)| s.contains(pubkey))
    }

    pub fn visible(&self) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|i| i.sender().is_none_or(|s| !self.is_muted(s)))
            .collect()
    }

    pub fn all(&self) -> &[Item] {
        &self.items
    }

    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.visible().into_iter().filter_map(|i| match i {
            Item::Message(m) => Some(m),
            Item::Zap(_) => None,
        })
    }

    pub fn zaps(&self) -> impl Iterator<Item = &Zap> {
        self.visible().into_iter().filter_map(|i| match i {
            Item::Zap(z) => Some(z),
            Item::Message(_) => None,
        })
    }

    pub fn top_chatters(&self) -> Vec<(String, u64)> {
        let mut totals: Vec<(String, u64)> = Vec::new();
        for m in self.messages() {
            match totals.iter_mut().find(|t| t.0 == m.pubkey) {
                Some(t) => t.1 += 1,
                None => totals.push((m.pubkey.clone(), 1)),
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        totals
    }

    pub fn top_zappers(&self) -> Vec<(Option<String>, u64)> {
        let mut totals: Vec<(Option<String>, u64)> = Vec::new();
        let zaps: Vec<&Zap> = self.zaps().collect();
        for z in zaps.into_iter().rev() {
            match totals.iter_mut().find(|t| t.0 == z.sender) {
                Some(t) => t.1 += z.sats(),
                None => totals.push((z.sender.clone(), z.sats())),
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        totals
    }

    pub fn reactions_for(&self, id: &str) -> Vec<(String, usize)> {
        self.reactions
            .get(id)
            .map(|m| {
                m.iter()
                    .filter(|(_, who)| who.iter().any(|w| !self.is_muted(w)))
                    .map(|(c, who)| (c.clone(), who.iter().filter(|w| !self.is_muted(w)).count()))
                    .take(WEB_APP_CHAT_LIMIT_ROWS)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn set_mutes(&mut self, e: &RawEvent) -> bool {
        if e.kind != MUTE_KIND {
            return false;
        }
        if self
            .mutes
            .get(&e.pubkey)
            .is_some_and(|(at, _)| *at >= e.created_at)
        {
            return false;
        }
        let set = e
            .tags
            .iter()
            .filter(|t| t.len() > 1 && t[0] == "p")
            .map(|t| t[1].clone())
            .collect();
        self.mutes.insert(e.pubkey.clone(), (e.created_at, set));
        true
    }

    fn insert(&mut self, item: Item) -> bool {
        if !self.ids.insert(item.id().to_string()) {
            return false;
        }
        let key = (item.created_at(), item.id().to_string());
        let at = self
            .items
            .partition_point(|i| (i.created_at(), i.id().to_string()) < key);
        self.items.insert(at, item);
        true
    }

    fn count_goal_zap(&mut self, z: &Zap) {
        if self.goal_zap_ids.insert(z.id.clone()) {
            self.goal_raised_msat += z.amount_msat;
        }
    }

    pub fn echo(&mut self, e: &RawEvent) {
        if self.ingest(e) {
            self.delivery.insert(e.id.clone(), Delivery::Sending);
        }
    }

    pub fn resign(&mut self, was: &str, e: &RawEvent) {
        if self.delivery.remove(was).is_some() {
            self.items.retain(|i| i.id() != was);
            self.ids.remove(was);
            self.echo(e);
        }
    }

    pub fn delivered(&mut self, id: &str, state: Delivery) {
        if let Some(d) = self.delivery.get_mut(id) {
            *d = state;
        }
    }

    pub fn delivery(&self, id: &str) -> Option<Delivery> {
        self.delivery.get(id).copied()
    }

    pub fn ingest(&mut self, e: &RawEvent) -> bool {
        let Some(scope) = self.scope.clone() else {
            return false;
        };
        match e.kind {
            CHAT_KIND => {
                if tag_value(e, "a") != Some(scope.coordinate.as_str()) {
                    return false;
                }
                self.insert(Item::Message(Message {
                    id: e.id.clone(),
                    created_at: e.created_at,
                    pubkey: e.pubkey.clone(),
                    content: e.content.clone(),
                    emoji: emoji_tags(e),
                }))
            }
            ZAP_RECEIPT_KIND => {
                let for_stream = tag_value(e, "a") == Some(scope.coordinate.as_str());
                let for_goal = scope.goal.is_some() && tag_value(e, "e") == scope.goal.as_deref();
                if !for_stream && !for_goal {
                    return false;
                }
                let Some(mut z) = parse_zap(e) else {
                    return false;
                };
                z.goal = for_goal;
                if for_goal {
                    self.count_goal_zap(&z);
                }
                self.insert(Item::Zap(z))
            }
            REACTION_KIND => {
                let Some(target) = tag_value(e, "e") else {
                    return false;
                };
                if !self.reaction_ids.insert(e.id.clone()) {
                    return false;
                }
                let content = match e.content.as_str() {
                    "" | "+" => "+".to_string(),
                    other => other.to_string(),
                };
                self.reactions
                    .entry(target.to_string())
                    .or_default()
                    .entry(content)
                    .or_default()
                    .insert(e.pubkey.clone())
            }
            MUTE_KIND => self.set_mutes(e),
            0 => self.set_person(e),
            PACK_KIND | EMOJI_LIST_KIND => self.set_pack(e),
            GOAL_KIND => {
                if scope.goal.as_deref() != Some(e.id.as_str()) {
                    return false;
                }
                match parse_goal(e) {
                    Some(g) => {
                        self.goal = Some(g);
                        true
                    }
                    None => false,
                }
            }
            _ => false,
        }
    }

    pub fn emoji_pool(&self) -> Vec<(String, String)> {
        let mut seen = BTreeSet::new();
        let mut packs: Vec<_> = self.packs.iter().collect();
        packs.sort_by(|a, b| a.0.cmp(b.0));
        packs
            .into_iter()
            .flat_map(|(_, (_, v))| v.iter().cloned())
            .filter(|(n, _)| seen.insert(n.clone()))
            .collect()
    }

    fn set_pack(&mut self, e: &RawEvent) -> bool {
        let key = format!(
            "{}:{}:{}",
            e.kind,
            e.pubkey,
            tag_value(e, "d").unwrap_or_default()
        );
        if self
            .packs
            .get(&key)
            .is_some_and(|(at, _)| *at >= e.created_at)
        {
            return false;
        }
        self.packs.insert(key, (e.created_at, emoji_tags(e)));
        true
    }

    pub fn people(&self) -> impl Iterator<Item = (&str, &Person)> {
        self.people.iter().map(|(k, (_, p))| (k.as_str(), p))
    }

    pub fn person(&self, pubkey: &str) -> Option<&Person> {
        self.people.get(pubkey).map(|(_, p)| p)
    }

    pub fn display_name(&self, pubkey: &str) -> String {
        self.person(pubkey)
            .and_then(|p| {
                [p.username.as_deref(), Some(p.name.as_str())]
                    .into_iter()
                    .flatten()
                    .find(|n| !n.trim().is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| crate::browse::short_npub(pubkey))
    }

    fn set_person(&mut self, e: &RawEvent) -> bool {
        if self
            .people
            .get(&e.pubkey)
            .is_some_and(|(at, _)| *at >= e.created_at)
        {
            return false;
        }
        let Some(person) = parse_person(e) else {
            return false;
        };
        self.people.insert(e.pubkey.clone(), (e.created_at, person));
        true
    }

    pub fn ingest_all<'a>(&mut self, events: impl IntoIterator<Item = &'a RawEvent>) -> usize {
        events.into_iter().filter(|e| self.ingest(e)).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seg {
    Text(String),
    Mention(String),
    Link(String),
    Emoji { code: String, url: String },
    Unicode(String),
}

fn is_shortcode_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn mention_at(token: &str) -> Option<(String, usize)> {
    let body = token.strip_prefix("nostr:")?;
    let end = body
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(body.len());
    let key = match Nip19::from_bech32(&body[..end]).ok()? {
        Nip19::Pubkey(p) => p.to_hex(),
        Nip19::Profile(p) => p.public_key.to_hex(),
        _ => return None,
    };
    Some((key, "nostr:".len() + end))
}

pub fn picture_of(person: Option<&Person>, pubkey: &str) -> String {
    person
        .and_then(|p| p.picture.clone())
        .unwrap_or_else(|| format!("https://nostr-rs-api.v0l.io/avatar/robots/{pubkey}.webp"))
}

fn push_text(out: &mut Vec<Seg>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Seg::Text(t)) = out.last_mut() {
        t.push_str(s);
    } else {
        out.push(Seg::Text(s.to_string()));
    }
}

fn scan_token(token: &str, emoji: &[(String, String)], out: &mut Vec<Seg>) {
    if let Some(at) = token.find("nostr:")
        && let Some((mention, len)) = mention_at(&token[at..])
    {
        push_text(out, &token[..at]);
        out.push(Seg::Mention(mention));
        push_text(out, &token[at + len..]);
        return;
    }
    let finder = {
        let mut f = LinkFinder::new();
        f.kinds(&[LinkKind::Url]);
        f
    };
    if let Some(link) = finder.links(token).next() {
        push_text(out, &token[..link.start()]);
        out.push(Seg::Link(link.as_str().to_string()));
        push_text(out, &token[link.end()..]);
        return;
    }
    let mut rest = token;
    while let Some(open) = rest.find(':') {
        let after = &rest[open + 1..];
        let len = after
            .find(|c: char| !is_shortcode_char(c))
            .unwrap_or(after.len());
        let name = &after[..len];
        let closed = after[len..].starts_with(':');
        let url = emoji
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, u)| u.clone());
        if closed && !name.is_empty() && url.is_some() {
            push_unicode(out, &rest[..open]);
            out.push(Seg::Emoji {
                code: name.to_string(),
                url: url.unwrap_or_default(),
            });
            rest = &after[len + 1..];
        } else {
            push_unicode(out, &rest[..open + 1]);
            rest = after;
        }
    }
    push_unicode(out, rest);
}

fn push_unicode(out: &mut Vec<Seg>, s: &str) {
    let mut plain = String::new();
    for g in s.graphemes(true) {
        if emojis::get(g).is_some() {
            push_text(out, &plain);
            plain.clear();
            out.push(Seg::Unicode(g.to_string()));
        } else {
            plain.push_str(g);
        }
    }
    push_text(out, &plain);
}

pub fn segments(content: &str, emoji: &[(String, String)]) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut Vec<Seg>| {
        if !token.is_empty() {
            scan_token(token, emoji, out);
            token.clear();
        }
    };
    for c in content.chars() {
        if c.is_whitespace() {
            flush(&mut token, &mut out);
            push_text(&mut out, &c.to_string());
        } else {
            token.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

pub fn format_sats(sats: u64) -> String {
    crate::browse::short_sats(sats, 2)
}

pub fn format_zap_sats(sats: u64) -> String {
    for (unit, suffix) in [(1_000_000_000, "G"), (1_000_000, "M"), (1_000, "K")] {
        if sats >= unit && sats >= 2_000 && sats.is_multiple_of(unit) {
            return format!("{}{suffix}", sats / unit);
        }
    }
    sats.to_string()
}

pub fn parse_pubkey(text: &str) -> Option<PublicKey> {
    PublicKey::parse(text).ok()
}

pub fn sample_scope() -> Scope {
    Scope {
        coordinate: format!("{LIVE_EVENT_KIND}:{}:sample", "1".repeat(64)),
        host: "1".repeat(64),
        goal: None,
    }
}

pub fn sample_events(scope: &Scope) -> Vec<RawEvent> {
    use nostr::event::{EventBuilder, FinalizeEvent, Kind, Tag};
    use nostr::key::Keys;
    use nostr::nips::nip57::ZapRequestData;
    use nostr::types::RelayUrl;
    let keys: Vec<Keys> = (0..4).map(|_| Keys::generate()).collect();
    let sign = |b: EventBuilder, k: &Keys, at: u64| -> RawEvent {
        let e = b
            .custom_created_at(nostr::types::Timestamp::from_secs(at))
            .finalize(k)
            .expect("sample event signs");
        crate::fetch::raw(&e)
    };
    let a = Tag::parse(["a", scope.coordinate.as_str()]).expect("tag");
    let msg = |text: &str| EventBuilder::new(Kind::Custom(CHAT_KIND), text).tag(a.clone());
    let profile = |name: &str| {
        EventBuilder::new(
            Kind::Metadata,
            format!(
                "{{\"display_name\":{}}}",
                serde_json::to_string(name).expect("json")
            ),
        )
    };
    let mut out = vec![
        sign(profile("Ada"), &keys[0], 1000),
        sign(
            profile("A very long display name that keeps going past the edge of any chat column"),
            &keys[1],
            1000,
        ),
        sign(profile("Bo"), &keys[2], 1000),
        sign(msg("hello chat"), &keys[0], 1001),
        sign(
            msg(
                "This is a long message that has to wrap across several lines of the chat column without ever running under the composer or the row below it, and it keeps going to be sure https://zap.stream/some/very/long/link/path/that/does/not/break",
            ),
            &keys[1],
            1002,
        ),
        sign(msg("\u{1F389}\u{1F389}\u{1F389}"), &keys[2], 1003),
        sign(msg("nice one :soon:"), &keys[0], 1004),
    ];
    let request = ZapRequestData::new(
        keys[3].public_key(),
        [RelayUrl::parse("wss://relay.example.com").expect("relay")],
    )
    .message("great stream, keep it up")
    .amount(21_000_000);
    let request = {
        use nostr::event::IntoEventBuilder;
        request
            .into_event_builder()
            .finalize(&keys[1])
            .expect("request signs")
    };
    let receipt = EventBuilder::new(Kind::ZapReceipt, "").tags([
        Tag::parse(["p", keys[3].public_key().to_hex().as_str()]).expect("tag"),
        a.clone(),
        Tag::parse(["description", request.as_json().as_str()]).expect("tag"),
    ]);
    out.push(sign(receipt, &keys[3], 1005));
    let pack = EventBuilder::new(Kind::Custom(PACK_KIND), "").tags(
        [
            ["d", "sample"].as_slice(),
            &["emoji", "soon", "https://example.com/soon.png"],
            &["emoji", "sob", "https://example.com/sob.png"],
        ]
        .map(|t| Tag::parse(t.iter().copied()).expect("tag")),
    );
    out.push(sign(pack, &keys[0], 1006));
    out
}

fn link_mentions(content: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut mentioned: Vec<String> = Vec::new();
    let mut rest = content;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let len = rest
            .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
            .unwrap_or(rest.len());
        let pubkey = match Nip19::from_bech32(&rest[..len]) {
            Ok(Nip19::Pubkey(p)) => Some(p.to_hex()),
            Ok(Nip19::Profile(p)) => Some(p.public_key.to_hex()),
            Ok(Nip19::EventId(_) | Nip19::Event(_) | Nip19::Coordinate(_)) => None,
            _ => {
                out.push('@');
                continue;
            }
        };
        if let Some(p) = pubkey
            && !mentioned.contains(&p)
        {
            mentioned.push(p);
        }
        out.push_str("nostr:");
    }
    out.push_str(rest);
    (out, mentioned)
}

pub fn message_builder(
    scope: &Scope,
    content: &str,
    emoji: &[(String, String)],
) -> anyhow::Result<nostr::event::EventBuilder> {
    let root = nostr::event::Tag::parse(["a", scope.coordinate.as_str(), "", "root"])?;
    let kind = nostr::event::Kind::Custom(CHAT_KIND);
    text_builder(kind, vec![root], content, emoji)
}

pub fn comment_builder(
    about: &crate::talk::Subject,
    content: &str,
    emoji: &[(String, String)],
) -> anyhow::Result<nostr::event::EventBuilder> {
    let (letter, target) = match about.address() {
        Some(address) => ("a", address),
        None => ("e", about.id.as_str()),
    };
    let tags = vec![
        nostr::event::Tag::parse([letter, target, "", "root"])?,
        nostr::event::Tag::parse(["p", about.author.as_str()])?,
    ];
    text_builder(nostr::event::Kind::TextNote, tags, content, emoji)
}

fn text_builder(
    kind: nostr::event::Kind,
    mut tags: Vec<nostr::event::Tag>,
    content: &str,
    emoji: &[(String, String)],
) -> anyhow::Result<nostr::event::EventBuilder> {
    let opts = nostr::parser::NostrParserOptions::disable_all()
        .hashtags(true)
        .urls(true);
    let mut seen: Vec<String> = Vec::new();
    for token in nostr::parser::NostrParser::new().parse(content).opts(opts) {
        if let nostr::parser::Token::Hashtag(h) = token {
            let lower = h.to_lowercase();
            if !seen.contains(&lower) {
                seen.push(lower);
            }
        }
    }
    for hashtag in seen {
        tags.push(nostr::event::Tag::hashtag(hashtag));
    }
    let (content, mentioned) = link_mentions(content);
    for pubkey in mentioned {
        tags.push(nostr::event::Tag::parse(["p", pubkey.as_str()])?);
    }
    for (name, url) in emoji {
        if content.contains(&format!(":{name}:")) {
            tags.push(nostr::event::Tag::parse([
                "emoji",
                name.as_str(),
                url.as_str(),
            ])?);
        }
    }
    Ok(nostr::event::EventBuilder::new(kind, content).tags(tags))
}

pub fn repost_builder(id: &str, author: &str) -> anyhow::Result<nostr::event::EventBuilder> {
    let tags = [
        nostr::event::Tag::parse(["e", id])?,
        nostr::event::Tag::parse(["p", author])?,
    ];
    Ok(nostr::event::EventBuilder::new(nostr::event::Kind::Repost, "").tags(tags))
}

pub fn follow_builder(
    held: Option<&Event>,
    key: &str,
    on: bool,
) -> anyhow::Result<nostr::event::EventBuilder> {
    crate::lists::contact_builder(held, &[], key, on)
}

pub fn reaction_builder(
    target_id: &str,
    target_author: &str,
    content: &str,
    emoji: &[(String, String)],
) -> anyhow::Result<nostr::event::EventBuilder> {
    let mut tags = vec![
        nostr::event::Tag::parse(["e", target_id])?,
        nostr::event::Tag::parse(["p", target_author])?,
    ];
    for (name, url) in emoji {
        if content == format!(":{name}:") {
            tags.push(nostr::event::Tag::parse([
                "emoji",
                name.as_str(),
                url.as_str(),
            ])?);
        }
    }
    Ok(nostr::event::EventBuilder::new(nostr::event::Kind::Reaction, content).tags(tags))
}

pub fn note_builder(content: &str, target: &str) -> anyhow::Result<nostr::event::EventBuilder> {
    let letter = if target.contains(':') { "a" } else { "e" };
    let mention = nostr::event::Tag::parse([letter, target, "", "mention"])?;
    Ok(nostr::event::EventBuilder::new(nostr::event::Kind::TextNote, content).tags([mention]))
}

pub async fn sign_builder(
    signer: &dyn crate::signer::Signer,
    builder: nostr::event::EventBuilder,
) -> anyhow::Result<Event> {
    use nostr::event::FinalizeUnsignedEvent;
    let public = signer.public_key().await?;
    signer.sign_event(builder.finalize_unsigned(public)).await
}
