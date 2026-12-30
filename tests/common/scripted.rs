use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nostr::filter::{Filter, MatchEventOptions};
use nostr::prelude::*;
use tungstenite::{Message, WebSocket};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Manner {
    NeverEnds,
    Ends,
    Hangs,
    Refuses,
    Late(Duration),
}

#[derive(Clone)]
pub struct ScriptedRelay {
    pub url: String,
    pub events: Arc<Mutex<Vec<Event>>>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

fn say(ws: &mut WebSocket<TcpStream>, value: serde_json::Value) -> Option<()> {
    ws.send(Message::text(value.to_string())).ok()
}

fn found(events: &[Event], filter: &Filter) -> Vec<Event> {
    let options = MatchEventOptions::new().nip50(false);
    let mut hits: Vec<Event> = events
        .iter()
        .filter(|e| filter.match_event(e, options))
        .cloned()
        .collect();
    hits.sort_by_key(|e| std::cmp::Reverse(e.created_at));
    hits.truncate(filter.limit.unwrap_or(usize::MAX));
    hits
}

fn refuse(mut stream: TcpStream) -> Option<()> {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).ok()?;
    let asks_limits = String::from_utf8_lossy(&buf[..n]).contains("application/nostr+json");
    let (status, body) = if asks_limits {
        ("200 OK", r#"{"limitation":{"max_subscriptions":1}}"#)
    } else {
        ("503 Service Unavailable", "")
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()
}

fn serve(stream: TcpStream, relay: &ScriptedRelay, manner: Manner) -> Option<()> {
    if manner == Manner::Hangs {
        std::thread::sleep(Duration::from_secs(600));
        return None;
    }
    if manner == Manner::Refuses {
        return refuse(stream);
    }
    let mut ws = tungstenite::accept(stream).ok()?;
    loop {
        let Message::Text(text) = ws.read().ok()? else {
            continue;
        };
        let parts: Vec<serde_json::Value> = serde_json::from_str(&text).ok()?;
        match parts.first()?.as_str()? {
            "REQ" => {
                relay.requests.lock().ok()?.push(text.to_string());
                if let Manner::Late(by) = manner {
                    std::thread::sleep(by);
                }
                for f in &parts[2..] {
                    let filter = Filter::from_json(f.to_string()).ok()?;
                    let events = relay.events.lock().ok()?.clone();
                    for e in found(&events, &filter) {
                        say(&mut ws, serde_json::json!(["EVENT", parts[1], e]))?;
                    }
                }
                if manner == Manner::Ends {
                    say(&mut ws, serde_json::json!(["EOSE", parts[1]]))?;
                }
            }
            "EVENT" => {
                let event = Event::from_json(parts[1].to_string()).ok()?;
                let id = event.id.to_hex();
                relay.events.lock().ok()?.push(event);
                say(&mut ws, serde_json::json!(["OK", id, true, ""]))?;
            }
            _ => {}
        }
    }
}

impl ScriptedRelay {
    pub fn start(events: Vec<Event>, manner: Manner) -> ScriptedRelay {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = ScriptedRelay {
            url: format!("ws://{}", listener.local_addr().unwrap()),
            events: Arc::new(Mutex::new(events)),
            requests: Arc::default(),
        };
        let shared = relay.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let relay = shared.clone();
                std::thread::spawn(move || serve(stream, &relay, manner));
            }
        });
        relay
    }
}
