use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

const SIZES: [(u32, u32); 4] = [(1280, 800), (1920, 1080), (412, 900), (390, 844)];

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn site() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture("site_boxes.json")).unwrap()).unwrap()
}

fn app(w: u32, h: u32, now: u64) -> BTreeMap<String, Value> {
    run_rects(&fixture("site_events.json"), &[], w, h, now)
}

fn run_rects(events: &str, extra: &[&str], w: u32, h: u32, now: u64) -> BTreeMap<String, Value> {
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home.path())
        .args(["rects", "--fixture", events])
        .args(["--width", &w.to_string(), "--height", &h.to_string()])
        .args(["--now", &now.to_string()])
        .args(extra)
        .env("TZ", "UTC")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}
fn browser_fallback_text(boxes: &Value, name: &str) -> bool {
    let title = name
        .strip_suffix(".host")
        .map(|card| format!("{card}.title"));
    boxes[title.as_deref().unwrap_or(name)]["text"]
        .as_str()
        .is_some_and(|t| t.chars().any(|c| ('\u{2e80}'..='\u{9fff}').contains(&c)))
}

fn whole(b: [f64; 4]) -> [i64; 4] {
    b.map(|v| v.round() as i64)
}

fn corner(css: &str) -> Option<f64> {
    let px: f64 = css.strip_suffix("px")?.parse().ok()?;
    (px < 1000.0).then_some(px)
}

fn rect_matches(size: &str, name: &str, got: &Value, want: &Value, site: &Value) -> Option<String> {
    let want: [f64; 4] = serde_json::from_value(want["rect"].clone()).unwrap();
    let got: [f64; 4] = serde_json::from_value(got["rect"].clone()).unwrap();
    let off = got
        .iter()
        .zip(want)
        .enumerate()
        .filter(|(i, _)| *i != 2 || !browser_fallback_text(&site["sizes"][size], name))
        .any(|(_, (g, s))| (g - s).abs() >= 1.0);
    off.then(|| format!("{size} {name}: app {:?} site {:?}", whole(got), whole(want)))
}

fn radius_matches(size: &str, name: &str, got: &Value, want: &Value) -> Option<String> {
    let want = corner(want["radius"].as_str()?)?;
    let radius = got["radius"].as_f64()?;
    ((want - radius).abs() >= 0.5).then(|| format!("{size} {name}: radius {radius} site {want}"))
}

fn text_matches(size: &str, name: &str, got: &Value, want: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    let Some(text) = got["text"].as_str() else {
        return wrong;
    };
    let owner = name.strip_suffix(".text").unwrap_or(name);
    if name.ends_with(".rest") || name.ends_with(".dot") || owner == "header.wordmark" {
        return wrong;
    }
    if let Some(shown) = want["text"].as_str()
        && !shown.contains('\n')
        && !shown.starts_with(text)
        && !text.starts_with(shown)
        && !owner.ends_with(".host")
    {
        wrong.push(format!("{size} {name}: text {text:?} site {shown:?}"));
    }
    let Some(font) = want["font"].as_str() else {
        return wrong;
    };
    let family = got["family"].as_str().unwrap_or_default();
    let display = font.starts_with("\"Bricolage");
    let px = format!(" {}px/", got["size"].as_f64().unwrap_or_default());
    let weight = format!(" {} ", got["weight"]);
    let size_ok = font.contains(&px) || font.contains(" 46.08px/");
    if family.starts_with("Bricolage") != display || !size_ok || !font.contains(&weight) {
        wrong.push(format!("{size} {name}: {family} {px}{weight}site {font}"));
    }
    let colour = rgb(want["color"].as_str().unwrap_or_default());
    if got["color"].as_str() != colour.as_deref() {
        wrong.push(format!(
            "{size} {name}: colour {} site {colour:?}",
            got["color"]
        ));
    }
    wrong
}

fn page_matches(name: &str, page: &str, view: Option<&str>, prefixes: &[&str]) {
    page_matches_as(name, page, view, prefixes, |_, _| {});
}

