use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use glasswork::core::input::{Event, KeyName, Mods};
use glasswork::widgets::{FixedMeasure, Look};
use serde::Serialize;

use crate::app::{App, scale_for};
use crate::config::{ConfigStore, RedbStore, effective, get_effective, redacted};
use crate::gpu::{self, AdapterReport};
use crate::listing::{ListFilter, Sort};
use crate::paths::Paths;

#[derive(Parser, Debug)]
#[command(name = "zap-glass", version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("ZAP_GLASS_REV"), ")"), about = "A zap.stream client built from glasswork parts")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "DIR",
        help = "Use DIR for data and config instead of the platform folders"
    )]
    pub home: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    #[command(about = "Open the window (the default)")]
    Run {
        #[arg(long, help = "Use the software (CPU) adapter")]
        software: bool,
        #[arg(long, help = "Close after this many frames")]
        frames: Option<u32>,
        #[arg(long, help = "Close after this many seconds")]
        seconds: Option<f32>,
        #[arg(long, help = "Window width in pixels")]
        width: Option<u32>,
        #[arg(long, help = "Window height in pixels")]
        height: Option<u32>,
        #[arg(
            long,
            value_name = "PAGE",
            help = "Open on this page, such as videos, short:<key> or a nevent or naddr link"
        )]
        page: Option<String>,
    },
    #[command(about = "Print the adapter, scale and size class a window would get")]
    Check {
        #[arg(long, default_value_t = 1280)]
        width: u32,
        #[arg(long, default_value_t = 800)]
        height: u32,
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        #[arg(long, help = "Use the software (CPU) adapter")]
        software: bool,
        #[arg(long, help = "Do not open a GPU adapter")]
        no_gpu: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Read live events from a relay and print what was read")]
    Events {
        #[arg(
            long,
            value_name = "URL",
            required = false,
            help = "Repeat for several relays, default the relays setting"
        )]
        relay: Vec<String>,
        #[arg(long, default_value_t = 30311)]
        kind: u16,
        #[arg(long)]
        limit: Option<u64>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        json: bool,
        #[arg(long, value_name = "FILE", help = "Write the events as a JSON array")]
        out: Option<PathBuf>,
    },
    #[command(about = "Download the images a fixture uses into a folder")]
    Images {
        #[arg(long, value_name = "FILE", required = true)]
        fixture: Vec<PathBuf>,
        #[arg(long, value_name = "DIR")]
        dir: PathBuf,
        #[arg(long, help = "Most images to fetch, default all live ones")]
        max: Option<usize>,
    },
    #[command(about = "Render a page to a PNG without a window")]
    Still {
        #[arg(
            long,
            default_value = "home",
            help = "home, streams, category, tag or search"
        )]
        page: String,
        #[arg(long, help = "Category id, tag or search term")]
        arg: Option<String>,
        #[arg(
            long,
            value_name = "FILE",
            help = "JSON array of recorded events, repeat for more"
        )]
        fixture: Vec<PathBuf>,
        #[arg(long, value_name = "HEX", help = "Public key of the signed in viewer")]
        viewer: Option<String>,
        #[arg(long, value_name = "DIR", help = "Folder of cached images")]
        images: Option<PathBuf>,
        #[arg(long, help = "Clock for the feed window, default the newest event")]
        now: Option<u64>,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        #[arg(long)]
        out: PathBuf,
        #[arg(
            long,
            value_name = "X,Y",
            help = "Rest the pointer here before drawing"
        )]
        hover: Option<String>,
        #[arg(
            long,
            default_value = "home",
            help = "home, login, login-key, login-remote, signup, signup-wallet, signup-key, account, watch, speed (the playback speed menu), menu, clips (the Clips tab of a profile), servers or all (the All tab of videos and shorts)"
        )]
        view: String,
        #[arg(
            long,
            value_name = "URL",
            help = "Play this HLS URL through the stream page first"
        )]
        live: Option<String>,
        #[arg(
            long,
            default_value_t = 5.0,
            help = "Seconds to play before the still, with --live"
        )]
        seconds: f64,
        #[arg(
            long,
            value_name = "URL",
            help = "Load the live view from this zap-stream-core API, signing with the key on standard input"
        )]
        core: Option<String>,
        #[arg(long, help = "Use the software (CPU) adapter")]
        software: bool,
    },
    #[command(about = "Play a stream without a window and print lumina's counters")]
    Play {
        #[command(subcommand)]
        action: PlayCommand,
    },
    #[command(about = "Print the end of the newest log file")]
    Log {
        #[arg(short = 'n', long, default_value_t = 40)]
        lines: usize,
    },
    #[command(about = "Check the clipboard, the file picker and video reading")]
    Device {
        #[command(subcommand)]
        action: crate::device_cli::DeviceCommand,
    },
    #[command(about = "Sign in and out, and show the signed in account")]
    Auth {
        #[command(subcommand)]
        action: AuthCommand,
    },
    #[command(about = "Check profile fields, upload a picture and connect a wallet")]
    Profile {
        #[command(subcommand)]
        action: crate::profile_cli::ProfileCommand,
    },
    #[command(about = "Upload and publish videos and manage your Blossom servers")]
    Upload {
        #[command(subcommand)]
        action: crate::upload_cli::UploadCommand,
    },
    #[command(about = "Read and change settings in the config store")]
    Config {
        #[command(subcommand)]
        action: ConfigCommand,
    },
    #[command(about = "Load from relays as the window does and print what each page would show")]
    #[command(about = "Print the boxes of the frame and home page at one size")]
    Rects {
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long, value_name = "FILE", help = "JSON array of recorded events")]
        fixture: Vec<PathBuf>,
        #[arg(long, help = "Clock for the feed window, default the newest event")]
        now: Option<u64>,
        #[arg(long, default_value = "home", help = "Page name with optional :ARG")]
        page: String,
        #[arg(long, value_name = "HEX", help = "Public key of the signed in viewer")]
        viewer: Option<String>,
        #[arg(
            long,
            value_name = "NAME",
            help = "login, menu, chat, zap, zap-custom, emoji, share, share-compose, account, watch, all (the All tab of videos and shorts) or filters (the All tab with the sort and filter row)"
        )]
        view: Option<String>,
    },
    Screens {
        #[arg(
            long,
            value_name = "PAGE[:ARG]",
            help = "Repeat for several, default every page, such as home, category:music, tag:art, search:radio"
        )]
        page: Vec<String>,
        #[arg(
            long,
            value_name = "URL",
            help = "Repeat for several relays, default the relays settings"
        )]
        relay: Vec<String>,
        #[arg(
            long,
            value_name = "NPUB",
            help = "Show the pages as this signed in account"
        )]
        viewer: Option<String>,
        #[arg(
            long,
            value_name = "JSON",
            help = "Sort and filter for videos and shorts, as in the ui.videos_filter setting, such as {\"all\":true,\"sort\":\"zapped\"}"
        )]
        filter: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Walk the page history without a window and print each page")]
    History {
        #[arg(
            required = true,
            value_name = "STEP",
            help = "PAGE[:ARG] to open a page, or back to press Back, such as category:music back back"
        )]
        steps: Vec<String>,
        #[arg(long)]
        json: bool,
        #[arg(
            long,
            help = "Draw each step from the relays and time it, with stream:first, video:first, short:first and profile:first"
        )]
        timed: bool,
        #[arg(long, default_value_t = 1280)]
        width: u32,
        #[arg(long, default_value_t = 800)]
        height: u32,
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        #[arg(long, default_value_t = 8.0, help = "Time spent on each step")]
        seconds: f32,
        #[arg(long, help = "Use the software (CPU) adapter")]
        software: bool,
    },
    #[command(about = "Read a stream's live chat and zaps for a while and print them")]
    Chat {
        #[arg(
            long,
            value_name = "NADDR",
            help = "The stream's naddr1... or kind:pubkey:d"
        )]
        stream: String,
        #[arg(
            long,
            value_name = "TYPED",
            help = "Print what the composer would suggest after typing this, such as \"hi @a\" or \":so\""
        )]
        suggest: Option<String>,
        #[arg(long, default_value_t = 10.0)]
        seconds: f64,
        #[arg(
            long,
            value_name = "URL",
            help = "Repeat for several relays, default the stream's relays then the relays setting"
        )]
        relay: Vec<String>,
        #[arg(long)]
        json: bool,
        #[arg(
            long,
            value_name = "TEXT",
            help = "Publish this message first, signed by the key read from stdin"
        )]
        say: Option<String>,
    },
    #[command(
        about = "Build a zap request, and without --dry-run publish it and fetch the invoice"
    )]
    Zap {
        #[arg(long, value_name = "NADDR")]
        stream: String,
        #[arg(long)]
        sats: u64,
        #[arg(long, default_value = "")]
        comment: String,
        #[arg(
            long,
            value_name = "ADDR",
            help = "Lightning address or LNURL of the streamer"
        )]
        lnurl: String,
        #[arg(long, value_name = "URL")]
        relay: Vec<String>,
        #[arg(long, help = "Print the request that would be sent and stop")]
        dry_run: bool,
        #[arg(long, help = "Fetch the LNURL pay endpoint in a dry run")]
        resolve: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "The go live dashboard from the command line")]
    Live {
        #[command(subcommand)]
        action: LiveCommand,
    },
}

