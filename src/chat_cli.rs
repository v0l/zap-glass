use std::io::{Read, Write};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use nostr::nips::nip01::Coordinate;
use nostr::nips::nip19::{FromBech32, Nip19};
use serde::Serialize;

use crate::auth::{Auth, parse_secret_key};
use crate::chat::{ChatLog, Item, Scope, Seg, segments};
use crate::chat_net::{self, PublishResult, ReadReport};
use crate::complete::{Suggestion, complete};
use crate::model::RawEvent;
use crate::signer::{LocalSigner, Signer};
use crate::zap::{self, ZapRequestPlan, ZapTarget};

pub struct Stream {
    pub scope: Scope,
    pub relays: Vec<String>,
}

pub fn parse_stream(text: &str, goal: Option<&str>) -> Result<Stream> {
    let text = text.trim().trim_start_matches("nostr:");
    if text.starts_with("naddr1") {
        match Nip19::from_bech32(text).map_err(|e| anyhow!("naddr: {e}"))? {
            Nip19::Coordinate(c) => {
                let scope = Scope::parse(&c.coordinate.to_string(), goal)
                    .ok_or_else(|| anyhow!("that naddr is not a live stream (kind 30311)"))?;
                return Ok(Stream {
                    scope,
                    relays: c.relays.iter().map(|r| r.to_string()).collect(),
                });
            }
            _ => bail!("that is not an naddr"),
        }
    }
    let c = Coordinate::parse(text).map_err(|e| anyhow!("stream: {e}"))?;
    let scope = Scope::parse(&c.to_string(), goal)
        .ok_or_else(|| anyhow!("that coordinate is not a live stream (kind 30311)"))?;
    Ok(Stream {
        scope,
        relays: Vec::new(),
    })
}

pub fn pick_relays(given: &[String], hints: &[String], setting: &[String]) -> Vec<String> {
    if !given.is_empty() {
        given.to_vec()
    } else if !hints.is_empty() {
        hints.to_vec()
    } else {
        setting.to_vec()
    }
}

#[derive(Serialize)]
pub struct ChatOut<'a> {
    pub coordinate: &'a str,
    pub report: &'a ReadReport,
    pub messages: usize,
    pub zaps: usize,
    pub muted: Vec<String>,
    pub raised_msat: u64,
    pub items: Vec<&'a Item>,
    pub published: Vec<PublishResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggestions: Option<Vec<Suggestion>>,
}

pub fn render_item(log: &ChatLog, item: &Item) -> String {
    match item {
        Item::Message(m) => {
            let text: String = segments(&m.content, &m.emoji)
                .iter()
                .map(|s| match s {
                    Seg::Text(t) => t.clone(),
                    Seg::Mention(p) => format!("@{}", log.display_name(p)),
                    Seg::Link(u) => u.clone(),
                    Seg::Emoji { code, .. } => format!(":{code}:"),
                    Seg::Unicode(g) => g.clone(),
                })
                .collect();
            format!("{} {} {}", m.created_at, log.display_name(&m.pubkey), text)
        }
        Item::Zap(z) => format!(
            "{} ZAP {} sats from {} {}",
            z.created_at,
            z.sats(),
            z.sender
                .as_deref()
                .map(|s| log.display_name(s))
                .unwrap_or_else(|| "anonymous".to_string()),
            z.message
        ),
    }
}

pub struct ChatRequest<'a> {
    pub stream: &'a str,
    pub seconds: f64,
    pub relays: &'a [String],
    pub setting_relays: &'a [String],
    pub json: bool,
    pub say: Option<&'a str>,
    pub suggest: Option<&'a str>,
    pub nsec: Option<&'a str>,
    pub publish_wait: Duration,
}