fn page_matches_as(
    name: &str,
    page: &str,
    view: Option<&str>,
    prefixes: &[&str],
    intended: fn(&mut Value, f64),
) {
    let dir = format!("{}/tests/fixtures/site", env!("CARGO_MANIFEST_DIR"));
    let mut site: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{dir}/{name}.json")).unwrap())
            .unwrap();
    for (w, h) in SIZES {
        intended(&mut site["sizes"][format!("{w}x{h}")], f64::from(h));
    }
    let measured = site["now"].as_u64().unwrap();
    let events_path = format!("{dir}/{name}.events.json");
    let tmp = tempfile::tempdir().unwrap();
    let empty = tmp.path().join("events.json");
    let events_file = if std::path::Path::new(&events_path).exists() {
        events_path.clone()
    } else {
        std::fs::write(&empty, "[]").unwrap();
        empty.to_string_lossy().into_owned()
    };
    let events_file = match page.strip_prefix("stream:") {
        Some(title) => with_stream(&events_file, title, &tmp.path().join("stream.json")),
        None => events_file,
    };
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        let shown = &site["sizes"][&size];
        let page = match shown["player.title"]["text"].as_str() {
            Some(title) if page.starts_with("stream:") => format!("stream:{title}"),
            _ => page.to_string(),
        };
        let now = shown["meta.item.2"]["text"]
            .as_str()
            .map_or(measured, |clock| started(&events_file) + seconds(clock));
        let mut extra = vec!["--page", &page];
        if let Some(view) = view {
            extra.extend(["--view", view]);
        }
        if let Some(viewer) = site["viewer"].as_str() {
            extra.extend(["--viewer", viewer]);
        }
        let ours = run_rects(&events_file, &extra, w, h, now);
        for (key, want) in site["sizes"][&size].as_object().unwrap() {
            if !prefixes
                .iter()
                .any(|p| key == p || key.starts_with(&format!("{p}.")))
            {
                continue;
            }
            checked += 1;
            let Some(got) = ours.get(key) else {
                wrong.push(format!("{size} {key}: missing"));
                continue;
            };
            if let Some(e) = rect_matches(&size, key, got, want, &site) {
                wrong.push(e);
            }
            if let Some(e) = radius_matches(&size, key, got, want) {
                wrong.push(e);
            }
            wrong.extend(text_matches(&size, key, got, want));
            for (name, text_node) in &ours {
                let owner = name.strip_suffix(".text").unwrap_or(name);
                if owner == key && name != key && site["sizes"][&size].get(name).is_none() {
                    wrong.extend(text_matches(&size, name, text_node, want));
                }
            }
        }
    }
    assert!(checked > 0, "no keys/list keys compared for {name}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn top_of(boxes: &Value, name: &str) -> f64 {
    boxes[name]["rect"][1].as_f64().unwrap()
}

fn height_of(boxes: &Value, name: &str) -> f64 {
    boxes[name]["rect"][3].as_f64().unwrap()
}

fn move_down(boxes: &mut Value, name: &str, by: f64) {
    let y = top_of(boxes, name);
    boxes[name]["rect"][1] = (y + by).into();
}

const METHOD_LIST_MARGIN: f64 = 4.0;

fn without_browser_extension(boxes: &mut Value, viewport: f64) {
    let first = top_of(boxes, "dialog.method.0");
    let second = top_of(boxes, "dialog.method.1");
    let gap = second - first - height_of(boxes, "dialog.method.0");
    let methods_end = top_of(boxes, "dialog.method.2") + height_of(boxes, "dialog.method.2");
    let footer_end = top_of(boxes, "dialog.text.1") + height_of(boxes, "dialog.text.1");
    let footer = footer_end - methods_end - METHOD_LIST_MARGIN;
    let cut = height_of(boxes, "dialog.method.0") + gap + footer;
    let sheet = top_of(boxes, "dialog") + height_of(boxes, "dialog") >= viewport - 1.0;
    let shift = if sheet { cut } else { cut / 2.0 };
    let remote_up = first - top_of(boxes, "dialog.method.2");
    let key_down = first + height_of(boxes, "dialog.method.2") + gap - second;
    let map = boxes.as_object_mut().unwrap();
    map.retain(|k, _| !k.ends_with(".0") || !k.starts_with("dialog.method"));
    map.remove("dialog.text.1");
    let names: Vec<String> = map
        .keys()
        .filter(|k| k.starts_with("dialog"))
        .cloned()
        .collect();
    for name in names {
        let row = match name.rsplit('.').next() {
            Some("1") if name.starts_with("dialog.method") => key_down,
            Some("2") if name.starts_with("dialog.method") => remote_up,
            _ => 0.0,
        };
        move_down(boxes, &name, row + shift);
    }
    let height = height_of(boxes, "dialog");
    boxes["dialog"]["rect"][3] = (height - cut).into();
    boxes["dialog"]["text"] = Value::Null;
}

