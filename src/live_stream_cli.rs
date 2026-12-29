use std::io::Write;
use std::time::Duration;

use anyhow::{Result, bail};
use clap::Subcommand;
use serde_json::json;

use crate::cli::LiveCommon;
use crate::live_session::{end_stream, own_stream, raid};
use crate::live_stream::Current;
use crate::model::Status;
use crate::share::parse_naddr;
use crate::signer::Signer;

#[derive(Subcommand, Debug)]
pub enum StreamCommand {
    #[command(about = "Show your current stream from the relays")]
    Stream {
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Raid another stream from your live one")]
    Raid {
        #[arg(help = "naddr of the stream to send viewers to")]
        target: String,
        #[arg(long, default_value = "")]
        message: String,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "End your manual stream")]
    End {
        #[command(flatten)]
        common: LiveCommon,
    },
}

impl StreamCommand {
    pub fn common(&self) -> &LiveCommon {
        match self {
            StreamCommand::Stream { common, .. }
            | StreamCommand::Raid { common, .. }
            | StreamCommand::End { common } => common,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            StreamCommand::Stream { .. } => "stream",
            StreamCommand::Raid { .. } => "raid",
            StreamCommand::End { .. } => "end",
        }
    }
}

pub async fn run(
    action: &StreamCommand,
    signer: &dyn Signer,
    (relays, wait): (&[String], Duration),
    out: &mut dyn Write,
) -> Result<()> {
    let state = own_stream(signer, relays, wait).await?;
    let current = state.current;
    match action {
        StreamCommand::Stream { json, .. } => {
            print_stream(out, current.as_ref(), &state.live, *json)
        }
        StreamCommand::Raid {
            target, message, ..
        } => {
            let Some((to, hints)) = parse_naddr(target) else {
                bail!("the raid target is not an naddr");
            };
            let Some(from) = current.filter(|c| c.stream.status != Status::Ended) else {
                bail!("you have no live or planned stream to raid from");
            };
            let ends = (to.as_str(), hints.as_slice());
            let id = raid(signer, relays, wait, &from, ends, message).await?;
            writeln!(out, "raid sent: {id}")?;
            writeln!(out, "from: {}", from.coordinate)?;
            writeln!(out, "to: {to}")?;
            Ok(())
        }
        StreamCommand::End { .. } => {
            let Some(c) = current.filter(|c| c.manual && c.stream.status != Status::Ended) else {
                bail!("you have no manual stream to end");
            };
            let id = end_stream(signer, relays, wait, &c.event).await?;
            writeln!(out, "ended {}: {id}", c.coordinate)?;
            Ok(())
        }
    }
}

fn print_stream(
    out: &mut dyn Write,
    c: Option<&Current>,
    live: &[Current],
    json: bool,
) -> Result<()> {
    if json {
        let value = c.map(|c| {
            json!({
                "coordinate": c.coordinate,
                "status": c.stream.status,
                "manual": c.manual,
                "title": c.stream.title,
                "watching": c.stream.watching,
                "starts": c.stream.starts,
                "live": live
                    .iter()
                    .map(|l| json!({
                        "coordinate": l.coordinate,
                        "title": l.stream.title,
                        "starts": l.stream.starts,
                    }))
                    .collect::<Vec<_>>(),
            })
        });
        writeln!(out, "{}", serde_json::to_string_pretty(&value)?)?;
        return Ok(());
    }
    let Some(c) = c else {
        writeln!(out, "no stream found")?;
        return Ok(());
    };
    writeln!(out, "stream: {}", c.coordinate)?;
    writeln!(out, "status: {:?}", c.stream.status)?;
    writeln!(out, "manual: {}", c.manual)?;
    writeln!(out, "title: {}", c.stream.title)?;
    if let Some(n) = c.stream.watching {
        writeln!(out, "watching: {n}")?;
    }
    for l in live {
        writeln!(
            out,
            "live: {} starts={} {}",
            l.coordinate, l.stream.starts, l.stream.title
        )?;
    }
    Ok(())
}
