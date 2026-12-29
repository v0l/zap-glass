mod common;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glass_bench::core::input::{Button, Event, Point};
use glass_bench::widgets::{FixedMeasure, Id};
use nostr::key::Keys;
use serde_json::json;
use sha2::{Digest, Sha256};
use zap_glass::app::{App, scale_for};
use zap_glass::auth::Auth;
use zap_glass::picker::{Picking, PickingFile, PicturePicker};
use zap_glass::profile_cli::ProfileContext;
use zap_glass::screen::Page;
use zap_glass::session::Controller;
use zap_glass::upload_cli::{UploadCommand, run_upload};
use zap_glass::upload_page as page;
use zap_glass::vault::MemoryStore;

type Blobs = Arc<Mutex<HashMap<String, (String, Vec<u8>)>>>;

fn answer(mut stream: TcpStream, base: &str, blobs: &Blobs) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let (mut length, mut mime, mut range, mut signed) = (0, String::new(), None, false);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().ok()?,
            "content-type" => mime = value.to_string(),
            "authorization" => signed = value.starts_with("Nostr "),
            "range" => {
                let (from, to) = value.strip_prefix("bytes=")?.split_once('-')?;
                range = Some((from.parse::<usize>().ok()?, to.parse::<usize>().ok()));
            }
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let mut words = first.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    let describe = |hash: &str, mime: &str, size: usize| json!({"url": format!("{base}/{hash}"), "sha256": hash, "size": size, "type": mime, "uploaded": 1});
    let reply = |status: &str, kind: &str, extra: &str, body: &[u8]| {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{extra}Accept-Ranges: bytes\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let mut out = head.into_bytes();
        if method != "HEAD" {
            out.extend_from_slice(body);
        }
        out
    };
    let out = if method == "PUT" && path == "/upload" && signed {
        let hash: String = Sha256::digest(&body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let said = describe(&hash, &mime, body.len()).to_string();
        blobs.lock().ok()?.insert(hash, (mime, body));
        reply("200 OK", "application/json", "", said.as_bytes())
    } else if path.starts_with("/list/") && signed {
        let list: Vec<_> = blobs
            .lock()
            .ok()?
            .iter()
            .map(|(hash, (mime, data))| describe(hash, mime, data.len()))
            .collect();
        let said = serde_json::to_string(&list).ok()?;
        reply("200 OK", "application/json", "", said.as_bytes())
    } else if let Some((mime, data)) = blobs.lock().ok()?.get(&path[1..]) {
        match range {
            Some((from, to)) if from < data.len() => {
                let to = to.unwrap_or(data.len() - 1).min(data.len() - 1);
                let span = format!("Content-Range: bytes {from}-{to}/{}\r\n", data.len());
                reply("206 Partial Content", mime, &span, &data[from..=to])
            }
            _ => reply("200 OK", mime, "", data),
        }
    } else {
        reply("404 Not Found", "text/plain", "", b"no")
    };
    stream.write_all(&out).ok()
}

fn blossom() -> (String, Blobs) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let blobs: Blobs = Blobs::default();
    let (at, held) = (base.clone(), blobs.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (at, held) = (at.clone(), held.clone());
            std::thread::spawn(move || answer(stream.unwrap(), &at, &held));
        }
    });
    (base, blobs)
}

