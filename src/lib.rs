pub mod account;
pub mod account_screen;
#[cfg(target_os = "android")]
pub mod android;
pub mod app;
pub mod arrival;
pub mod artwork;
pub mod auth;
pub mod badge;
pub mod bridge;
pub mod browse;
pub mod chat;
pub mod chat_cli;
pub mod chat_net;
pub mod chat_screen;
pub mod cli;
pub mod clipboard;
mod clips;
pub mod comments;
pub mod complete;
pub mod config;
mod content_pages;
pub mod dashboard_cli;
pub mod dashboard_editor;
pub mod dashboard_live;
pub mod dashboard_settings;
pub mod dashboard_wallet;
pub mod deck;
pub mod device_cli;
pub mod dialog;
pub mod download_page;
pub mod emoji_picker;
pub mod event_cache;
pub mod feed;
pub mod fetch;
pub mod gpu;
pub mod history;
pub mod home;
mod hub;
pub mod i18n;
pub mod images;
#[cfg(target_os = "ios")]
pub mod ios;
pub mod links;
pub mod list_controls;
pub mod listing;
pub mod lists;
pub mod live_api;
pub mod live_cli;
pub mod live_dashboard;
pub mod live_screen;
pub mod live_session;
pub mod live_stream;
pub mod live_stream_cli;
pub mod loader;
pub mod logging;
pub mod login_screen;
pub mod lumina;
pub mod media;
pub mod model;
pub mod paths;
pub mod picker;
pub mod play;
pub mod player_state;
pub mod preview;
pub mod profile_check;
pub mod profile_cli;
pub mod profile_page;
pub mod prose_page;
pub mod providers_page;
pub mod publish;
pub mod rects;
pub mod relations;
pub mod screen;
pub mod session;
pub mod share;
pub mod shorts_page;
pub mod signer;
pub mod sources;
pub mod stream_page;
pub mod summary_page;
pub mod talk;
pub mod theme;
pub mod timed_history;
pub mod tls;
pub mod upload_cli;
pub mod upload_page;
pub mod upload_session;
pub mod vault;
pub mod video_file;
pub mod video_page;
pub mod wake;
pub mod widgets_page;
pub mod window;
pub mod zap;

use anyhow::{Context, Result};
use clap::Parser;

use cli::{Cli, Command};
use config::{effective, get_effective};
use paths::Paths;

pub fn main_with(args: impl IntoIterator<Item = String>) -> i32 {
    tls::init_crypto();
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    match dispatch(cli) {
        Ok(()) => 0,
        Err(e) => {
            tracing::error!("{e:#}");
            eprintln!("error: {e:#}");
            1
        }
    }
}

fn run_auth_command(
    paths: &Paths,
    action: &cli::AuthCommand,
    input: &mut dyn std::io::Read,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let store = cli::open_store(paths)?;
    let secs: u64 = get_effective(&store, "auth.signer_timeout_secs")?.parse()?;
    let level = get_effective(&store, "log.level")?;
    let _guard = logging::init(&paths.logs(), &level, false).ok();
    let auth = auth::Auth::new(vault::platform_store());
    cli::run_auth(
        action,
        &auth,
        std::time::Duration::from_secs(secs),
        input,
        out,
    )
}

fn run_device_command(
    paths: &Paths,
    action: &device_cli::DeviceCommand,
    input: &mut dyn std::io::Read,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let store = cli::open_store(paths)?;
    let level = get_effective(&store, "log.level")?;
    let _guard = logging::init(&paths.logs(), &level, false).ok();
    device_cli::run(
        action,
        &*clipboard::platform_sink(),
        &picker::PlatformPicker,
        input,
        out,
    )
}