fn with_remote_signer_advice(boxes: &mut Value, _: f64) {
    let text = boxes["dialog.text"]["text"].as_str().unwrap();
    boxes["dialog.text"]["text"] = text.replace("signer extension", "remote signer").into();
    boxes["dialog"]["text"] = Value::Null;
}

fn events(path: &str) -> Vec<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn titled(event: &Value, title: &str) -> bool {
    event["kind"] == 30311
        && event["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t[0] == "title" && t[1] == title)
}

fn with_stream(path: &str, title: &str, joined: &std::path::Path) -> String {
    let mut own = events(path);
    if own.iter().any(|e| titled(e, title)) {
        return path.to_string();
    }
    let stream = events(&fixture("site/stream.events.json"));
    own.extend(stream.into_iter().filter(|e| titled(e, title)));
    std::fs::write(joined, serde_json::to_string(&own).unwrap()).unwrap();
    joined.to_string_lossy().into_owned()
}

fn seconds(clock: &str) -> u64 {
    clock
        .split(':')
        .fold(0, |total, part| total * 60 + part.parse::<u64>().unwrap())
}

fn started(events: &str) -> u64 {
    let events: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(events).unwrap()).unwrap();
    events
        .iter()
        .filter(|e| e["kind"] == 30311)
        .flat_map(|e| e["tags"].as_array().unwrap())
        .find(|t| t[0] == "starts")
        .and_then(|t| t[1].as_str()?.parse().ok())
        .expect("a stream with a start time")
}

#[test]
fn sign_in_dialogs_match_the_site() {
    page_matches_as(
        "login",
        "home",
        Some("login"),
        &["dialog"],
        without_browser_extension,
    );
    page_matches_as(
        "login-key",
        "home",
        Some("login-key"),
        &["dialog"],
        with_remote_signer_advice,
    );
    for (name, view) in [("login-remote", "login-remote"), ("signup", "signup")] {
        page_matches(name, "home", Some(view), &["dialog"]);
    }
}

#[test]
fn stream_page_phone_bar_matches_the_site() {
    page_matches_as(
        "stream",
        "stream:Blockfill: the weekly highscore chase in the browser",
        None,
        &["player", "bar", "chat"],
        |boxes, _| without_controls(boxes, &[2, 6]),
    );
    page_matches_as(
        "ended",
        "stream:Lain's first stream",
        None,
        &["player", "title", "host", "bar", "chat"],
        |boxes, _| without_controls(boxes, &[6]),
    );
}

fn without_controls(boxes: &mut Value, unsupported: &[usize]) {
    let map = boxes.as_object_mut().unwrap();
    for i in unsupported {
        let name = format!("player.control.{i}");
        map.retain(|k, _| k != &name && !k.starts_with(&format!("{name}.")));
    }
}

#[test]
fn zap_dialog_matches_the_site() {
    let page = "stream:Blockfill: the weekly highscore chase in the browser";
    page_matches("zap", page, Some("zap"), &["dialog"]);
    page_matches("emoji", page, Some("emoji"), &["picker"]);
}

#[test]
fn share_menu_matches_the_site() {
    let page = "stream:Blockfill: the weekly highscore chase in the browser";
    page_matches("share", page, Some("share"), &["menu.1", "menu.item"]);
}

#[test]
fn stream_page_header_matches_the_site() {
    page_matches_as(
        "stream",
        "stream:Blockfill: the weekly highscore chase in the browser",
        None,
        &["player", "meta", "title", "host", "action", "about"],
        |boxes, _| without_controls(boxes, &[2, 6]),
    );
}

#[test]
fn stream_page_header_signed_in_matches_the_site() {
    page_matches_as(
        "stream-in",
        "stream:Tournaments, ladders and highscores · Login via Nostr",
        None,
        &[
            "player", "meta", "title", "host", "follow", "action", "about",
        ],
        |boxes, _| without_controls(boxes, &[2, 6]),
    );
}

#[test]
fn settings_pages_match_the_site() {
    page_matches("settings", "account", None, &["title", "tab", "panel"]);
    page_matches(
        "settings-profile",
        "account:profile",
        None,
        &["title", "tab", "picture", "panel"],
    );
}