fn clip(dir: &Path) -> PathBuf {
    common::need("ffmpeg");
    let out = dir.join("clip.mp4");
    let made = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "lavfi", "-i"])
        .arg("testsrc=size=320x180:rate=10:duration=3")
        .args(["-c:v", "mpeg4", "-movflags", "+faststart"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(made.success());
    out
}

fn signed_in() -> Auth {
    let auth = Auth::new(Box::new(MemoryStore::default()));
    auth.login_local(&Keys::generate()).unwrap();
    auth
}

fn cli(auth: &Auth, relays: &[String], command: UploadCommand) -> anyhow::Result<String> {
    let ctx = ProfileContext {
        auth,
        relays,
        wait: Duration::from_secs(5),
        timeout: Duration::from_secs(10),
    };
    let mut out = Vec::new();
    let done = run_upload(&command, &ctx, &mut out);
    let text = String::from_utf8(out).unwrap();
    done.map(|()| text.clone())
        .map_err(|e| anyhow::anyhow!("{e:#}\n{text}"))
}

#[test]
fn the_cli_lists_a_server_uploads_to_it_and_publishes_the_video() {
    let relay = common::LocalRelay::start(None);
    let relays = vec![relay.url.clone()];
    let (server, blobs) = blossom();
    let dir = tempfile::tempdir().unwrap();
    let auth = signed_in();

    let listed = cli(
        &auth,
        &relays,
        UploadCommand::Servers {
            add: Some(server.clone()),
            remove: None,
            json: false,
        },
    )
    .unwrap();
    assert_eq!(listed, format!("{server}/\n"));

    let refused = cli(
        &auth,
        &relays,
        UploadCommand::Publish {
            video: dir.path().join("missing.mp4"),
            title: "no".into(),
            summary: String::new(),
            thumb: None,
            server: Vec::new(),
            json: false,
        },
    )
    .unwrap_err();
    assert!(refused.to_string().contains("too short"), "{refused}");
    assert!(blobs.lock().unwrap().is_empty());

    let out = cli(
        &auth,
        &relays,
        UploadCommand::Publish {
            video: clip(dir.path()),
            title: "A test video".into(),
            summary: "About it".into(),
            thumb: None,
            server: Vec::new(),
            json: false,
        },
    )
    .unwrap();
    println!("{out}");
    assert!(out.contains("320x180 3s"), "{out}");
    assert!(out.contains("published kind 22"), "{out}");
    let mimes: Vec<String> = blobs
        .lock()
        .unwrap()
        .values()
        .map(|b| b.0.clone())
        .collect();
    assert!(mimes.contains(&"video/mp4".to_string()), "{mimes:?}");
    assert!(mimes.contains(&"image/jpeg".to_string()), "{mimes:?}");

    let files = cli(&auth, &relays, UploadCommand::Files { json: false }).unwrap();
    assert_eq!(files.lines().count(), 2, "{files}");

    let removed = cli(
        &auth,
        &relays,
        UploadCommand::Servers {
            add: None,
            remove: Some(server),
            json: true,
        },
    )
    .unwrap();
    assert!(removed.contains("nostr.download"), "{removed}");
}

struct Chosen(PathBuf);

impl PicturePicker for Chosen {
    fn pick(&self) -> Picking {
        let data = std::fs::read(&self.0).ok();
        Box::pin(async { Ok(data) })
    }

    fn pick_video(&self) -> PickingFile {
        let path = self.0.clone();
        Box::pin(async { Ok(Some(path)) })
    }
}

fn frames(app: &mut App, events: &[Event]) {
    let mut m = FixedMeasure::default();
    app.frame(events, 1.0 / 60.0, &mut m);
    for _ in 0..3 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
}

fn tap(app: &mut App, id: Id) {
    let r = app.ui.tree.nodes[app.ui.tree.find(id).expect("control shown") as usize].rect;
    let (x, y) = r.center();
    let button = |down| Event::PointerButton {
        button: Button::Left,
        down,
    };
    frames(app, &[Event::PointerMoved(Point { x, y })]);
    frames(app, &[button(true)]);
    frames(app, &[button(false)]);
}

fn until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let started = Instant::now();
    while !done(app) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{what}: {:?}",
            app.shell.upload
        );
        std::thread::sleep(Duration::from_millis(20));
        frames(app, &[]);
    }
}