#[cfg(target_os = "android")]
pub fn run_captured(args: Vec<String>, stdin: &str) -> String {
    let mut out: Vec<u8> = Vec::new();
    let result = (|| -> Result<()> {
        let cli = Cli::try_parse_from(args).map_err(|e| anyhow::anyhow!("{e}"))?;
        let paths = Paths::under(&android::files_dir()?);
        match cli.command {
            Some(Command::Auth { action }) => {
                let mut input = stdin.as_bytes();
                run_auth_command(&paths, &action, &mut input, &mut out)
            }
            Some(Command::Play {
                action:
                    cli::PlayCommand::Check {
                        url,
                        seconds,
                        software,
                        hardware,
                        null_audio,
                        variant_height,
                        json,
                    },
            }) => {
                android::use_context_without_activity()?;
                let text = play::run_check(&play::CheckRequest {
                    url: &url,
                    seconds,
                    software,
                    hardware,
                    null_audio,
                    variant_height,
                    json,
                })?;
                out.extend_from_slice(text.as_bytes());
                out.push(b'\n');
                Ok(())
            }
            Some(Command::Device { action }) => {
                let mut input = stdin.as_bytes();
                run_device_command(&paths, &action, &mut input, &mut out)
            }
            _ => anyhow::bail!("only auth, device and play check run through the instrumentation"),
        }
    })();
    let mut text = String::from_utf8_lossy(&out).into_owned();
    if let Err(e) = result {
        tracing::error!("{e:#}");
        text.push_str(&format!("error: {e:#}\n"));
    }
    text
}

fn open_page(spec: &str) -> Result<screen::Page> {
    let (name, arg) = match spec.split_once(':') {
        Some((name, arg)) => (name, Some(arg)),
        None => (spec, None),
    };
    screen::Page::parse(name, arg)
        .or_else(|| screen::route(&format!("/{spec}")).filter(|p| *p != screen::Page::NotFound))
        .with_context(|| format!("unknown page {spec:?} or a missing argument"))
}

fn still_view(name: &str) -> Result<app::StillView> {
    Ok(match name {
        "home" => app::StillView::Home,
        "login" => app::StillView::Login,
        "login-key" => app::StillView::LoginKey,
        "login-remote" => app::StillView::LoginRemote,
        "signup" => app::StillView::Signup,
        "signup-wallet" => app::StillView::SignupWallet,
        "signup-key" => app::StillView::SignupKey,
        "account" => app::StillView::Account,
        "account-errors" => app::StillView::AccountErrors,
        "watch" => app::StillView::Watch,
        "speed" => app::StillView::Speed,
        "comments" => app::StillView::Comments,
        "chat" => app::StillView::Chat,
        "chat-mention" => app::StillView::Mention,
        "chat-emoji" => app::StillView::Emoji,
        "emoji" => app::StillView::EmojiPicker,
        "share" => app::StillView::Share,
        "share-compose" => app::StillView::ShareCompose,
        "zap-custom" => app::StillView::ZapCustom,
        "zap" => app::StillView::Zap,
        "menu" => app::StillView::Menu,
        "account-menu" => app::StillView::AccountMenu,
        "create-menu" => app::StillView::CreateMenu,
        "language-menu" => app::StillView::LanguageMenu,
        other if other.starts_with("language-") => app::StillView::Language(
            i18n::find(&other["language-".len()..])
                .ok_or_else(|| anyhow::anyhow!("no translation for {other:?}"))?
                .code,
        ),
        "all" => app::StillView::AllVideos,
        "filters" => app::StillView::ListFilters,
        "clips" => app::StillView::Clips,
        "servers" => app::StillView::Servers,
        "streaming" => app::StillView::Streaming { manual: false },
        "streaming-own" => app::StillView::Streaming { manual: true },
        "streaming-two" => app::StillView::StreamingTwo,
        "live-topup" => app::StillView::LiveDialog(live_dashboard::Modal::Topup),
        "live-withdraw" => app::StillView::LiveDialog(live_dashboard::Modal::Withdraw),
        "live-transactions" => app::StillView::LiveDialog(live_dashboard::Modal::Transactions),
        "live-raid" => app::StillView::LiveDialog(live_dashboard::Modal::Raid),
        "stream-editor" => app::StillView::StreamEditor,
        "live-edit" => app::StillView::LiveEdit,
        "live-schedule" => app::StillView::LiveSchedule,
        "live-invoice" => app::StillView::LiveInvoice,
        other if other.starts_with("live-settings-") => app::StillView::LiveSettings(
            dashboard_settings::Tab::parse(&other["live-settings-".len()..])
                .ok_or_else(|| anyhow::anyhow!("unknown settings tab in {other:?}"))?,
        ),
        other => match other
            .strip_prefix("live-")
            .and_then(live_screen::Step::parse)
        {
            Some(step) => app::StillView::Live(step),
            None => anyhow::bail!(
                "unknown view {other:?}, use home, login, login-key, login-remote, signup, account, watch, comments, chat, chat-mention, chat-emoji, emoji, share, share-compose, zap, zap-custom, menu, account-menu, create-menu, language-menu, language-<code>, all, clips, servers, stream-editor, live-edit, live-schedule, live-invoice, live-settings-<tab>, streaming, streaming-own, streaming-two, live-topup, live-withdraw, live-transactions, live-raid or live-<step>"
            ),
        },
    })
}

