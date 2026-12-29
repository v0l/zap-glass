use std::str::FromStr;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use lightning_invoice::Bolt11Invoice;
use lnurl::api::LnUrlResponse;
use lnurl::lightning_address::LightningAddress;
use lnurl::lnurl::LnUrl;
use lnurl::pay::PayResponse;
use lnurl::{BlockingClient, Builder};
use nostr::event::{Event, EventBuilder, EventId, FinalizeUnsignedEvent, IntoEventBuilder};
use nostr::key::PublicKey;
use nostr::nips::nip01::Coordinate;
use nostr::nips::nip47::{NostrWalletConnectUri, PayInvoiceRequest};
use nostr::nips::nip57::ZapRequestData;
use nostr::types::RelayUrl;
use serde::Serialize;

use crate::signer::Signer;

pub const WEB_APP_SATS_PRESETS: [u64; 15] = [
    21, 69, 121, 420, 1_000, 2_100, 4_200, 10_000, 21_000, 42_000, 69_000, 100_000, 210_000,
    500_000, 1_000_000,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZapRequestPlan {
    pub recipient: String,
    pub coordinate: Option<String>,
    pub amount_msat: u64,
    pub message: String,
    pub relays: Vec<String>,
    pub lnurl: Option<String>,
    pub kind: u16,
}

#[derive(Clone, Debug)]
pub struct ZapTarget {
    pub recipient: PublicKey,
    pub coordinate: Option<Coordinate>,
    pub event: Option<EventId>,
    pub pay: String,
    pub relays: Vec<String>,
}

pub fn sats_to_msat(sats: u64) -> Result<u64> {
    sats.checked_mul(1000)
        .filter(|m| *m > 0)
        .ok_or_else(|| anyhow!("the amount must be at least 1 sat"))
}

pub fn parse_amount(text: &str) -> Result<u64> {
    let t = text.trim().replace([',', '_', ' '], "");
    let sats: u64 = t
        .parse()
        .map_err(|_| anyhow!("amount is not a whole number of sats"))?;
    sats_to_msat(sats)?;
    Ok(sats)
}

pub fn lnurl_url(pay: &str) -> Result<String> {
    let pay = pay.trim();
    if pay.starts_with("http://") || pay.starts_with("https://") {
        return Ok(pay.to_string());
    }
    if pay.contains('@') {
        let addr = LightningAddress::new(pay).map_err(|e| anyhow!("lightning address: {e}"))?;
        return Ok(addr.lnurlp_url());
    }
    let lower = pay.to_lowercase();
    let lower = lower
        .strip_prefix("lightning:")
        .unwrap_or(&lower)
        .to_string();
    let decoded = LnUrl::decode(lower).map_err(|e| anyhow!("lnurl: {e}"))?;
    Ok(decoded.url)
}

pub fn lnurl_bech32(url: &str) -> String {
    LnUrl::from_url(url.to_string()).encode()
}

pub fn client(timeout: Duration) -> Result<BlockingClient> {
    Builder::default()
        .timeout(timeout.as_secs().max(1))
        .build_blocking()
        .map_err(|e| anyhow!("http client: {e}"))
}

pub fn resolve(pay: &str, timeout: Duration) -> Result<(String, PayResponse)> {
    let url = lnurl_url(pay)?;
    let started = Instant::now();
    let response = client(timeout)?
        .make_request(&url)
        .map_err(|e| anyhow!("lnurl request: {e}"))?;
    tracing::info!(url = %redact_query(&url), millis = started.elapsed().as_millis() as u64, "lnurl resolved");
    match response {
        LnUrlResponse::LnUrlPayResponse(p) => Ok((url, p)),
        _ => bail!("that address is not an lnurl pay endpoint"),
    }
}

pub fn invoice_for(pay: &str, sats: u64, comment: &str, timeout: Duration) -> Result<String> {
    let msat = sats_to_msat(sats)?;
    let (_, response) = resolve(pay, timeout)?;
    if msat < response.min_sendable || msat > response.max_sendable {
        bail!(
            "amount {sats} sats is outside {} to {} sats allowed by the wallet",
            response.min_sendable.div_ceil(1000),
            response.max_sendable / 1000
        );
    }
    let comment: String = comment
        .chars()
        .take(response.comment_allowed.unwrap_or(0) as usize)
        .collect();
    let invoice = client(timeout)?
        .get_invoice(
            &response,
            msat,
            None,
            (!comment.is_empty()).then_some(comment.as_str()),
        )
        .map_err(|e| anyhow!("Failed to get invoice: {e}"))?;
    let bolt11 = invoice.invoice().to_string();
    if invoice_matches(&bolt11, sats) == Some(false) {
        bail!("Invoice amount does not match the requested withdrawal");
    }
    Ok(bolt11)
}

pub fn invoice_matches(bolt11: &str, sats: u64) -> Option<bool> {
    let info = describe_invoice(bolt11).ok()?;
    Some(Some(info.amount_msat) == sats_to_msat(sats).ok())
}

pub fn redact_query(url: &str) -> String {
    url.split('?').next().unwrap_or(url).to_string()
}

pub fn check_supports_zaps(p: &PayResponse, msat: u64) -> Result<()> {
    if p.allows_nostr != Some(true) || p.nostr_pubkey.is_none() {
        bail!("this wallet does not accept nostr zaps");
    }
    if msat < p.min_sendable || msat > p.max_sendable {
        bail!(
            "amount {} sats is outside {} to {} sats allowed by the wallet",
            msat / 1000,
            p.min_sendable.div_ceil(1000),
            p.max_sendable / 1000
        );
    }
    Ok(())
}

pub fn plan(
    target: &ZapTarget,
    amount_msat: u64,
    message: &str,
    lnurl_url: Option<&str>,
) -> ZapRequestPlan {
    ZapRequestPlan {
        recipient: target.recipient.to_hex(),
        coordinate: target.coordinate.as_ref().map(|c| c.to_string()),
        amount_msat,
        message: message.to_string(),
        relays: target.relays.clone(),
        lnurl: lnurl_url.map(lnurl_bech32),
        kind: 9734,
    }
}

pub fn request_builder(plan: &ZapRequestPlan, target: &ZapTarget) -> Result<EventBuilder> {
    let relays: Vec<RelayUrl> = plan
        .relays
        .iter()
        .map(|r| RelayUrl::parse(r).with_context(|| format!("relay {r}")))
        .collect::<Result<_>>()?;
    if relays.is_empty() {
        bail!("a zap request needs at least one relay for the receipt");
    }
    let mut data = ZapRequestData::new(target.recipient, relays)
        .message(plan.message.clone())
        .amount(plan.amount_msat);
    if let Some(l) = &plan.lnurl {
        data = data.lnurl(l.clone());
    }
    if let Some(c) = &target.coordinate {
        data = data.event_coordinate(c.clone());
    }
    if let Some(id) = target.event {
        data = data.event_id(id);
    }
    Ok(data.into_event_builder())
}

pub async fn sign_request(
    signer: &dyn Signer,
    plan: &ZapRequestPlan,
    target: &ZapTarget,
) -> Result<Event> {
    let public = signer.public_key().await?;
    let unsigned = request_builder(plan, target)?.finalize_unsigned(public);
    signer.sign_event(unsigned).await
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvoiceInfo {
    pub bolt11: String,
    pub amount_msat: u64,
    pub payment_hash: String,
}

pub fn request_invoice(
    pay: &PayResponse,
    amount_msat: u64,
    request: &Event,
    timeout: Duration,
) -> Result<InvoiceInfo> {
    check_supports_zaps(pay, amount_msat)?;
    let started = Instant::now();
    let invoice = client(timeout)?
        .get_invoice(pay, amount_msat, Some(request.as_json()), None)
        .map_err(|e| anyhow!("invoice request: {e}"))?;
    let bolt11 = invoice.invoice().to_string();
    let info = describe_invoice(&bolt11)?;
    tracing::info!(
        kind = 9734,
        event = %request.id.to_hex(),
        amount_msat,
        payment_hash = %info.payment_hash,
        millis = started.elapsed().as_millis() as u64,
        "invoice received"
    );
    if info.amount_msat != amount_msat {
        bail!(
            "the wallet returned an invoice for {} sats, not {}",
            info.amount_msat / 1000,
            amount_msat / 1000
        );
    }
    Ok(info)
}

pub fn describe_invoice(bolt11: &str) -> Result<InvoiceInfo> {
    let invoice = Bolt11Invoice::from_str(bolt11).map_err(|e| anyhow!("invoice: {e}"))?;
    Ok(InvoiceInfo {
        bolt11: bolt11.to_string(),
        amount_msat: invoice
            .amount_milli_satoshis()
            .ok_or_else(|| anyhow!("the invoice has no amount"))?,
        payment_hash: invoice.payment_hash().to_string(),
    })
}

pub fn parse_nwc(text: &str) -> Result<NostrWalletConnectUri> {
    NostrWalletConnectUri::parse(text.trim()).map_err(|e| anyhow!("wallet connection: {e}"))
}

pub fn nwc_summary(uri: &NostrWalletConnectUri) -> String {
    format!(
        "wallet {} via {}",
        &uri.public_key.to_hex()[..8],
        uri.relays
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub async fn check_wallet(uri: NostrWalletConnectUri, timeout: Duration) -> Result<()> {
    let summary = nwc_summary(&uri);
    let started = Instant::now();
    let client = nwc::NostrWalletConnect::builder(uri)
        .timeout(timeout)
        .build();
    let result = tokio::time::timeout(timeout, client.get_info()).await;
    client.shutdown().await;
    let millis = started.elapsed().as_millis() as u64;
    let result = match result {
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => Err("timed out".to_string()),
    };
    match result {
        Ok(_) => {
            tracing::info!(wallet = %summary, millis, "wallet answered get_info");
            Ok(())
        }
        Err(e) => {
            tracing::error!(wallet = %summary, millis, error = %e, "wallet get_info failed");
            Err(anyhow!("wallet did not answer: {e}"))
        }
    }
}

pub async fn balance_sats(uri: NostrWalletConnectUri, timeout: Duration) -> Result<u64> {
    let client = nwc::NostrWalletConnect::builder(uri)
        .timeout(timeout)
        .build();
    let result = client.get_balance().await;
    client.shutdown().await;
    let msat = result.map_err(|e| anyhow!("wallet balance: {e}"))?;
    Ok(msat.balance / 1000)
}

pub async fn pay_with_nwc(
    uri: NostrWalletConnectUri,
    bolt11: &str,
    timeout: Duration,
) -> Result<()> {
    let summary = nwc_summary(&uri);
    let started = Instant::now();
    let client = nwc::NostrWalletConnect::builder(uri)
        .timeout(timeout)
        .build();
    let result = client.pay_invoice(PayInvoiceRequest::new(bolt11)).await;
    client.shutdown().await;
    match result {
        Ok(_) => {
            tracing::info!(wallet = %summary, millis = started.elapsed().as_millis() as u64, "nwc payment sent");
            Ok(())
        }
        Err(e) => {
            tracing::error!(wallet = %summary, error = %e, "nwc payment failed");
            Err(anyhow!("wallet payment failed: {e}"))
        }
    }
}

pub fn zap_dry_run_text(plan: &ZapRequestPlan, pay: Option<&PayResponse>) -> String {
    let mut s = format!(
        "kind: {}\nrecipient: {}\ncoordinate: {}\namount: {} sats\nmessage: {:?}\nrelays: {}\nlnurl: {}\n",
        plan.kind,
        plan.recipient,
        plan.coordinate.as_deref().unwrap_or("-"),
        plan.amount_msat / 1000,
        plan.message,
        plan.relays.join(","),
        plan.lnurl.as_deref().unwrap_or("-"),
    );
    if let Some(p) = pay {
        s.push_str(&format!(
            "callback: {}\nsendable: {} to {} sats\nallows nostr: {}\n",
            redact_query(&p.callback),
            p.min_sendable.div_ceil(1000),
            p.max_sendable / 1000,
            p.allows_nostr == Some(true)
        ));
    }
    s
}