#[derive(Subcommand, Debug)]
pub enum LiveCommand {
    #[command(about = "Show the account, endpoints and stream info from the API")]
    Status {
        #[arg(long)]
        json: bool,
        #[arg(long, help = "Print the stream key instead of hiding it")]
        show: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Print the ingest URL and stream key")]
    Key {
        #[arg(long)]
        json: bool,
        #[arg(long, help = "Print the stream key instead of hiding it")]
        show: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(flatten)]
    Own(crate::live_stream_cli::StreamCommand),
    #[command(about = "Print the wallet history, newest first")]
    History {
        #[arg(
            long,
            default_value_t = crate::dashboard_wallet::ALL_ROWS,
            value_parser = clap::value_parser!(u32).range(1..),
            help = "Rows to ask for"
        )]
        limit: u32,
        #[arg(long, default_value_t = 0, help = "Page, counted from 0")]
        page: u32,
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Set the stream info, then read it back")]
    Set {
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        image: Option<String>,
        #[arg(long, help = "Comma separated tags")]
        tags: Option<String>,
        #[arg(long, help = "Goal event id")]
        goal: Option<String>,
        #[arg(long)]
        content_warning: Option<bool>,
        #[arg(long)]
        json: bool,
        #[arg(long, help = "Print the stream key instead of hiding it")]
        show: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(flatten)]
    Dashboard(crate::dashboard_cli::DashCommand),
    #[command(about = "List your NIP-75 goals from your relays")]
    Goals {
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Search categories as the stream editor does")]
    Categories {
        query: String,
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        common: LiveCommon,
    },
    #[command(about = "Publish or edit a stream from your own stream host (kind 30311)")]
    Publish(Box<crate::live_cli::PublishArgs>),
}

#[derive(clap::Args, Debug)]
pub struct LiveCommon {
    #[arg(
        long,
        value_name = "URL",
        help = "API base URL, default the live.api_url setting"
    )]
    pub api: Option<String>,
    #[arg(long, help = "Sign with an nsec or hex key read from standard input")]
    pub nsec_stdin: bool,
    #[arg(
        long,
        value_name = "URL",
        help = "Repeat for several relays, default the relays setting"
    )]
    pub relay: Vec<String>,
}