fn dispatch(cli: Cli) -> Result<()> {
    let paths = Paths::resolve(cli.home.as_deref())?;
    let command = cli.command.unwrap_or(Command::Run {
        software: false,
        frames: None,
        seconds: None,
        width: None,
        height: None,
        page: None,
    });
    match command {
        Command::Check {
            width,
            height,
            scale,
            software,
            no_gpu,
            json,
        } => {
            let r = cli::check_report(width, height, scale, software, no_gpu);
            if json {
                println!("{}", serde_json::to_string_pretty(&r)?);
            } else {
                print!("{}", cli::render_check(&r));
            }
            if r.adapter_error.is_some() {
                anyhow::bail!("no usable adapter");
            }
            Ok(())
        }
        Command::History {
            steps,
            json,
            timed,
            width,
            height,
            scale,
            seconds,
            software,
        } => {
            let _guard = logging::init(&paths.logs(), "info", false)?;
            if !timed {
                return cli::run_history(&steps, json);
            }
            let store = cli::open_store(&paths)?;
            let (relays, wait) = cli::relay_settings(&store)?;
            let list = |key| config::parse_relay_list(key, &get_effective(&store, key)?);
            timed_history::run(
                &steps,
                timed_history::Walk {
                    setup: loader::Setup {
                        relays,
                        search_relays: list("account.search_relays")?,
                        provider_relays: list("account.provider_relays")?,
                        wait,
                        cache: event_cache::EventCache::none(),
                    },
                    images: paths.images(),
                    width,
                    height,
                    factor: scale,
                    dwell: std::time::Duration::from_secs_f32(seconds),
                    software,
                    json,
                },
            )
        }
        Command::Rects {
            width,
            height,
            fixture,
            now,
            page,
            viewer,
            view,
        } => {
            let view = match view.as_deref() {
                Some(name) => Some(still_view(name)?),
                None => None,
            };
            let mut page: screen::Page = {
                let name = page.split(':').next().unwrap_or("home").to_string();
                let arg = page.split_once(':').map(|p| p.1.to_string());
                screen::Page::parse(&name, arg.as_deref())
                    .with_context(|| format!("unknown page {page:?} or a missing argument"))?
            };
            let mut events = cli::read_fixtures(&fixture)?;
            let now = now.unwrap_or_else(|| events.iter().map(|e| e.created_at).max().unwrap_or(0));
            if let screen::Page::Stream(title)
            | screen::Page::Summary(title)
            | screen::Page::Popout(title) = &mut page
            {
                *title = model::show_titled(&mut events, title, now)
                    .context("no stream with that title")?;
            }
            if let screen::Page::Video(title) | screen::Page::Short(title) = &mut page {
                *title =
                    browse::video_titled(&events, title).context("no video with that title")?;
            }
            let boxes = rects::rects_from(
                &events,
                now,
                (width as f32, height as f32),
                page,
                viewer.as_deref(),
                view,
            );
            println!("{}", serde_json::to_string_pretty(&boxes)?);
            Ok(())
        }
        Command::Screens {
            page,
            relay,
            viewer,
            filter,
            json,
        } => {
            let store = cli::open_store(&paths)?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false).ok();
            let (relays, wait) = cli::relay_settings(&store)?;
            let search = get_effective(&store, "account.search_relays")?;
            let search_relays = if relay.is_empty() {
                config::parse_relay_list("account.search_relays", &search)?
            } else {
                relay.clone()
            };
            let provider_relays = if relay.is_empty() {
                config::parse_relay_list(
                    "account.provider_relays",
                    &get_effective(&store, "account.provider_relays")?,
                )?
            } else {
                relay.clone()
            };
            let relays = if relay.is_empty() { relays } else { relay };
            cli::run_screens(
                loader::Setup {
                    relays,
                    search_relays,
                    provider_relays,
                    wait,
                    cache: event_cache::EventCache::none(),
                },
                &page,
                viewer.as_deref(),
                filter.as_deref(),
                json,
            )
        }
        Command::Images { fixture, dir, max } => {
            let _guard = logging::init(&paths.logs(), "info", false)?;
            let store = cli::open_store(&paths)?;
            let (_, timeout) = cli::relay_settings(&store)?;
            let (gpu, _) = gpu::open(false).or_else(|_| gpu::open(true))?;
            let side = gpu.device.limits().max_texture_dimension_2d;
            tracing::info!(
                max_texture_side = side,
                source = "adapter limits",
                "image byte bound"
            );
            cli::run_images(&fixture, &dir, max, timeout, side)
        }
        Command::Events {
            relay,
            kind,
            limit,
            tag,
            search,
            json,
            out,
        } => {
            let _guard = logging::init(&paths.logs(), "info", false)?;
            let store = cli::open_store(&paths)?;
            let (configured, timeout) = cli::relay_settings(&store)?;
            let relay = match (relay.is_empty(), search.is_some()) {
                (false, _) => relay,
                (true, true) => cli::search_relay_setting(&store)?,
                (true, false) => configured,
            };
            cli::run_events(cli::EventsRequest {
                relays: &relay,
                kind,
                limit,
                tag,
                search,
                json,
                out_file: out.as_deref(),
                timeout,
            })
        }
        Command::Still {
            page,
            arg,
            fixture,
            viewer,
            images,
            now,
            width,
            height,
            scale,
            out,
            view,
            hover,
            live,
            seconds,
            core,
            software,
        } => {
            let view = still_view(view.as_str())?;
            let hover = hover
                .map(|at| {
                    let (x, y) = at.split_once(',').context("--hover takes X,Y")?;
                    anyhow::Ok((x.trim().parse()?, y.trim().parse()?))
                })
                .transpose()?;
            let store = cli::open_store(&paths)?;
            let theme = get_effective(&store, "ui.theme")?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false).ok();
            let mut page = match &arg {
                Some(arg) => screen::Page::parse(&page, Some(arg))
                    .with_context(|| format!("unknown page {page:?} or a missing argument"))?,
                None => open_page(&page)?,
            };
            let mut events = cli::read_fixtures(&fixture)?;
            let now = now.unwrap_or_else(|| events.iter().map(|e| e.created_at).max().unwrap_or(0));
            if let screen::Page::Stream(wanted)
            | screen::Page::Summary(wanted)
            | screen::Page::Popout(wanted) = &mut page
                && let Some(id) = model::show_titled(&mut events, wanted, now)
            {
                *wanted = id;
            }
            if let screen::Page::Video(wanted) | screen::Page::Short(wanted) = &mut page
                && let Some(key) = browse::video_titled(&events, wanted)
            {
                *wanted = key;
            }
            let social = browse::Social::from_events(&events, now, viewer.as_deref());
            let streams = match &live {
                Some(u) => vec![app::live_stream(u)],
                None => model::streams_from(&events),
            };
            tracing::info!(
                page = page.name(),
                events = events.len(),
                streams = streams.len(),
                now,
                "still"
            );
            let (gpu, _) = gpu::open(software)?;
            let core = match &core {
                Some(url) => {
                    let mut text = String::new();
                    std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
                    Some(app::Core {
                        api_url: config::parse_api_url(url)?,
                        nsec: text,
                    })
                }
                None => None,
            };
            app::write_still(
                gpu,
                app::StillRequest {
                    out: &out,
                    width,
                    height,
                    factor: scale,
                    theme: &theme,
                    page,
                    streams,
                    events: &events,
                    social,
                    viewer: viewer.as_deref(),
                    now,
                    image_dir: images.as_deref(),
                    view,
                    hover,
                    live: live.as_deref().map(|url| app::Live { url, seconds }),
                    core,
                },
            )?;
            println!(
                "wrote {} ({width}x{height} px, scale {scale})",
                out.display()
            );
            Ok(())
        }
        Command::Play {
            action:
                cli::PlayCommand::Plan {
                    page,
                    fixture,
                    longest_side,
                    json,
                },
        } => {
            let page = open_page(&page)?;
            let key = page.clip().context("play plan takes a video or a short")?;
            let store = cli::open_store(&paths)?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false)?;
            let events = if fixture.is_empty() {
                cli::watched_events(&store, &page)?
            } else {
                cli::read_fixtures(&fixture)?
            };
            let key = browse::video_titled(&events, key).context("no such video was found")?;
            let videos = browse::videos_from(&events);
            let video = videos.iter().find(|v| v.key == key).context("no video")?;
            let decodes = lumina::decodes();
            let device = sources::Device {
                longest_side,
                decodes: &decodes,
            };
            println!("{}", cli::plan_text(video, &device, json)?);
            if sources::playable(&video.sources, &device).is_empty() {
                anyhow::bail!("nothing in this video can play here");
            }
            Ok(())
        }
        Command::Play {
            action:
                cli::PlayCommand::Check {
                    url,
                    seconds,
                    software,
                    hardware,
                    null_audio,
                    variant_height,
                    json,
                },
        } => {
            let store = cli::open_store(&paths)?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false)?;
            let text = play::run_check(&play::CheckRequest {
                url: &url,
                seconds,
                software,
                hardware,
                null_audio,
                variant_height,
                json,
            })?;
            println!("{text}");
            Ok(())
        }
        Command::Log { lines } => {
            for l in logging::tail(&paths.logs(), lines)? {
                println!("{l}");
            }
            Ok(())
        }
        Command::Auth { action } => {
            let mut stdin = std::io::stdin();
            let mut stdout = std::io::stdout();
            run_auth_command(&paths, &action, &mut stdin, &mut stdout)
        }
        Command::Device { action } => {
            let mut stdin = std::io::stdin();
            let mut stdout = std::io::stdout();
            run_device_command(&paths, &action, &mut stdin, &mut stdout)
        }
        Command::Chat {
            stream,
            suggest,
            seconds,
            relay,
            json,
            say,
        } => {
            let store = cli::open_store(&paths)?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false).ok();
            let (setting, wait) = cli::relay_settings(&store)?;
            let nsec = match &say {
                Some(_) => Some(chat_cli::read_nsec(&mut std::io::stdin())?),
                None => None,
            };
            chat_cli::run_chat(
                chat_cli::ChatRequest {
                    stream: &stream,
                    seconds,
                    relays: &relay,
                    setting_relays: &setting,
                    json,
                    say: say.as_deref(),
                    suggest: suggest.as_deref(),
                    nsec: nsec.as_deref(),
                    publish_wait: wait,
                },
                &mut std::io::stdout(),
            )
        }
        Command::Zap {
            stream,
            sats,
            comment,
            lnurl,
            relay,
            dry_run,
            resolve,
            json,
        } => {
            let store = cli::open_store(&paths)?;
            let level = get_effective(&store, "log.level")?;
            let _guard = logging::init(&paths.logs(), &level, false).ok();
            let (setting, wait) = cli::relay_settings(&store)?;
            let secs: u64 = get_effective(&store, "auth.signer_timeout_secs")?.parse()?;
            let auth = auth::Auth::new(vault::platform_store());
            chat_cli::run_zap(
                chat_cli::ZapRequestArgs {
                    stream: &stream,
                    sats,
                    comment: &comment,
                    lnurl: &lnurl,
                    relays: &relay,
                    setting_relays: &setting,
                    dry_run,
                    resolve,
                    json,
                    timeout: wait,
                    auth: Some(&auth),
                    signer_timeout: std::time::Duration::from_secs(secs),
                },
                &mut std::io::stdout(),
            )
        }
        Command::Profile { action } => {
            let store = cli::open_store(&paths)?;
            let _guard =
                logging::init(&paths.logs(), &get_effective(&store, "log.level")?, false).ok();
            let (relays, wait) = cli::relay_settings(&store)?;
            let secs: u64 = get_effective(&store, "auth.signer_timeout_secs")?.parse()?;
            let auth = auth::Auth::new(vault::platform_store());
            let ctx = profile_cli::ProfileContext {
                auth: &auth,
                relays: &relays,
                wait,
                timeout: std::time::Duration::from_secs(secs),
            };
            profile_cli::run_profile(&action, &ctx, &mut std::io::stdin(), &mut std::io::stdout())
        }
        Command::Upload { action } => {
            let store = cli::open_store(&paths)?;
            let _guard =
                logging::init(&paths.logs(), &get_effective(&store, "log.level")?, false).ok();
            let (relays, wait) = cli::relay_settings(&store)?;
            let secs: u64 = get_effective(&store, "auth.signer_timeout_secs")?.parse()?;
            let auth = auth::Auth::new(vault::platform_store());
            let ctx = profile_cli::ProfileContext {
                auth: &auth,
                relays: &relays,
                wait,
                timeout: std::time::Duration::from_secs(secs),
            };
            upload_cli::run_upload(&action, &ctx, &mut std::io::stdout())
        }
        Command::Config { action } => {
            let store = cli::open_store(&paths)?;
            cli::run_config(&action, &store, &mut std::io::stdout())
        }
        Command::Live { action } => {
            let store = cli::open_store(&paths)?;
            let _guard =
                logging::init(&paths.logs(), &get_effective(&store, "log.level")?, false).ok();
            let common = action.common();
            let api_url = match &common.api {
                Some(u) => config::parse_api_url(u)?,
                None => config::parse_api_url(&get_effective(&store, "live.api_url")?)?,
            };
            let timeout = std::time::Duration::from_secs(
                get_effective(&store, "live.api_timeout_secs")?.parse()?,
            );
            let signer_timeout = std::time::Duration::from_secs(
                get_effective(&store, "auth.signer_timeout_secs")?.parse()?,
            );
            let (mut relays, wait) = cli::relay_settings(&store)?;
            if !common.relay.is_empty() {
                relays.clone_from(&common.relay);
            }
            let auth = auth::Auth::new(vault::platform_store());
            let ctx = live_cli::LiveContext {
                relays: &relays,
                wait,
                api_url: &api_url,
                timeout,
                signer_timeout,
                auth: &auth,
                nsec: None,
            };
            live_cli::run_live(&action, &ctx, &mut std::io::stdin(), &mut std::io::stdout())
        }
        Command::Run {
            software,
            frames,
            seconds,
            width,
            height,
            page,
        } => {
            let size = width.zip(height);
            let page = page.as_deref().map(open_page).transpose()?;
            run_gui(
                &paths,
                GuiArgs {
                    software,
                    frames,
                    seconds,
                    size,
                    console: true,
                    page,
                },
                None,
            )
        }
    }
}

