use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::auth::{Auth, parse_secret_key};
use crate::cli::LiveCommand;
use crate::dashboard_editor::{self as editor, Draft, StreamStatus};
use crate::dashboard_wallet::HistoryRow;
use crate::event_cache::EventCache;
use crate::live_api::{LiveApi, shown_key};
use crate::live_screen::{AccountView, InfoForm, split_tags};
use crate::loader::unix_now;
use crate::signer::{LocalSigner, Signer};

pub struct LiveContext<'a> {
    pub api_url: &'a str,
    pub timeout: Duration,
    pub signer_timeout: Duration,
    pub auth: &'a Auth,
    pub nsec: Option<String>,
    pub relays: &'a [String],
    pub wait: Duration,
}

#[derive(clap::Args, Debug)]
pub struct PublishArgs {
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub summary: Option<String>,
    #[arg(long, help = "Cover image URL")]
    pub image: Option<String>,
    #[arg(
        long,
        value_name = "FILE",
        help = "Upload a picture to Blossom and use it as the cover"
    )]
    pub cover: Option<PathBuf>,
    #[arg(
        long,
        value_name = "URL",
        help = "Blossom server for --cover, default your first"
    )]
    pub server: Option<String>,
    #[arg(long, help = "HLS playlist URL")]
    pub stream: Option<String>,
    #[arg(long, value_parser = ["live", "planned", "ended"])]
    pub status: Option<String>,
    #[arg(long, help = "Start of a planned stream, local time YYYY-MM-DD HH:MM")]
    pub start: Option<String>,
    #[arg(long)]
    pub recording: Option<String>,
    #[arg(long, help = "Comma separated tags")]
    pub tags: Option<String>,
    #[arg(long, help = "Category tag, such as internal:music or igdb:123")]
    pub category: Option<String>,
    #[arg(long)]
    pub content_warning: Option<bool>,
    #[arg(long, help = "Goal event id")]
    pub goal: Option<String>,
    #[arg(
        long,
        requires = "goal_amount",
        help = "Publish a new goal with this name"
    )]
    pub goal_name: Option<String>,
    #[arg(long, requires = "goal_name")]
    pub goal_amount: Option<String>,
    #[arg(long, help = "The goal amount is in USD")]
    pub usd: bool,
    #[arg(
        long,
        value_name = "D",
        help = "Edit your stream with this d tag instead of making a new one"
    )]
    pub edit: Option<String>,
    #[arg(long, help = "Print the event tags and send nothing")]
    pub dry_run: bool,
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub common: crate::cli::LiveCommon,
}

async fn publish(
    args: &PublishArgs,
    ctx: &LiveContext<'_>,
    signer: Arc<dyn Signer>,
    out: &mut dyn Write,
) -> Result<()> {
    let prior = match &args.edit {
        Some(d) => Some(editor::own_stream(&*signer, ctx.relays, ctx.wait, d).await?),
        None => None,
    };
    let mut draft = prior
        .as_ref()
        .map_or_else(Draft::default, Draft::from_event);
    let fields = [
        (&args.title, &mut draft.title),
        (&args.summary, &mut draft.summary),
        (&args.image, &mut draft.image),
        (&args.stream, &mut draft.stream),
        (&args.recording, &mut draft.recording),
        (&args.goal, &mut draft.goal),
        (&args.goal_name, &mut draft.goal_name),
        (&args.goal_amount, &mut draft.goal_amount),
    ];
    for (given, field) in fields {
        if let Some(v) = given {
            field.clone_from(v);
        }
    }
    draft.goal_usd = args.usd;
    if args.goal_name.is_some() {
        draft.goal.clear();
        if draft.new_goal().is_none() {
            bail!("the goal needs a name and an amount above zero");
        }
    }
    if let Some(v) = &args.status {
        draft.status = StreamStatus::parse(v);
    }
    if let Some(v) = &args.start {
        draft.starts = Some(editor::parse_start(v).context("--start is not a date and time")?);
    }
    if let Some(v) = &args.tags {
        draft.tags = split_tags(v);
    }
    if let Some(v) = &args.category {
        if !editor::is_game_tag(v) {
            bail!("--category looks like internal:music or igdb:123");
        }
        draft.game = Some(v.clone());
    }
    if let Some(v) = args.content_warning {
        draft.content_warning = v;
    }
    if !draft.can_save(prior.is_some()) {
        bail!("{}", draft.problem().unwrap_or("the stream is not valid"));
    }
    if let Some(path) = &args.cover {
        let data = std::fs::read(path).with_context(|| path.display().to_string())?;
        if args.dry_run {
            writeln!(out, "cover: {} bytes, not uploaded", data.len())?;
        } else {
            draft.image = editor::upload_cover(
                signer.clone(),
                ctx.relays,
                (ctx.wait, &EventCache::none()),
                args.server.as_deref(),
                data,
                ctx.timeout,
            )
            .await?;
        }
    }
    let (id, tags) = if args.dry_run {
        (None, draft.event_tags(prior.as_ref(), unix_now()))
    } else {
        if let Some(goal) = editor::make_goal(&*signer, ctx.relays, ctx.wait, &draft).await? {
            draft.goal = goal;
        }
        let event =
            editor::publish_stream(&*signer, ctx.relays, ctx.wait, &draft, prior.as_ref()).await?;
        let raw = crate::fetch::raw(&event);
        (Some(raw.id), raw.tags)
    };
    if args.json {
        writeln!(out, "{}", json!({ "id": id, "tags": tags }))?;
    } else {
        match &id {
            Some(id) => writeln!(out, "published {id}")?,
            None => writeln!(out, "dry run, nothing sent")?,
        }
        for t in &tags {
            writeln!(out, "{}", t.join(" "))?;
        }
    }
    Ok(())
}

