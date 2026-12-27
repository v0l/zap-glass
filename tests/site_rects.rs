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
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_zap-glass"))
        .arg("--home")
        .arg(home.path())
        .args(["rects", "--fixture", &fixture("site_events.json")])
        .args(["--width", &w.to_string(), "--height", &h.to_string()])
        .args(["--now", &now.to_string()])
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

#[test]
fn corner_radii_match_the_site() {
    let site = site();
    let now = site["now"].as_u64().unwrap();
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        for (name, got) in app(w, h, now) {
            let want = site["sizes"][&size][&name]["radius"].as_str();
            let (Some(want), Some(radius)) = (want.and_then(corner), got["radius"].as_f64()) else {
                continue;
            };
            checked += 1;
            if (want - radius).abs() >= 0.5 {
                wrong.push(format!("{size} {name}: radius {radius} site {want}"));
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
            let Some(text) = got["text"].as_str() else {
                continue;
            };
            let owner = name.strip_suffix(".text").unwrap_or(name);
            let Some(want) = site["sizes"][&size].get(owner) else {
                continue;
            };
            if name.ends_with(".rest") || name.ends_with(".dot") || owner == "header.wordmark" {
                continue;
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
                continue;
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
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn rgb(css: &str) -> Option<String> {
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
                    let got: [f64; 4] = serde_json::from_value(got["rect"].clone()).unwrap();
                    let off = got
                        .iter()
                        .zip(want)
                        .enumerate()
                        .filter(|(i, _)| {
                            *i != 2 || !browser_fallback_text(&site["sizes"][&size], name)
                        })
                        .any(|(_, (g, s))| (g - s).abs() >= 1.0);
                    if off {
                        wrong.push(format!(
                            "{size} {name}: app {:?} site {:?}",
                            whole(got),
                            whole(want)
                        ));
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