impl LiveCommand {
    pub fn common(&self) -> &LiveCommon {
        match self {
            LiveCommand::Status { common, .. }
            | LiveCommand::Key { common, .. }
            | LiveCommand::History { common, .. }
            | LiveCommand::Set { common, .. }
            | LiveCommand::Goals { common, .. }
            | LiveCommand::Categories { common, .. } => common,
            LiveCommand::Own(own) => own.common(),
            LiveCommand::Publish(args) => &args.common,
            LiveCommand::Dashboard(d) => d.common(),
        }
    }

    pub fn nsec_stdin(&self) -> bool {
        self.common().nsec_stdin
    }

    pub fn name(&self) -> &'static str {
        match self {
            LiveCommand::Status { .. } => "status",
            LiveCommand::Key { .. } => "key",
            LiveCommand::History { .. } => "history",
            LiveCommand::Set { .. } => "set",
            LiveCommand::Own(own) => own.name(),
            LiveCommand::Dashboard(d) => d.name(),
            LiveCommand::Goals { .. } => "goals",
            LiveCommand::Categories { .. } => "categories",
            LiveCommand::Publish(_) => "publish",
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum PlayCommand {
    #[command(about = "Print the files of a video or short and which this device would play")]
    Plan {
        #[arg(help = "video:<key>, short:<key>, or a nevent or naddr link")]
        page: String,
        #[arg(long, value_name = "FILE", help = "Read events from here, not relays")]
        fixture: Vec<PathBuf>,
        #[arg(
            long,
            value_name = "PX",
            help = "Largest picture side the GPU takes, default no limit"
        )]
        longest_side: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    Check {
        url: String,
        #[arg(long, default_value_t = 10.0)]
        seconds: f64,
        #[arg(long, help = "Decode on the CPU even when hardware decode is planned")]
        software: bool,
        #[arg(
            long,
            help = "Decode on the GPU, failing when no hardware decoder is offered"
        )]
        hardware: bool,
        #[arg(long, help = "Play audio into a null sink")]
        null_audio: bool,
        #[arg(long, value_name = "PX", help = "Pick the HLS variant of this height")]
        variant_height: Option<u32>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum AuthCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Login {
        #[arg(
            long,
            value_name = "URL",
            help = "A bunker:// URL from a remote signer"
        )]
        bunker: Option<String>,
        #[arg(long, help = "Read an nsec or hex key from standard input")]
        nsec_stdin: bool,
        #[arg(long, help = "Make a new local key")]
        generate: bool,
        #[arg(long, help = "Use a NIP-55 signer app on this Android phone")]
        android: bool,
        #[arg(
            long,
            default_value = "",
            help = "Package of the signer app, empty for the only one installed"
        )]
        package: String,
        #[arg(long)]
        json: bool,
    },
    Sign {
        #[arg(long, default_value_t = 1, help = "Event kind")]
        kind: u16,
        #[arg(long, default_value = "zap-glass sign check", help = "Event content")]
        content: String,
    },
    Logout {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ConfigCommand {
    Get { key: String },
    Set { key: String, value: String },
    List,
    Export,
    Import { file: PathBuf },
}

#[derive(Serialize)]
pub struct CheckReport {
    pub version: String,
    pub revision: String,
    pub platform: String,
    pub width_px: u32,
    pub height_px: u32,
    pub scale: f32,
    pub width_dp: f32,
    pub height_dp: f32,
    pub size_class: String,
    pub side_nav: bool,
    pub columns: usize,
    pub adapter: Option<String>,
    pub adapter_error: Option<String>,
    pub adapters: Vec<AdapterReport>,
}

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

pub fn check_report(
    width: u32,
    height: u32,
    factor: f32,
    software: bool,
    no_gpu: bool,
) -> CheckReport {
    let scale = scale_for(width as f32, height as f32, factor);
    let class = scale.size_class();
    let (adapter, adapter_error, adapters) = if no_gpu {
        (None, None, Vec::new())
    } else {
        match gpu::open(software) {
            Ok((g, list)) => (Some(g.adapter_name()), None, list),
            Err(e) => (None, Some(format!("{e:#}")), Vec::new()),
        }
    };
    CheckReport {
        version: env!("CARGO_PKG_VERSION").to_string(),
        revision: env!("ZAP_GLASS_REV").to_string(),
        platform: platform(),
        width_px: width,
        height_px: height,
        scale: scale.factor,
        width_dp: scale.width_dp,
        height_dp: scale.height_dp,
        size_class: class.name().to_string(),
        side_nav: class.side_nav(),
        columns: class.columns(),
        adapter,
        adapter_error,
        adapters,
    }
}

pub fn render_check(r: &CheckReport) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "zap-glass {} ({}) on {}\n",
        r.version, r.revision, r.platform
    ));
    s.push_str(&format!(
        "window: {}x{} px at scale {}\n",
        r.width_px, r.height_px, r.scale
    ));
    s.push_str(&format!("size: {:.0}x{:.0} dp\n", r.width_dp, r.height_dp));
    s.push_str(&format!(
        "size class: {} (side nav: {}, columns: {})\n",
        r.size_class, r.side_nav, r.columns
    ));
    match (&r.adapter, &r.adapter_error) {
        (Some(a), _) => s.push_str(&format!("adapter: {a}\n")),
        (None, Some(e)) => s.push_str(&format!("adapter: none ({e})\n")),
        (None, None) => s.push_str("adapter: not opened\n"),
    }
    for a in &r.adapters {
        let mark = if a.chosen { "chosen" } else { "rejected" };
        s.push_str(&format!(
            "  {mark}: {} ({}, {})\n",
            a.name, a.backend, a.device_type
        ));
    }
    s
}