fn signer_for(ctx: &LiveContext) -> Result<Box<dyn Signer>> {
    match &ctx.nsec {
        Some(text) => Ok(Box::new(LocalSigner::new(parse_secret_key(text)?))),
        None => ctx.auth.signer(ctx.signer_timeout),
    }
}

pub fn render_account(a: &AccountView, show: bool) -> String {
    let mut out = String::new();
    out.push_str(&format!("balance: {} sats\n", a.balance));
    out.push_str(&format!("terms accepted: {}\n", a.tos_accepted));
    for e in &a.endpoints {
        out.push_str(&format!(
            "endpoint {}: {} key {} ({} per {})\n",
            e.name,
            e.url,
            shown_key(&e.key, show),
            e.cost_rate,
            e.cost_unit
        ));
    }
    for f in &a.forwards {
        out.push_str(&format!(
            "forward {}: {}{}\n",
            f.id,
            f.name,
            if f.disabled { " (disabled)" } else { "" }
        ));
    }
    let d = &a.details;
    out.push_str(&format!("title: {}\n", d.title));
    out.push_str(&format!("summary: {}\n", d.summary));
    out.push_str(&format!("image: {}\n", d.image));
    out.push_str(&format!("tags: {}\n", d.tags.join(", ")));
    out.push_str(&format!("content warning: {}\n", d.content_warning));
    out.push_str(&format!("goal: {}\n", d.goal));
    out
}

pub fn account_json(a: &AccountView, show: bool) -> serde_json::Value {
    json!({
        "balance": a.balance,
        "tos_accepted": a.tos_accepted,
        "has_nwc": a.has_nwc,
        "endpoints": a.endpoints.iter().map(|e| json!({
            "name": e.name,
            "url": e.url,
            "key": shown_key(&e.key, show),
            "capabilities": e.capabilities,
            "cost_unit": e.cost_unit,
            "cost_rate": e.cost_rate,
        })).collect::<Vec<_>>(),
        "forwards": a.forwards.iter().map(|f| json!({
            "id": f.id, "name": f.name, "disabled": f.disabled
        })).collect::<Vec<_>>(),
        "details": {
            "title": a.details.title,
            "summary": a.details.summary,
            "image": a.details.image,
            "tags": a.details.tags,
            "content_warning": a.details.content_warning,
            "goal": a.details.goal,
        },
    })
}