pub fn run_chat(req: ChatRequest, out: &mut dyn Write) -> Result<()> {
    let s = parse_stream(req.stream, None)?;
    let relays = pick_relays(req.relays, &s.relays, req.setting_relays);
    if relays.is_empty() {
        bail!("no relays: pass --relay or set account.relays");
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let mut published = Vec::new();
    if let (Some(text), Some(nsec)) = (req.say, req.nsec) {
        let keys = parse_secret_key(nsec)?;
        let signer = LocalSigner::new(keys);
        let builder = crate::chat::message_builder(&s.scope, text, &[])?;
        published = rt.block_on(async {
            let ev = crate::chat::sign_builder(&signer, builder).await?;
            chat_net::publish(&relays, &ev, req.publish_wait).await
        })?;
    }
    let viewer = match req.nsec {
        Some(n) => Some(parse_secret_key(n)?.public_key().to_hex()),
        None => None,
    };
    let (events, report): (Vec<RawEvent>, ReadReport) = rt.block_on(chat_net::read_for(
        relays.clone(),
        s.scope.clone(),
        viewer,
        req.seconds,
    ))?;
    let mut log = ChatLog::new(s.scope.clone());
    let accepted = log.ingest_all(events.iter());
    tracing::info!(events = events.len(), accepted, "chat read");
    let items = log.visible();
    let messages = items
        .iter()
        .filter(|i| matches!(i, Item::Message(_)))
        .count();
    let zaps = items.len() - messages;
    let suggestions = req.suggest.map(|typed| {
        let found = complete(&log, typed, typed.len()).items;
        tracing::debug!(offered = found.len(), "chat suggestions");
        found
    });
    if req.json {
        let o = ChatOut {
            coordinate: &s.scope.coordinate,
            report: &report,
            messages,
            zaps,
            muted: log.muted().into_iter().collect(),
            raised_msat: log.raised_msat(),
            items: items.clone(),
            published,
            suggestions,
        };
        writeln!(out, "{}", serde_json::to_string_pretty(&o)?)?;
        return Ok(());
    }
    writeln!(out, "stream: {}", s.scope.coordinate)?;
    let ms = |v: Option<u64>| v.map_or("-".to_string(), |v| v.to_string());
    writeln!(
        out,
        "subscribed_ms={} first_message_ms={}",
        report.subscribed_ms,
        ms(report.first_message_ms)
    )?;
    for r in &report.relays {
        writeln!(
            out,
            "relay: {} events={} first_event_ms={} eose_ms={}",
            r.relay,
            r.events,
            ms(r.first_event_ms),
            ms(r.eose_ms)
        )?;
    }
    for p in &published {
        writeln!(
            out,
            "published: kind={} relay={} event={} ok={} millis={} {}",
            p.kind, p.relay, p.event, p.ok, p.millis, p.detail
        )?;
    }
    writeln!(
        out,
        "read {} events in {:.1}s: {messages} messages, {zaps} zaps, {} muted",
        events.len(),
        report.seconds,
        log.muted().len()
    )?;
    for i in &items {
        writeln!(out, "{}", render_item(&log, i))?;
    }
    if let Some(found) = suggestions {
        writeln!(out, "suggestions: {}", found.len())?;
        for s in found {
            writeln!(out, "suggest: {} -> {}", s.label, s.insert)?;
        }
    }
    Ok(())
}

pub struct ZapRequestArgs<'a> {
    pub stream: &'a str,
    pub sats: u64,
    pub comment: &'a str,
    pub lnurl: &'a str,
    pub relays: &'a [String],
    pub setting_relays: &'a [String],
    pub dry_run: bool,
    pub resolve: bool,
    pub json: bool,
    pub timeout: Duration,
    pub auth: Option<&'a Auth>,
    pub signer_timeout: Duration,
}

#[derive(Serialize)]
struct ZapOut {
    plan: ZapRequestPlan,
    request_event: Option<String>,
    invoice: Option<zap::InvoiceInfo>,
    published: Vec<PublishResult>,
}

pub fn run_zap(a: ZapRequestArgs, out: &mut dyn Write) -> Result<()> {
    let s = parse_stream(a.stream, None)?;
    let relays = pick_relays(a.relays, &s.relays, a.setting_relays);
    let host = nostr::key::PublicKey::parse(&s.scope.host)?;
    let target = ZapTarget {
        recipient: host,
        coordinate: Some(Coordinate::parse(&s.scope.coordinate)?),
        event: None,
        pay: a.lnurl.to_string(),
        relays,
    };
    let msat = zap::sats_to_msat(a.sats)?;
    let url = zap::lnurl_url(a.lnurl)?;
    let plan = zap::plan(&target, msat, a.comment, Some(&url));
    if a.dry_run {
        let pay = if a.resolve {
            Some(zap::resolve(a.lnurl, a.timeout)?.1)
        } else {
            None
        };
        if a.json {
            writeln!(out, "{}", serde_json::to_string_pretty(&plan)?)?;
        } else {
            write!(out, "{}", zap::zap_dry_run_text(&plan, pay.as_ref()))?;
        }
        return Ok(());
    }
    let auth = a.auth.ok_or_else(|| anyhow!("sign in first"))?;
    let signer: Box<dyn Signer> = auth.signer(a.signer_timeout)?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let (url, pay) = zap::resolve(a.lnurl, a.timeout)?;
    let plan = zap::plan(&target, msat, a.comment, Some(&url));
    let request = rt.block_on(zap::sign_request(&*signer, &plan, &target))?;
    let published = rt
        .block_on(chat_net::publish(&target.relays, &request, a.timeout))
        .context("publish the zap request")?;
    let invoice = zap::request_invoice(&pay, msat, &request, a.timeout)?;
    let o = ZapOut {
        plan,
        request_event: Some(request.id.to_hex()),
        invoice: Some(invoice),
        published,
    };
    if a.json {
        writeln!(out, "{}", serde_json::to_string_pretty(&o)?)?;
    } else {
        writeln!(
            out,
            "zap request {}",
            o.request_event.clone().unwrap_or_default()
        )?;
        for p in &o.published {
            writeln!(
                out,
                "published: kind={} relay={} ok={} {}",
                p.kind, p.relay, p.ok, p.detail
            )?;
        }
        if let Some(i) = &o.invoice {
            writeln!(
                out,
                "invoice {} sats hash {}\n{}",
                i.amount_msat / 1000,
                i.payment_hash,
                i.bolt11
            )?;
        }
    }
    Ok(())
}

pub fn read_nsec(input: &mut dyn Read) -> Result<String> {
    let mut s = String::new();
    input.read_to_string(&mut s)?;
    Ok(s.trim().to_string())
}