pub fn search_relay_setting(store: &dyn ConfigStore) -> Result<Vec<String>> {
    crate::config::parse_relay_list(
        "account.search_relays",
        &get_effective(store, "account.search_relays")?,
    )
}

pub fn relay_settings(store: &dyn ConfigStore) -> Result<(Vec<String>, std::time::Duration)> {
    let relays = crate::config::parse_relays(&get_effective(store, "account.relays")?)?;
    let secs: u64 = get_effective(store, "account.relay_timeout_secs")?.parse()?;
    Ok((relays, std::time::Duration::from_secs(secs)))
}

pub const SCREEN_TITLES: usize = 3;

#[derive(Serialize)]
pub struct SectionOut {
    pub name: String,
    pub count: usize,
    pub first: Vec<String>,
}

#[derive(Serialize)]
pub struct ScreenOut {
    pub page: String,
    pub sections: Vec<SectionOut>,
    pub failed: std::collections::BTreeMap<String, String>,
    pub names: usize,
    pub first_ms: Option<u64>,
    pub names_ms: Option<u64>,
    pub settled_ms: Option<u64>,
    pub pictures: usize,
    pub images: usize,
}

fn section_out(name: &str, titles: Vec<String>) -> SectionOut {
    SectionOut {
        name: name.to_string(),
        count: titles.len(),
        first: titles.into_iter().take(SCREEN_TITLES).collect(),
    }
}