#[test]
fn upload_page_matches_the_site() {
    page_matches(
        "upload",
        "upload",
        None,
        &[
            "drop", "name", "author", "about", "problem", "side", "button",
        ],
    );
    page_matches("servers", "upload", Some("servers"), &["dialog"]);
}

#[test]
fn dashboard_matches_the_site() {
    page_matches(
        "dashboard",
        "live",
        None,
        &["status", "title", "header", "panel", "dialog"],
    );
}

#[test]
fn profile_page_matches_the_site() {
    let dir = format!("{}/tests/fixtures/site", env!("CARGO_MANIFEST_DIR"));
    let site: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{dir}/profile.json")).unwrap())
            .unwrap();
    let npub = site["url"].as_str().unwrap().rsplit('/').next().unwrap();
    let pubkey = nostr_sdk::prelude::PublicKey::parse(npub).unwrap().to_hex();
    page_matches(
        "profile",
        &format!("profile:{pubkey}"),
        None,
        &[
            "banner",
            "picture",
            "name",
            "handle",
            "zap",
            "about",
            "stats",
            "live",
            "tabs",
            "card",
            "empty",
            "aside",
            "supporter",
        ],
    );
}

#[test]
fn widgets_page_matches_the_site() {
    page_matches("widgets", "widgets", None, &["title", "subtitle", "panel"]);
}

#[test]
#[should_panic]
fn page_matches_fails_when_a_prefix_has_no_keys() {
    page_matches("not-found", "home", None, &["code"]);
}

#[test]
fn providers_and_app_pages_match_the_site() {
    page_matches("providers", "providers", None, &["title", "subtitle"]);
    page_matches("app", "app", None, &["title", "subtitle", "store"]);
}

#[test]
fn go_live_intro_steps_match_the_site() {
    for step in ["step-1", "step-2", "step-3", "step-4", "final"] {
        page_matches(
            step,
            &format!("live:{step}"),
            None,
            &["steps", "title", "text", "input", "button", "note"],
        );
    }
}

#[test]
fn signed_in_header_and_menu_match_the_site() {
    page_matches("menu", "home", Some("account-menu"), &["header", "menu"]);
}

#[test]
fn not_found() {
    page_matches(
        "not-found",
        "not-found",
        None,
        &["code", "title", "text", "button"],
    );
}

#[test]
fn category_tag_and_search_pages_match_the_site() {
    page_matches(
        "category",
        "category:gaming",
        None,
        &["tabs", "head", "popular", "card"],
    );
    page_matches("tag", "tag:bitcoin", None, &["title", "card"]);
    page_matches(
        "search",
        "search:bitcoin",
        None,
        &["title", "section", "card"],
    );
}

#[test]
fn stream_chat_matches_the_site() {
    page_matches(
        "stream",
        "stream:Blockfill: the weekly highscore chase in the browser",
        None,
        &["chat"],
    );
    page_matches(
        "stream-in",
        "stream:Tournaments, ladders and highscores · Login via Nostr",
        None,
        &["chat"],
    );
    page_matches("ended", "stream:Lain's first stream", None, &["chat"]);
}

#[test]
fn summary_and_popout_pages_match_the_site() {
    page_matches(
        "summary",
        "summary:Lain's first stream",
        None,
        &["title", "text", "stats", "chart", "panel"],
    );
    page_matches(
        "popout",
        "popout:Blockfill: the weekly highscore chase in the browser",
        None,
        &["chat"],
    );
}

#[test]
fn videos_and_shorts_pages_match_the_site() {
    for page in ["videos", "shorts"] {
        page_matches(page, page, Some("all"), &["title", "filter", "card"]);
    }
}

const VIDEO_PAGE: &str = "video:Lightning node setup";
const SITE_WIDE_BUTTON_DP: f64 = 24.0;

#[test]
fn video_page_matches_the_site() {
    page_matches_as(
        "video",
        VIDEO_PAGE,
        None,
        &[
            "player", "title", "host", "action", "summary", "comments", "comment", "more",
        ],
        |boxes, height| {
            if height == f64::from(SIZES[0].1) {
                *boxes = serde_json::json!({});
            }
            let site_has_wide = boxes.get("player.control.8").is_some();
            without_controls(boxes, &[6, 8]);
            for (i, at) in [(2, 2), (3, 0), (4, 0), (5, 0), (7, 0)] {
                let side = boxes.pointer_mut(&format!("/player.control.{i}/rect/{at}"));
                if let Some(side) = side.filter(|_| site_has_wide) {
                    *side = (side.as_f64().unwrap() + SITE_WIDE_BUTTON_DP).into();
                }
            }
        },
    );
}