pub fn run_live(
    action: &LiveCommand,
    ctx: &LiveContext,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<()> {
    let mut ctx = LiveContext {
        api_url: ctx.api_url,
        timeout: ctx.timeout,
        signer_timeout: ctx.signer_timeout,
        auth: ctx.auth,
        nsec: ctx.nsec.clone(),
        relays: ctx.relays,
        wait: ctx.wait,
    };
    let dash = match action {
        LiveCommand::Dashboard(d) => Some(d),
        _ => None,
    };
    let stdin = crate::dashboard_cli::read_stdin(action.nsec_stdin(), dash, input)?;
    ctx.nsec = stdin.nsec.or(ctx.nsec);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let api = LiveApi::new(ctx.api_url, ctx.timeout);
    let signer: Arc<dyn Signer> = Arc::from(signer_for(&ctx)?);
    tracing::info!(api = api.base(), command = action.name(), "live command");
    rt.block_on(async {
        match action {
            LiveCommand::Own(own) => {
                crate::live_stream_cli::run(own, &*signer, (ctx.relays, ctx.wait), out).await
            }
            LiveCommand::Status { json, show, .. } => {
                let account = AccountView::from(&api.account(&*signer).await?);
                print_account(out, &account, *show, *json)
            }
            LiveCommand::Key { json, show, .. } => {
                let account = AccountView::from(&api.account(&*signer).await?);
                let Some(e) = account.endpoints.first() else {
                    bail!("the server offers no stream endpoints");
                };
                if *json {
                    writeln!(
                        out,
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "name": e.name,
                            "url": e.url,
                            "key": shown_key(&e.key, *show),
                        }))?
                    )?;
                } else {
                    writeln!(out, "url: {}", e.url)?;
                    writeln!(out, "key: {}", shown_key(&e.key, *show))?;
                }
                Ok(())
            }
            LiveCommand::History {
                limit, page, json, ..
            } => {
                let reply = api.history(&*signer, *page, *limit).await?;
                let rows: Vec<HistoryRow> = reply.items.iter().map(HistoryRow::of).collect();
                if *json {
                    let rows: Vec<_> = rows.iter().map(HistoryRow::json).collect();
                    writeln!(out, "{}", serde_json::to_string_pretty(&rows)?)?;
                } else if rows.is_empty() {
                    writeln!(out, "No balance changes yet.")?;
                } else {
                    let now = unix_now();
                    for row in &rows {
                        writeln!(out, "{}", row.line(now))?;
                    }
                }
                Ok(())
            }
            LiveCommand::Set {
                title,
                summary,
                image,
                tags,
                goal,
                content_warning,
                json,
                show,
                ..
            } => {
                let before = AccountView::from(&api.account(&*signer).await?);
                let mut form: InfoForm = before.details.clone();
                if let Some(v) = title {
                    form.title = v.clone();
                }
                if let Some(v) = summary {
                    form.summary = v.clone();
                }
                if let Some(v) = image {
                    form.image = v.clone();
                }
                if let Some(v) = tags {
                    let category = form.category_tag().map(str::to_string);
                    form.tags = split_tags(v);
                    if let Some(c) = category {
                        form.tags.push(c);
                    }
                }
                if let Some(v) = goal {
                    form.goal = v.clone();
                }
                if let Some(v) = content_warning {
                    form.content_warning = *v;
                }
                api.set_event(&*signer, &form.to_patch()).await?;
                let after = AccountView::from(&api.account(&*signer).await?);
                print_account(out, &after, *show, *json)
            }
            LiveCommand::Dashboard(d) => {
                crate::dashboard_cli::run(d, &api, &*signer, &stdin.secret, out).await
            }
            LiveCommand::Goals { json, .. } => {
                let none = EventCache::none();
                let goals = editor::goals(&*signer, ctx.relays, ctx.wait, &none, |_| {}).await?;
                if *json {
                    let list: Vec<_> = goals
                        .iter()
                        .map(|(id, name)| json!({ "id": id, "name": name }))
                        .collect();
                    writeln!(out, "{}", json!(list))?;
                } else {
                    writeln!(out, "{} goals", goals.len())?;
                    for (id, name) in goals {
                        writeln!(out, "{id} {name}")?;
                    }
                }
                Ok(())
            }
            LiveCommand::Categories { query, json, .. } => {
                let mut games = editor::internal_games(query);
                let searched = editor::search_games(&api, &*signer, query).await;
                games.extend(searched.as_ref().into_iter().flatten().cloned());
                if *json {
                    let list: Vec<_> = games
                        .iter()
                        .map(|g| json!({ "id": g.id, "name": g.name, "cover": g.cover }))
                        .collect();
                    writeln!(out, "{}", json!(list))?;
                } else {
                    for g in games {
                        writeln!(out, "{} {}", g.id, g.name)?;
                    }
                }
                searched.map(drop)
            }
            LiveCommand::Publish(args) => publish(args, &ctx, signer.clone(), out).await,
        }
    })
}

fn print_account(out: &mut dyn Write, a: &AccountView, show: bool, json: bool) -> Result<()> {
    if json {
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&account_json(a, show))?
        )?;
    } else {
        write!(out, "{}", render_account(a, show))?;
    }
    Ok(())
}