pub fn screen_of(
    page: &crate::screen::Page,
    snapshot: &crate::loader::Snapshot,
    filter: &ListFilter,
) -> ScreenOut {
    use crate::screen::{Page, View};
    let mut view = View::new(page.clone(), snapshot.streams.clone(), snapshot.now);
    view.social = snapshot.social.clone();
    let mut hosts: Vec<String> = Vec::new();
    let mut images: Vec<String> = Vec::new();
    let mut sections = Vec::new();
    if matches!(page, Page::Home | Page::Streams)
        && let Some(f) = view.featured()
    {
        sections.push(section_out("Featured", vec![f.display_title().to_string()]));
        let rows = view.social.zaps.rows(&crate::model::coordinate(&f));
        sections.push(section_out(
            "Zapped",
            rows.iter().map(|r| format!("{} sats", r.sats())).collect(),
        ));
    }
    for (name, items) in crate::content_pages::listed(&view) {
        hosts.extend(items.iter().map(|s| s.host.clone()));
        images.extend(items.iter().filter_map(|s| s.image.clone()));
        let titles = items.iter().map(|s| s.display_title().to_string());
        sections.push(section_out(name, titles.collect()));
    }
    if matches!(page, Page::Videos | Page::Shorts) {
        let videos = view.videos(*page == Page::Shorts);
        hosts.extend(videos.iter().map(|v| v.host.clone()));
        images.extend(videos.iter().filter_map(|v| v.image.clone()));
        let titles = videos.iter().map(|v| v.title.clone()).collect();
        sections.push(section_out(page.name(), titles));
        let subscribed = view.subscribed(*page == Page::Shorts);
        let titles = subscribed.iter().map(|v| v.title.clone()).collect();
        sections.push(section_out("Subscriptions", titles));
        let listed = filter.apply(&view.social, *page == Page::Shorts);
        let titles = listed
            .iter()
            .map(|v| match filter.sort {
                Sort::Newest => v.title.clone(),
                sort => format!("{} [{}]", v.title, sort.score(&view.social, v)),
            })
            .collect();
        sections.push(section_out("Listed", titles));
    }
    if *page == Page::CategoryIndex {
        let live =
            crate::model::sort_streams(&view.streams, view.now, crate::model::FEED_WINDOW_SECS)
                .live;
        for c in &crate::model::CATEGORIES {
            let items = live.iter().filter(|s| c.holds(s));
            let titles = items.map(|s| s.display_title().to_string()).collect();
            sections.push(section_out(c.name, titles));
        }
    }
    if let Page::Category(id) = page
        && let Some(c) = crate::model::category(id)
    {
        let held: Vec<String> = view
            .streams
            .iter()
            .filter(|s| c.holds(s))
            .map(crate::model::coordinate)
            .collect();
        let top = view.social.zaps.top_recipients(
            held.iter().map(String::as_str),
            crate::browse::TOP_STREAMERS,
        );
        hosts.extend(top.iter().map(|(host, _)| host.clone()));
        let titles = top
            .iter()
            .map(|(host, sats)| format!("{} {sats} sats", view.social.name(host)))
            .collect();
        sections.push(section_out("Most zapped streamers", titles));
    }
    if let Page::Stream(id) | Page::Summary(id) | Page::Popout(id) = page {
        let title = view.streams.iter().find(|s| &s.id == id).map(|s| {
            hosts.push(s.host.clone());
            images.extend(s.image.clone());
            format!("{} by {}", s.display_title(), view.social.name(&s.host))
        });
        sections.push(section_out("Stream", title.into_iter().collect()));
    }
    if let Page::Profile(key) = page {
        hosts.push(key.clone());
        let live = crate::profile_page::live_stream(&view.streams, key);
        images.extend(live.and_then(|s| s.image.clone()));
        let title = live.map(|s| s.display_title().to_string());
        sections.push(section_out("Live now", title.into_iter().collect()));
        let past = crate::profile_page::past_streams(&view.streams, key);
        images.extend(past.iter().filter_map(|s| s.image.clone()));
        let titles = past.iter().map(|s| s.display_title().to_string());
        sections.push(section_out("Past streams", titles.collect()));
        hosts.extend(view.social.clips_of(key).map(|c| c.by.clone()));
        let clips = view.social.clips_of(key).map(|c| {
            format!(
                "{} (clip by {}) {}",
                c.title,
                view.social.name(&c.by),
                c.url
            )
        });
        sections.push(section_out("Clips", clips.collect()));
        let top = crate::profile_page::supporters(view.social.zaps.received_by(key));
        hosts.extend(top.iter().map(|t| t.0.clone()));
        let titles = top
            .iter()
            .map(|(k, sats)| format!("{} {sats} sats", view.social.name(k)));
        sections.push(section_out("Top supporters", titles.collect()));
    }
    if *page == Page::Providers {
        let providers = &view.social.providers;
        hosts.extend(providers.iter().map(|p| p.pubkey.clone()));
        let titles = providers
            .iter()
            .map(|p| format!("{} {} ({})", p.name, p.url, p.recommendations.len()))
            .collect();
        sections.push(section_out("Stream Providers", titles));
    }
    if *page == Page::Download {
        let stores = crate::download_page::STORES.iter();
        let links = stores.map(|s| format!("{} {}", s.name, s.link)).collect();
        sections.push(section_out("Stores", links));
    }
    hosts.sort();
    hosts.dedup();
    let need = crate::loader::Need::of(page);
    ScreenOut {
        page: page.name().to_string(),
        sections,
        failed: snapshot.failures(&need).into_iter().collect(),
        first_ms: None,
        names_ms: None,
        settled_ms: None,
        names: hosts
            .iter()
            .filter(|h| view.social.people.contains_key(*h))
            .count(),
        pictures: hosts
            .iter()
            .filter(|h| view.social.picture(h).is_some())
            .count(),
        images: images.len(),
    }
}

pub fn screen_pages(wanted: &[String]) -> Result<Vec<(String, crate::screen::Page)>> {
    use crate::screen::{PAGE_NAMES, Page, sample_arg};
    let specs: Vec<String> = if wanted.is_empty() {
        PAGE_NAMES
            .iter()
            .filter(|n| !matches!(**n, "stream" | "summary" | "popout" | "live"))
            .map(|n| match (*n, sample_arg(n)) {
                ("category", _) => "category".to_string(),
                (n, Some(a)) => format!("{n}:{a}"),
                (n, None) => n.to_string(),
            })
            .chain(
                sample_arg("category")
                    .into_iter()
                    .map(|a| format!("category:{a}")),
            )
            .collect()
    } else {
        wanted.to_vec()
    };
    specs
        .into_iter()
        .map(|spec| {
            let (name, arg) = match spec.split_once(':') {
                Some((n, a)) => (n, Some(a)),
                None => (spec.as_str(), None),
            };
            let page = Page::parse(name, arg)
                .with_context(|| format!("unknown page {spec:?} or a missing argument"))?;
            Ok((spec.clone(), page))
        })
        .collect()
}

#[derive(Serialize)]
struct HistoryStep {
    step: String,
    page: &'static str,
    depth: usize,
    leaves: bool,
}