#[test]
fn the_stream_editor_uploads_the_picked_cover_to_your_blossom_server() {
    use zap_glass::dashboard_editor as editor;
    use zap_glass::live_dashboard::own_host;

    let relay = common::LocalRelay::start(None);
    let relays = vec![relay.url.clone()];
    let (server, blobs) = blossom();
    let auth = signed_in();
    cli(
        &auth,
        &relays,
        UploadCommand::Servers {
            add: Some(server.clone()),
            remove: None,
            json: false,
        },
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let picture = dir.path().join("cover.png");
    std::fs::write(&picture, b"\x89PNG\r\n\x1a\ncover").unwrap();
    let mut c = Controller::new(
        auth,
        Duration::from_secs(10),
        Duration::from_secs(5),
        relays,
    )
    .unwrap();
    c.set_picker(Arc::new(Chosen(picture)));
    c.configure_live(&server, Duration::from_secs(5));
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(1280.0, 2400.0, 1.0),
        Page::Live,
        Vec::new(),
        0,
    );
    app.attach(c);
    frames(&mut app, &[]);
    until(&mut app, "signed in", |a| a.account.session.is_some());
    app.live.account = Some(zap_glass::live_screen::stills_account());
    frames(&mut app, &[]);
    tap(&mut app, own_host());
    tap(&mut app, editor::upload());
    until(&mut app, "cover uploaded", |a| !a.live.editor.uploading);
    assert_eq!(app.live.editor.upload_error, "");
    assert!(app.live.editor.draft.image.starts_with(&server));
    assert_eq!(blobs.lock().unwrap().len(), 1);
}

#[test]
fn the_page_uploads_generates_a_thumbnail_and_publishes() {
    let relay = common::LocalRelay::start(None);
    let relays = vec![relay.url.clone()];
    let (server, blobs) = blossom();
    let dir = tempfile::tempdir().unwrap();
    let mut c = Controller::new(
        signed_in(),
        Duration::from_secs(10),
        Duration::from_secs(5),
        relays,
    )
    .unwrap();
    c.set_picker(Arc::new(Chosen(clip(dir.path()))));
    let mut app = App::with_view(
        zap_glass::theme::app_look(),
        scale_for(1280.0, 2400.0, 1.0),
        Page::Upload,
        Vec::new(),
        0,
    );
    app.attach(c);
    frames(&mut app, &[]);
    until(&mut app, "signed in", |a| a.account.session.is_some());

    tap(&mut app, page::manage());
    app.ui
        .field_mut(app.shell.upload.server_field())
        .set_text(&server);
    frames(&mut app, &[]);
    tap(&mut app, page::server_add());
    until(&mut app, "server listed", |a| {
        a.shell.upload.server_urls() == [format!("{server}/")]
    });
    tap(&mut app, page::servers_close());

    tap(&mut app, page::video());
    until(&mut app, "video uploaded", |a| {
        a.shell.upload.video_url().is_some()
    });
    tap(&mut app, page::generate());
    until(&mut app, "thumbnail uploaded", |a| {
        a.shell
            .upload
            .uploads()
            .iter()
            .filter(|u| u.blob().is_some())
            .count()
            == 2
    });
    assert_eq!(blobs.lock().unwrap().len(), 2);

    tap(&mut app, page::choose_file());
    until(&mut app, "files listed", |a| {
        a.shell.upload.remote.len() == 2
    });
    let video = app
        .shell
        .upload
        .remote
        .iter()
        .position(|f| f.mime == "video/mp4")
        .unwrap();
    tap(&mut app, page::file_tile(video));
    tap(&mut app, page::files_select());
    until(&mut app, "picked file added", |a| {
        a.shell.upload.items.len() == 3
    });
    let picked = app.shell.upload.items[2].0;
    tap(&mut app, page::delete(picked));
    assert_eq!(app.shell.upload.items.len(), 2);

    let title = app.shell.upload.title_field();
    app.ui.field_mut(title).set_text("A test video");
    frames(&mut app, &[]);
    tap(&mut app, page::publish_button());
    until(&mut app, "published", |a| {
        matches!(a.shell.page, Page::Video(_))
    });
}