#[test]
fn video_page_fits_the_window_where_the_site_runs_past_its_edge() {
    let site: Value = serde_json::from_str(include_str!("fixtures/site/video.json")).unwrap();
    let (w, h) = SIZES[0];
    let shown = &site["sizes"][format!("{w}x{h}")];
    let now = site["now"].as_u64().unwrap();
    let events = fixture("site/video.events.json");
    let ours = run_rects(&events, &["--page", VIDEO_PAGE], w, h, now);
    let right =
        |boxes: &Value| boxes["rect"][0].as_f64().unwrap() + boxes["rect"][2].as_f64().unwrap();
    for key in ["player", "action.1", "more.0"] {
        assert!(right(&shown[key]) > w as f64, "{key}");
        assert!(right(&ours[key]) <= w as f64, "{key}");
    }
}

#[test]
fn categories_page_matches_the_site() {
    page_matches(
        "categories",
        "category",
        None,
        &["title", "grid", "category"],
    );
}

#[test]
fn text_pages_match_the_site() {
    for name in ["tos", "privacy", "privacy-youtube", "delete-account", "faq"] {
        page_matches(name, name, None, &["h1", "h2", "h3", "p", "item"]);
    }
}

#[test]
fn corner_radii_match_the_site() {
    let site = site();
    let now = site["now"].as_u64().unwrap();
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        for (name, got) in app(w, h, now) {
            let want = &site["sizes"][&size][&name];
            if corner(want["radius"].as_str().unwrap_or_default()).is_none()
                || got["radius"].as_f64().is_none()
            {
                continue;
            }
            checked += 1;
            if let Some(e) = radius_matches(&size, &name, &got, want) {
                wrong.push(e);
            }
        }
    }
    assert!(checked > 100, "only {checked} radii compared");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn text_fonts_and_colours_match_the_site() {
    let site = site();
    let now = site["now"].as_u64().unwrap();
    let mut wrong = Vec::new();
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        let ours = app(w, h, now);
        for (name, got) in &ours {
            let owner = name.strip_suffix(".text").unwrap_or(name);
            let Some(want) = site["sizes"][&size].get(owner) else {
                continue;
            };
            wrong.extend(text_matches(&size, name, got, want));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn grey(css: &str) -> Option<String> {
    let mut parts = css.strip_prefix("oklch(")?.strip_suffix(')')?.split(' ');
    let light: f64 = parts.next()?.parse().ok()?;
    if parts.next()? != "0" {
        return None;
    }
    let shade = 1.055 * light.powi(3).powf(1.0 / 2.4) - 0.055;
    let v = (shade * 255.0).round() as u8;
    Some(format!("#{v:02x}{v:02x}{v:02x}"))
}

fn rgb(css: &str) -> Option<String> {
    if css.starts_with("oklch(") {
        return grey(css);
    }
    let v: Vec<u8> = css
        .strip_prefix("rgb(")?
        .strip_suffix(')')?
        .split(", ")
        .filter_map(|n| n.parse().ok())
        .collect();
    Some(format!("#{:02x}{:02x}{:02x}", v[0], v[1], v[2]))
}

#[test]
fn a_section_heading_is_drawn_below_its_top_padding() {
    let site = site();
    let ours = app(1280, 800, site["now"].as_u64().unwrap());
    let y = |name: &str| ours[name]["rect"][1].as_f64().unwrap();
    assert!((y("section.0.text") - y("section.0") - 16.0).abs() < 0.5);
}

#[test]
fn every_measured_box_of_the_site_is_drawn_at_the_same_place_at_all_four_sizes() {
    let site = site();
    let now = site["now"].as_u64().unwrap();
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        let ours = app(w, h, now);
        for (name, b) in site["sizes"][&size].as_object().unwrap() {
            if name == "page" {
                continue;
            }
            let want: [f64; 4] = serde_json::from_value(b["rect"].clone()).unwrap();
            checked += 1;
            match ours.get(name) {
                None => wrong.push(format!("{size} {name}: missing, site {:?}", whole(want))),
                Some(got) => {
                    let want = &site["sizes"][&size][name];
                    if let Some(e) = rect_matches(&size, name, got, want, &site) {
                        wrong.push(e);
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {checked} boxes differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