pub fn run_history(steps: &[String], json: bool) -> Result<()> {
    let mut app = App::new(Look::default(), scale_for(390.0, 844.0, 1.0));
    let mut meas = FixedMeasure::default();
    let mut out = Vec::new();
    for step in steps {
        if step == "back" {
            for down in [true, false] {
                let key = Event::Key {
                    key: KeyName::Escape,
                    down,
                    mods: Mods::default(),
                    repeat: false,
                };
                app.frame(&[key], 1.0 / 60.0, &mut meas);
            }
        } else {
            let (name, arg) = match step.split_once(':') {
                Some((n, a)) => (n, Some(a)),
                None => (step.as_str(), None),
            };
            let page = crate::screen::Page::parse(name, arg)
                .with_context(|| format!("unknown page {step:?} or a missing argument"))?;
            app.open(page);
        }
        app.frame(&[], 1.0 / 60.0, &mut meas);
        out.push(HistoryStep {
            step: step.clone(),
            page: app.page().name(),
            depth: app.nav.depth(),
            leaves: app.take_leave(),
        });
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for s in &out {
            let leaves = if s.leaves { ", leaves the app" } else { "" };
            println!("{} -> {} (depth {}){leaves}", s.step, s.page, s.depth);
        }
    }
    Ok(())
}

fn print_screen(screen: &ScreenOut) {
    println!(
        "{}: host names {}, host pictures {}, stream or video images {}",
        screen.page, screen.names, screen.pictures, screen.images
    );
    let ms = |t: Option<u64>| t.map_or("-".to_string(), |t| format!("{t} ms"));
    println!(
        "  first item {}, first name {}, every relay done {}",
        ms(screen.first_ms),
        ms(screen.names_ms),
        ms(screen.settled_ms)
    );
    for s in &screen.sections {
        println!("  {} ({}): {}", s.name, s.count, s.first.join(" | "));
    }
    for (relay, cause) in &screen.failed {
        println!("  failed {relay}: {cause}");
    }
}

pub fn run_screens(
    setup: crate::loader::Setup,
    pages: &[String],
    viewer: Option<&str>,
    filter: Option<&str>,
    json: bool,
) -> Result<()> {
    let filter = ListFilter::parse(filter.unwrap_or_default()).context("the list filter")?;
    let everything = pages.is_empty();
    let pages = screen_pages(pages)?;
    let viewer = viewer
        .map(|v| nostr::key::PublicKey::parse(v).map(|k| k.to_hex()))
        .transpose()
        .context("the viewer key")?;
    let mut loader = crate::loader::Loader::start(setup)?;
    loader.set_viewer(viewer.clone());
    let mut out = Vec::new();
    for (spec, page) in pages {
        let need = crate::loader::Need::of(&page);
        loader.need(need.clone());
        let started = std::time::Instant::now();
        let (mut first_ms, mut names_ms) = (None, None);
        let snapshot = loader.watch_until_settled(&need, |s| {
            if names_ms.is_some() {
                return;
            }
            let shown = screen_of(&page, s, &filter);
            let ms = started.elapsed().as_millis() as u64;
            if shown.sections.iter().any(|x| x.count > 0) {
                first_ms.get_or_insert(ms);
            }
            if shown.names > 0 {
                names_ms.get_or_insert(ms);
            }
        });
        let mut screen = screen_of(&page, snapshot, &filter);
        screen.first_ms = first_ms;
        screen.names_ms = names_ms;
        screen.settled_ms = Some(started.elapsed().as_millis() as u64);
        screen.page = spec;
        if !json {
            print_screen(&screen);
        }
        out.push(screen);
    }
    if everything {
        let snapshot = loader.latest();
        let mut view = crate::screen::View::new(
            crate::screen::Page::Home,
            snapshot.streams.clone(),
            snapshot.now,
        );
        view.social = snapshot.social.clone();
        if let Some(f) = view.featured() {
            let page = crate::screen::Page::Stream(f.id.clone());
            let mut screen = screen_of(&page, snapshot, &filter);
            screen.page = format!("stream:{}", f.id);
            if !json {
                print_screen(&screen);
            }
            out.push(screen);
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    }
    if out.iter().all(|s| s.sections.iter().all(|x| x.count == 0)) {
        anyhow::bail!("no page has anything to show");
    }
    Ok(())
}

pub fn run_images(
    fixtures: &[std::path::PathBuf],
    dir: &std::path::Path,
    max: Option<usize>,
    timeout: std::time::Duration,
    max_texture_side: u32,
) -> Result<()> {
    let events = read_fixtures(fixtures)?;
    let streams = crate::model::streams_from(&events);
    let people = crate::browse::people_from(&events);
    std::fs::create_dir_all(dir)?;
    let mut urls: Vec<String> = Vec::new();
    for s in &streams {
        urls.extend(s.image.clone());
        let host = people.get(&s.host);
        urls.push(crate::chat::picture_of(host, &s.host));
        urls.extend(host.and_then(|p| p.banner.clone()));
    }
    for v in crate::browse::videos_from(&events) {
        urls.push(crate::chat::picture_of(people.get(&v.host), &v.host));
        urls.extend(v.image);
    }
    urls.extend(events.iter().filter_map(|e| {
        let sender = match e.kind {
            crate::chat::CHAT_KIND => e.pubkey.clone(),
            _ => crate::chat::parse_zap(e)?.sender?,
        };
        Some(crate::chat::picture_of(people.get(&sender), &sender))
    }));
    let mut seen = std::collections::BTreeSet::new();
    urls.retain(|u| seen.insert(u.clone()));
    urls.truncate(max.unwrap_or(usize::MAX));
    let (mut ok, mut failed) = (0, 0);
    for u in &urls {
        let max = crate::images::max_image_bytes(max_texture_side);
        match crate::images::fetch_into(dir, u, timeout, max) {
            Ok(()) => ok += 1,
            Err(e) => {
                tracing::warn!(url = %u, error = %format!("{e:#}"), "image fetch failed");
                failed += 1;
            }
        }
    }
    println!(
        "images: {ok} stored, {failed} failed, {} wanted",
        urls.len()
    );
    Ok(())
}

pub struct Outcome {
    pub code: i32,
}

pub fn watched_events(
    store: &dyn crate::config::ConfigStore,
    page: &crate::screen::Page,
) -> Result<Vec<crate::model::RawEvent>> {
    let relays =
        crate::config::parse_relays(&crate::config::get_effective(store, "account.relays")?)?;
    let secs = crate::config::get_effective(store, "account.relay_timeout_secs")?.parse()?;
    let wait = std::time::Duration::from_secs(secs);
    let filters = crate::loader::watch_filters(page.clip().unwrap_or_default())
        .context("not a video or short address")?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    Ok(rt.block_on(crate::fetch::read_filters(&relays, filters, wait)))
}

#[derive(Serialize)]
struct PlanOut<'a> {
    title: &'a str,
    key: &'a str,
    decodes: &'a [&'static str],
    longest_side: Option<u32>,
    files: Vec<PlanFile>,
}

