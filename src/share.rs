use glass_bench::core::flow::Justify;
use glass_bench::core::text_field::{Edit, TextField};
use glass_bench::widgets::{Align, Id, Responses, Tree, Ui};
use nostr::event::{EventId, Kind};
use nostr::key::PublicKey;
use nostr::nips::nip01::Coordinate;
use nostr::nips::nip19::{FromBech32, Nip19Coordinate, Nip19Event, ToBech32};
use nostr::types::url::RelayUrl;

use crate::browse::Video;
use crate::model::Stream;
use crate::{dialog, stream_page};

const WEB_ORIGIN: &str = "https://zap.stream";

pub fn web_host() -> &'static str {
    WEB_ORIGIN.trim_start_matches("https://")
}
const SHARE_ON_X: &str = "https://twitter.com/intent/tweet";
const STREAM_KIND: u16 = 30311;
const TEXT_ROWS: u32 = 7;
const DIALOG_TALLEST_DP: f32 = 350.0;

const ITEMS: [(&str, &str); 2] = [
    ("Broadcast on Nostr", "nostrich"),
    ("Share on X", "twitter"),
];

pub fn menu() -> Id {
    Id::new("share-menu")
}

pub fn item(i: usize) -> Id {
    Id::new("share-item").index(i as u32)
}

pub fn compose() -> Id {
    Id::new("share-dialog")
}

pub fn close() -> Id {
    Id::new("share-close")
}

pub fn text() -> Id {
    Id::new("share-text")
}

pub fn send() -> Id {
    Id::new("share-send")
}

fn scroll() -> Id {
    Id::new("share-scroll")
}

fn address(stream: &Stream) -> Option<(Coordinate, String)> {
    let author = PublicKey::parse(&stream.author).ok()?;
    let coordinate = Coordinate::new(Kind::from(STREAM_KIND), author).identifier(&stream.d);
    let relays: Vec<RelayUrl> = stream
        .relays
        .iter()
        .filter_map(|r| RelayUrl::parse(r).ok())
        .collect();
    let naddr = Nip19Coordinate::new(coordinate.clone(), relays)
        .to_bech32()
        .ok()?;
    Some((coordinate, naddr))
}

pub fn naddr(stream: &Stream) -> Option<String> {
    address(stream).map(|(_, naddr)| naddr)
}

pub fn chat_url(stream: &Stream) -> Option<String> {
    Some(format!("{WEB_ORIGIN}/chat/{}?chat=true", naddr(stream)?))
}

