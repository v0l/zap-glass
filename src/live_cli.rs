use std::io::{Read, Write};
use std::time::Duration;

use anyhow::{Result, bail};
use serde_json::json;

use crate::auth::{Auth, parse_secret_key};
use crate::cli::LiveCommand;
use crate::dashboard_wallet::HistoryRow;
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
    };
    if action.nsec_stdin() {
        let mut text = String::new();
        input.read_to_string(&mut text)?;
        ctx.nsec = Some(text);
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let api = LiveApi::new(ctx.api_url, ctx.timeout);
    let signer = signer_for(&ctx)?;
    tracing::info!(api = api.base(), command = action.name(), "live command");
    rt.block_on(async {
        match action {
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