pub struct GuiArgs {
    pub software: bool,
    pub frames: Option<u32>,
    pub seconds: Option<f32>,
    pub size: Option<(u32, u32)>,
    pub console: bool,
    pub page: Option<screen::Page>,
}

pub fn run_gui(
    paths: &Paths,
    args: GuiArgs,
    event_loop: Option<winit::event_loop::EventLoop<()>>,
) -> Result<()> {
    tls::init_crypto();
    let store = cli::open_store(paths)?;
    let values = effective(&store)?;
    let level = values["log.level"].clone();
    let _guard = logging::init(&paths.logs(), &level, args.console)?;
    logging::log_startup(&logging::Startup {
        platform: cli::platform(),
        data: paths.data.clone(),
        config: paths.config.clone(),
        logs: paths.logs(),
        store: paths.store(),
        settings: config::redacted(&values).into_iter().collect(),
    });
    let scale_override = match values["ui.scale"].as_str() {
        "auto" => None,
        v => v.parse::<f32>().ok(),
    };
    let secs: u64 = values["auth.signer_timeout_secs"].parse()?;
    let relay_secs: u64 = values["account.relay_timeout_secs"].parse()?;
    let relays = config::parse_relays(&values["account.relays"])?;
    let cache = event_cache::EventCache::open(&paths.events()).unwrap_or_else(|e| {
        tracing::error!("event cache: {e:#}");
        event_cache::EventCache::none()
    });
    let loader = loader::Setup {
        relays: relays.clone(),
        search_relays: config::parse_relay_list(
            "account.search_relays",
            &values["account.search_relays"],
        )?,
        provider_relays: config::parse_relay_list(
            "account.provider_relays",
            &values["account.provider_relays"],
        )?,
        wait: std::time::Duration::from_secs(relay_secs),
        cache: cache.clone(),
    };
    let mut controller = session::Controller::new(
        auth::Auth::new(vault::platform_store()),
        std::time::Duration::from_secs(secs),
        std::time::Duration::from_secs(relay_secs),
        relays,
    )?;
    controller.use_cache(cache);
    controller.configure_live(
        &config::parse_api_url(&values["live.api_url"])?,
        std::time::Duration::from_secs(values["live.api_timeout_secs"].parse()?),
    );
    window::run(
        window::Options {
            theme: values["ui.theme"].clone(),
            accent: values["ui.accent"].clone(),
            settings: Some(std::rc::Rc::new(store)),
            scale_override,
            software: args.software,
            size: args.size,
            frames: args.frames,
            seconds: args.seconds,
            controller: Some(controller),
            loader: Some(loader),
            image_cache: paths.images(),
            page: args.page,
        },
        event_loop,
    )
}

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    tls::init_crypto();
    let Some(home) = app.internal_data_path() else {
        return;
    };
    let paths = Paths::under(&home);
    let activity = app.clone();
    let event_loop = match winit::event_loop::EventLoop::builder()
        .with_android_app(app)
        .build()
    {
        Ok(el) => el,
        Err(_) => return,
    };
    let args = GuiArgs {
        software: false,
        frames: None,
        seconds: None,
        size: None,
        console: false,
        page: None,
    };
    glasswork::render::set_device_opener(lumina_video_core::android_gpu::open_device);
    if let Err(e) = android::keep_activity(&activity) {
        eprintln!("keeping the activity: {e:#}");
    }
    if let Err(e) = run_gui(&paths, args, Some(event_loop)) {
        tracing::error!("{e:#}");
    }
}