pub fn parse_naddr(text: &str) -> Option<(String, Vec<String>)> {
    let text = text.trim();
    let text = text.strip_prefix("nostr:").unwrap_or(text);
    let at = Nip19Coordinate::from_bech32(text).ok()?;
    let relays = at.relays.iter().map(ToString::to_string).collect();
    Some((at.coordinate.to_string(), relays))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareIntent {
    Broadcast {
        text: String,
        coordinate: String,
        relays: Vec<String>,
    },
    OpenLink(String),
}

#[derive(Debug, Clone)]
pub struct Target {
    pub link: String,
    pub message: String,
    pub coordinate: String,
    pub relays: Vec<String>,
}

impl Target {
    pub fn of(stream: &Stream, viewer: Option<&str>) -> Option<Target> {
        let host = PublicKey::parse(&stream.host).ok()?;
        let (coordinate, naddr) = address(stream)?;
        Target::new(
            naddr,
            &host,
            viewer,
            &coordinate.to_string(),
            stream.relays.clone(),
        )
    }

    pub fn of_video(video: &Video, viewer: Option<&str>) -> Option<Target> {
        let author = PublicKey::parse(&video.host).ok()?;
        let link = match Coordinate::parse(&video.key) {
            Ok(at) => Nip19Coordinate::new(at, []).to_bech32().ok()?,
            Err(_) => Nip19Event::new(EventId::parse(&video.id).ok()?)
                .author(author)
                .kind(Kind::from(video.kind))
                .to_bech32()
                .ok()?,
        };
        Target::new(link, &author, viewer, &video.key, Vec::new())
    }

    fn new(
        code: String,
        host: &PublicKey,
        viewer: Option<&str>,
        coordinate: &str,
        relays: Vec<String>,
    ) -> Option<Target> {
        let link = format!("{WEB_ORIGIN}/{code}");
        let message = if viewer == Some(host.to_hex().as_str()) {
            format!("Come check out my stream on zap.stream!\n\n{link}\n\n")
        } else {
            let npub = host.to_bech32().ok()?;
            format!("Come check out nostr:{npub} stream on zap.stream!\n\n{link}")
        };
        Some(Target {
            link,
            message,
            coordinate: coordinate.to_string(),
            relays,
        })
    }

    pub fn x_link(&self) -> String {
        let mut url = url::Url::parse(SHARE_ON_X).expect("a constant url");
        url.query_pairs_mut()
            .append_pair("text", &self.message)
            .append_pair("via", "zap_stream");
        url.into()
    }
}

#[derive(Default)]
pub struct Share {
    pub menu: bool,
    pub compose: bool,
    pub intents: Vec<ShareIntent>,
    pub fill: Vec<(Id, String)>,
}

impl Share {
    pub fn handle(&mut self, r: &Responses, message: &str, target: Option<Target>) {
        if r.clicked(stream_page::share()) {
            self.menu = !self.menu;
        }
        if r.cancelled(menu()) {
            self.menu = false;
        }
        if r.clicked(close()) || r.cancelled(compose()) {
            self.compose = false;
        }
        let Some(target) = target else {
            return;
        };
        if r.clicked(item(0)) {
            self.open_compose(&target);
        }
        if r.clicked(item(1)) {
            self.menu = false;
            self.intents.push(ShareIntent::OpenLink(target.x_link()));
        }
        if self.compose && r.clicked(send()) && !message.trim().is_empty() {
            self.compose = false;
            self.intents.push(ShareIntent::Broadcast {
                text: message.to_string(),
                coordinate: target.coordinate,
                relays: target.relays,
            });
        }
    }

    pub fn take_fill(&mut self, ui: &mut Ui) {
        for (id, text) in std::mem::take(&mut self.fill) {
            let field = ui.field_mut(id);
            *field = TextField::new(usize::MAX).multiline();
            field.set_text(&text);
            field.apply(Edit::SelectAll);
            field.apply(Edit::Left {
                word: false,
                extend: false,
            });
        }
    }

    pub fn open_compose(&mut self, target: &Target) {
        self.menu = false;
        self.compose = true;
        self.fill.push((text(), target.message.clone()));
    }

    pub fn build(&self, t: &mut Tree) {
        if self.menu && t.find(stream_page::share()).is_some() {
            t.menu(menu(), stream_page::share());
            t.col()
                .part("share_menu")
                .align(Align::Stretch)
                .named("menu.1");
            for (i, (label, icon)) in ITEMS.iter().enumerate() {
                t.row()
                    .part("menu_item")
                    .align(Align::Center)
                    .id(item(i))
                    .focusable()
                    .named(&format!("menu.item.{i}"));
                t.svg("menu_icon", icon);
                t.text("menu_text", label)
                    .named(&format!("menu.item.{i}.text"));
                t.end();
            }
            t.end();
            t.end();
        }
        if !self.compose {
            return;
        }
        let frame = dialog::Frame {
            id: compose(),
            kind: dialog::Kind::Closable(close()),
            scroll: scroll(),
            title: "Share",
            title_part: "dialog_heading_text",
            icon: None,
            tallest_dp: DIALOG_TALLEST_DP,
        };
        dialog::dialog(t, frame, |t| {
            t.col().part("dialog_compose").align(Align::Stretch);
            t.field(text(), "")
                .part("dialog_compose_field")
                .surface_none()
                .multiline(TEXT_ROWS);
            t.end();
            t.row()
                .part("dialog_secondary")
                .id(send())
                .focusable()
                .align(Align::Center)
                .justify(Justify::Center);
            t.text("dialog_secondary_text", "Send");
            t.end();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{RawEvent, streams_from};

    fn stream() -> Stream {
        let key = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
        let events = [RawEvent {
            id: String::new(),
            kind: 30311,
            pubkey: key.to_string(),
            created_at: 1,
            content: String::new(),
            sig: String::new(),
            tags: vec![vec!["d".to_string(), "show".to_string()]],
        }];
        streams_from(&events).remove(0)
    }

    #[test]
    fn the_share_message_links_the_stream_and_names_another_host() {
        let other = Target::of(&stream(), None).unwrap();
        assert!(other.link.starts_with("https://zap.stream/naddr1"));
        assert!(other.message.starts_with("Come check out nostr:npub1"));
        assert!(other.message.ends_with(&other.link));
        let own = Target::of(&stream(), Some(&stream().host)).unwrap();
        assert!(own.message.starts_with("Come check out my stream"));
        assert!(
            own.x_link()
                .starts_with("https://twitter.com/intent/tweet?text=Come")
        );
        assert!(own.x_link().ends_with("&via=zap_stream"));
    }
}
