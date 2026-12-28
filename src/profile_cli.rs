use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use nostr::key::PublicKey;
use serde_json::json;

use crate::auth::Auth;
use crate::signer::Signer;
use crate::{media, profile_check};

#[derive(Subcommand, Debug)]
pub enum ProfileCommand {
    #[command(about = "Check a nostr address and a lightning address as the settings page does")]
    Check {
        #[arg(long, default_value = "")]
        nip05: String,
        #[arg(long, default_value = "")]
        lud16: String,
        #[arg(long, help = "Owner of the address, default the signed in key")]
        npub: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Upload a picture to your first Blossom server and print its URL")]
    Upload {
        file: PathBuf,
        #[arg(long, help = "Use this server, not the one on your list")]
        server: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "Read a nostr+walletconnect URI from standard input, call get_info and store it"
    )]
    Wallet,
}

pub struct ProfileContext<'a> {
    pub auth: &'a Auth,
    pub relays: &'a [String],
    pub wait: Duration,
    pub timeout: Duration,
}

pub fn run_profile(
    action: &ProfileCommand,
    ctx: &ProfileContext,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    match action {
        ProfileCommand::Check {
            nip05,
            lud16,
            npub,
            json,
        } => {
            let who = match npub {
                Some(n) => Some(PublicKey::parse(n).context("not a public key")?),
                None if nip05.is_empty() => None,
                None => {
                    let signer = ctx.auth.signer(ctx.timeout)?;
                    Some(rt.block_on(signer.public_key())?)
                }
            };
            let nip05_error =
                who.and_then(|w| profile_check::check_nip05(nip05, &w, ctx.wait));
            let lud16_error = profile_check::check_lud16(lud16, ctx.wait);
            let nip05_message = nip05_error.map(|e| e.message());
            let lud16_message = lud16_error.map(|e| e.message());
            if *json {
                writeln!(
                    out,
                    "{}",
                    json!({
                        "nip05": { "value": nip05, "error": nip05_message },
                        "lud16": { "value": lud16, "error": lud16_message },
                    })
                )?;
            } else {
                for (field, value, error) in [
                    ("nostr address", nip05, nip05_message),
                    ("lightning address", lud16, lud16_message),
                ] {
                    if !value.is_empty() {
                        writeln!(out, "{field} {value}: {}", error.unwrap_or("ok"))?;
                    }
                }
            }
            if nip05_error.or(lud16_error).is_some() {
                bail!("a field did not check out");
            }
        }
        ProfileCommand::Upload { file, server, json } => {
            let data = std::fs::read(file).with_context(|| file.display().to_string())?;
            let read = data.len();
            let signer: Arc<dyn Signer> = Arc::from(ctx.auth.signer(ctx.timeout)?);
            let url = rt.block_on(media::upload_picture(
                signer,
                ctx.relays,
                server.as_deref(),
                data,
                ctx.wait,
                ctx.timeout,
            ))?;
            if *json {
                writeln!(out, "{}", json!({ "bytes_read": read, "url": url }))?;
            } else {
                writeln!(out, "read {read} bytes\nuploaded {url}")?;
            }
        }
        ProfileCommand::Wallet => {
            let mut text = String::new();
            input.read_to_string(&mut text)?;
            rt.block_on(ctx.auth.connect_wallet(&text, ctx.timeout))?;
            writeln!(out, "Wallet connected")?;
        }
    }
    Ok(())
}