#[derive(Serialize)]
struct PlanFile {
    source: String,
    refused: Option<String>,
}

pub fn plan_text(
    video: &crate::browse::Video,
    device: &crate::sources::Device,
    json: bool,
) -> Result<String> {
    let files: Vec<PlanFile> = crate::sources::plan(&video.sources, device)
        .into_iter()
        .map(|c| PlanFile {
            source: crate::play::redacted_source(&c.url),
            refused: c.refused,
        })
        .collect();
    let out = PlanOut {
        title: &video.title,
        key: &video.key,
        decodes: device.decodes,
        longest_side: device.longest_side,
        files,
    };
    if json {
        return Ok(serde_json::to_string_pretty(&out)?);
    }
    let side = out
        .longest_side
        .map_or("not set".to_string(), |s| format!("{s} px"));
    let mut text = format!(
        "video: {}\nkey: {}\ndecoders: {}\nlargest side: {side}\n",
        out.title,
        out.key,
        out.decodes.join(", ")
    );
    if out.files.is_empty() {
        text.push_str("no web address in this video\n");
    }
    for (i, f) in out.files.iter().enumerate() {
        let verdict = f
            .refused
            .as_ref()
            .map_or("plays".to_string(), |r| format!("refused: {r}"));
        text.push_str(&format!("{}. {} {verdict}\n", i + 1, f.source));
    }
    Ok(text.trim_end().to_string())
}

pub fn read_fixtures(paths: &[std::path::PathBuf]) -> Result<Vec<crate::model::RawEvent>> {
    let mut all = Vec::new();
    for p in paths {
        all.extend(read_fixture(p)?);
    }
    Ok(all)
}

pub fn read_fixture(path: &std::path::Path) -> Result<Vec<crate::model::RawEvent>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&text)
        .with_context(|| format!("{} is not a JSON array of events", path.display()))
}

#[derive(Serialize)]
struct EventsOut<'a> {
    report: &'a [crate::fetch::FetchReport],
    events: &'a [crate::model::RawEvent],
}

pub struct EventsRequest<'a> {
    pub relays: &'a [String],
    pub kind: u16,
    pub limit: Option<u64>,
    pub tag: Option<String>,
    pub search: Option<String>,
    pub json: bool,
    pub out_file: Option<&'a std::path::Path>,
    pub timeout: std::time::Duration,
}

