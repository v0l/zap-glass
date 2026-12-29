use std::io::{Read, Write};

use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use serde_json::json;
use zap_stream_api_common::ForwardRequest;

use crate::cli::LiveCommon;
use crate::dashboard_settings::{
    NWC_SCHEME, Service, SettingsIntent, ShowDraft, forward_intent, future_start, reschedule_patch,
    sorted_shows,
};
use crate::live_api::{LiveApi, TWITCH_INGESTS_URL, shown_key};
use crate::live_screen::LiveIntent;
use crate::signer::Signer;

#[derive(Subcommand, Debug)]
pub enum DashCommand {
    #[command(about = "List the show keys")]
    Shows {
        #[arg(long)]
        json: bool,
        #[arg(long, help = "Print the stream keys instead of hiding them")]
        show: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Schedule a show and make its key")]
    Schedule {
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        summary: String,
        #[arg(long, default_value = "")]
        image: String,
        #[arg(long, default_value = "", help = "Comma separated tags")]
        tags: String,
        #[arg(long, help = "Local time as YYYY-MM-DD HH:MM")]
        start: String,
        #[arg(long, help = "Print the stream key instead of hiding it")]
        show: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Give an ended show a new start time")]
    Reschedule {
        #[arg(long, help = "Stream id, as `live shows` prints it")]
        id: String,
        #[arg(long, help = "Local time as YYYY-MM-DD HH:MM")]
        start: String,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Delete a show")]
    DeleteShow {
        #[arg(long, help = "Stream id, as `live shows` prints it")]
        id: String,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(
        about = "Restream to another platform. Reads its stream key or rtmp URL from standard input, after the signing key line with --nsec-stdin"
    )]
    ForwardAdd {
        #[arg(long)]
        name: String,
        #[arg(long, help = "twitch, youtube, facebook, kick, trovo or custom")]
        service: String,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Stop restreaming to a destination")]
    ForwardRemove {
        #[arg(long)]
        id: u64,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(
        about = "Turn on auto topup. Reads the wallet connect string from standard input, after the signing key line with --nsec-stdin"
    )]
    NwcSet {
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Turn off auto topup")]
    NwcRemove {
        #[command(flatten)]
        common: LiveCommon,
    },
}

impl DashCommand {
    pub fn common(&self) -> &LiveCommon {
        match self {
            DashCommand::Shows { common, .. }
            | DashCommand::Schedule { common, .. }
            | DashCommand::Reschedule { common, .. }
            | DashCommand::DeleteShow { common, .. }
            | DashCommand::ForwardAdd { common, .. }
            | DashCommand::ForwardRemove { common, .. }
            | DashCommand::NwcSet { common }
            | DashCommand::NwcRemove { common } => common,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            DashCommand::Shows { .. } => "shows",
            DashCommand::Schedule { .. } => "schedule",
            DashCommand::Reschedule { .. } => "reschedule",
            DashCommand::DeleteShow { .. } => "delete-show",
            DashCommand::ForwardAdd { .. } => "forward-add",
            DashCommand::ForwardRemove { .. } => "forward-remove",
            DashCommand::NwcSet { .. } => "nwc-set",
            DashCommand::NwcRemove { .. } => "nwc-remove",
        }
    }

    fn takes_secret(&self) -> bool {
        matches!(
            self,
            DashCommand::ForwardAdd { .. } | DashCommand::NwcSet { .. }
        )
    }
}

#[derive(Default)]
pub struct Stdin {
    pub nsec: Option<String>,
    pub secret: String,
}

pub fn read_stdin(
    nsec_stdin: bool,
    command: Option<&DashCommand>,
    input: &mut dyn Read,
) -> Result<Stdin> {
    let takes_secret = command.is_some_and(DashCommand::takes_secret);
    if !nsec_stdin && !takes_secret {
        return Ok(Stdin::default());
    }
    let mut text = String::new();
    input.read_to_string(&mut text)?;
    Ok(match (nsec_stdin, takes_secret) {
        (true, false) => Stdin {
            nsec: Some(text),
            secret: String::new(),
        },
        (true, true) => {
            let (nsec, rest) = text.split_once('\n').unwrap_or((&text, ""));
            Stdin {
                nsec: Some(nsec.to_string()),
                secret: rest.trim().to_string(),
            }
        }
        _ => Stdin {
            nsec: None,
            secret: text.trim().to_string(),
        },
    })
}

pub async fn run(
    command: &DashCommand,
    api: &LiveApi,
    signer: &dyn Signer,
    secret: &str,
    out: &mut dyn Write,
) -> Result<()> {
    match command {
        DashCommand::Shows { json, show, .. } => {
            let shows = sorted_shows(&api.keys(signer).await?);
            if *json {
                let rows: Vec<_> = shows
                    .iter()
                    .map(|s| {
                        json!({
                            "key_id": s.key_id,
                            "stream_id": s.stream_id,
                            "title": s.title,
                            "status": s.status,
                            "starts": s.starts,
                            "key": shown_key(&s.key, *show),
                        })
                    })
                    .collect();
                writeln!(out, "{}", serde_json::to_string_pretty(&rows)?)?;
            } else {
                for s in &shows {
                    writeln!(
                        out,
                        "{} {} {:?} {} key {}",
                        s.stream_id.as_deref().unwrap_or("-"),
                        s.status,
                        s.title,
                        s.when(),
                        shown_key(&s.key, *show)
                    )?;
                }
                writeln!(out, "{} show keys", shows.len())?;
            }
        }
        DashCommand::Schedule {
            title,
            summary,
            image,
            tags,
            start,
            show,
            ..
        } => {
            let draft = ShowDraft {
                title: title.clone(),
                summary: summary.clone(),
                image: image.clone(),
                tags: tags.clone(),
                start: start.clone(),
            };
            let request = draft.request().filter(|_| draft.valid()).ok_or_else(|| {
                anyhow!(
                    "a show needs a title of 2 characters, a future start time and an http image"
                )
            })?;
            let made = api.create_key(signer, &request).await?;
            writeln!(out, "scheduled, key {}", shown_key(&made.key, *show))?;
        }
        DashCommand::Reschedule { id, start, .. } => {
            let starts = future_start(start)
                .ok_or_else(|| anyhow!("give a future time as YYYY-MM-DD HH:MM"))?;
            api.set_event(signer, &reschedule_patch(id, starts)).await?;
            writeln!(out, "rescheduled {id} to {}", starts.to_rfc3339())?;
        }
        DashCommand::DeleteShow { id, .. } => {
            api.delete_stream(signer, id).await?;
            writeln!(out, "deleted {id}")?;
        }
        DashCommand::ForwardAdd { name, service, .. } => {
            let service =
                Service::parse(service).ok_or_else(|| anyhow!("unknown service {service:?}"))?;
            let (name, target) = match forward_intent(service, name, secret) {
                Ok(LiveIntent::AddForward { name, target }) => (name, target),
                Ok(LiveIntent::Settings(SettingsIntent::AddTwitch { name, key })) => {
                    let template = api.twitch_ingest(TWITCH_INGESTS_URL).await?;
                    (name, template.replace("{stream_key}", &key.0))
                }
                Ok(_) => bail!("{} cannot be added", service.slug()),
                Err(e) => bail!(e),
            };
            let made = api
                .create_forward(signer, &ForwardRequest { name, target })
                .await?;
            writeln!(out, "added destination {}", made.id)?;
        }
        DashCommand::ForwardRemove { id, .. } => {
            api.delete_forward(signer, *id).await?;
            writeln!(out, "removed destination {id}")?;
        }
        DashCommand::NwcSet { .. } => {
            if !secret.starts_with(NWC_SCHEME) {
                bail!("NWC URI must start with '{NWC_SCHEME}'");
            }
            api.set_nwc(signer, Some(secret)).await?;
            writeln!(out, "auto topup is on")?;
        }
        DashCommand::NwcRemove { .. } => {
            api.set_nwc(signer, None).await?;
            writeln!(out, "auto topup is off")?;
        }
    }
    Ok(())
}