pub fn run_events(req: EventsRequest) -> Result<()> {
    let EventsRequest {
        relays,
        kind,
        limit,
        tag,
        search,
        json,
        out_file,
        timeout,
    } = req;
    if kind != crate::model::LIVE_EVENT_KIND {
        bail!(
            "only kind {} is read in this slice",
            crate::model::LIVE_EVENT_KIND
        );
    }
    let urls: Vec<&str> = relays.iter().map(String::as_str).collect();
    let (mut events, reports) =
        crate::fetch::fetch_all(&urls, tag.as_deref(), search.as_deref(), limit, timeout)?;
    events.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some(path) = out_file {
        std::fs::write(path, serde_json::to_string_pretty(&events)?)
            .with_context(|| format!("write {}", path.display()))?;
        println!("wrote {} events to {}", events.len(), path.display());
    }
    if json {
        let out = EventsOut {
            report: &reports,
            events: &events,
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for r in &reports {
            println!("relay: {}", r.relay);
            println!("filter: {}", r.filter);
            println!(
                "nip11 limits: max_limit={:?} default_limit={:?}",
                r.limits.max_limit, r.limits.default_limit
            );
            println!(
                "read: {} events in {} ms, first after {}",
                r.count,
                r.millis,
                r.first_ms.map_or("-".to_string(), |ms| format!("{ms} ms"))
            );
            if let Some(e) = &r.error {
                println!("error: {e}");
            }
        }
        for e in &events {
            let s = crate::model::Stream::from_event(e);
            match s {
                Some(s) => println!(
                    "{} {:?} {} watching={:?} tags={}",
                    &e.id[..8.min(e.id.len())],
                    s.status,
                    s.display_title(),
                    s.watching,
                    s.tags.join(",")
                ),
                None => println!("{} kind {}", e.id, e.kind),
            }
        }
    }
    if reports.iter().all(|r| r.error.is_some()) {
        bail!("every relay read failed");
    }
    Ok(())
}

pub fn open_store(paths: &Paths) -> Result<RedbStore> {
    let store = RedbStore::open(&paths.store())?;
    store.seed_once(&paths.seed_file())?;
    Ok(store)
}

pub fn run_auth(
    action: &AuthCommand,
    auth: &crate::auth::Auth,
    timeout: std::time::Duration,
    input: &mut dyn std::io::Read,
    out: &mut dyn Write,
) -> Result<()> {
    use crate::auth::{parse_secret_key, render_status};
    match action {
        AuthCommand::Status { json } => {
            let s = auth.status()?;
            if *json {
                writeln!(out, "{}", serde_json::to_string_pretty(&s)?)?;
            } else {
                write!(out, "{}", render_status(&s))?;
            }
        }
        AuthCommand::Login {
            bunker,
            nsec_stdin,
            generate,
            android,
            package,
            json,
        } => {
            let chosen = [bunker.is_some(), *nsec_stdin, *generate, *android]
                .iter()
                .filter(|b| **b)
                .count();
            if chosen != 1 {
                bail!("choose exactly one of --bunker, --nsec-stdin, --generate or --android");
            }
            if let Some(uri) = bunker {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(auth.login_bunker(uri, timeout))?;
            } else if *android {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(auth.login_nip55(package, timeout))?;
            } else if *nsec_stdin {
                let mut text = String::new();
                input.read_to_string(&mut text)?;
                auth.login_local(&parse_secret_key(&text)?)?;
            } else {
                auth.generate()?;
            }
            let s = auth.status()?;
            if *json {
                writeln!(out, "{}", serde_json::to_string_pretty(&s)?)?;
            } else {
                write!(out, "{}", render_status(&s))?;
            }
        }
        AuthCommand::Sign { kind, content } => {
            use nostr::event::{EventBuilder, FinalizeUnsignedEvent, Kind};
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            let signer = auth.signer(timeout)?;
            let event = rt.block_on(async {
                let me = signer.public_key().await?;
                let unsigned = EventBuilder::new(Kind::from(*kind), content).finalize_unsigned(me);
                let started = std::time::Instant::now();
                let event = signer.sign_event(unsigned).await?;
                event.verify()?;
                tracing::info!(
                    method = signer.method().name(),
                    kind = *kind,
                    elapsed_ms = started.elapsed().as_millis() as u64,
                    "event signed"
                );
                anyhow::Ok(event)
            })?;
            writeln!(out, "{}", event.as_json())?;
        }
        AuthCommand::Logout { json } => {
            let had = auth.logout()?;
            if *json {
                writeln!(
                    out,
                    "{}",
                    serde_json::json!({ "signed_in": false, "was_signed_in": had })
                )?;
            } else if had {
                writeln!(out, "signed out")?;
            } else {
                writeln!(out, "was not signed in")?;
            }
        }
    }
    Ok(())
}

pub fn run_config(
    action: &ConfigCommand,
    store: &dyn ConfigStore,
    out: &mut dyn Write,
) -> Result<()> {
    match action {
        ConfigCommand::Get { key } => writeln!(out, "{}", get_effective(store, key)?)?,
        ConfigCommand::Set { key, value } => {
            store.set(key, value)?;
            tracing::info!(key = %key, "setting changed");
            writeln!(out, "{key} = {value}")?;
        }
        ConfigCommand::List => {
            for (k, v) in redacted(&effective(store)?) {
                writeln!(out, "{k} = {v}")?;
            }
        }
        ConfigCommand::Export => {
            let values: BTreeMap<String, String> = redacted(&effective(store)?);
            writeln!(out, "{}", serde_json::to_string_pretty(&values)?)?;
        }
        ConfigCommand::Import { file } => {
            let text = std::fs::read_to_string(file)
                .with_context(|| format!("read {}", file.display()))?;
            let values: BTreeMap<String, String> =
                serde_json::from_str(&text).with_context(|| {
                    format!(
                        "{} is not a flat JSON object of text values",
                        file.display()
                    )
                })?;
            if values.values().any(|v| v == "<redacted>") {
                bail!("the file has redacted values, remove them before importing");
            }
            let count = values.len();
            crate::config::import(store, &values)?;
            writeln!(out, "imported {count} settings")?;
        }
    }
    Ok(())
}
