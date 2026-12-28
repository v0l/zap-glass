use serde_json::Value;
use zap_glass::screen::{Page, SAMPLE_STREAM_ID, route};

const COMMIT: &str = "f363420fe24d641d8a750f6ff867b9969ab5fbc8";

const WEB_ONLY: [(&str, &str); 2] = [
    ("/debug", "web only: the browser debug page"),
    ("/embed/:id", "web only: the embed player runs in an iframe"),
];

const MISSING: [(&str, &str); 18] = [
    ("/app", "#3819"),
    ("/upload", "#3822"),
    ("/widgets", "#3821"),
    ("/providers", "#3819"),
    ("/p/:id", "#3814"),
    ("/summary/:id", "#3820"),
    ("/chat/:id", "#3820"),
    ("/dashboard/:id?", "#3816"),
    ("/dashboard/step-1", "#3815"),
    ("/dashboard/step-2", "#3815"),
    ("/dashboard/step-3", "#3815"),
    ("/dashboard/step-4", "#3815"),
    ("/dashboard/final", "#3815"),
    ("/faq", "#3818"),
    ("/tos", "#3818"),
    ("/privacy", "#3818"),
    ("/privacy-youtube-widget", "#3818"),
    ("/delete-account", "#3818"),
];

fn routes() -> Vec<String> {
    let doc: Value = serde_json::from_str(include_str!("fixtures/site_routes.json")).unwrap();
    assert_eq!(doc["commit"], COMMIT);
    doc["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_string())
        .collect()
}

fn filled(part: &str) -> &str {
    match part {
        ":tag" => "music",
        ":term" => "radio",
        ":id" => SAMPLE_STREAM_ID,
        other => other,
    }
}

fn concrete(route: &str) -> Vec<String> {
    if route == "*" {
        return vec![route.to_string()];
    }
    let parts: Vec<&str> = route.split('/').filter(|s| !s.is_empty()).collect();
    let mut base: Vec<&str> = Vec::new();
    let mut optional = false;
    for p in parts {
        match p.strip_suffix('?') {
            Some(name) => {
                optional = true;
                base.push(filled(name));
            }
            None => base.push(filled(p)),
        }
    }
    let full = format!("/{}", base.join("/"));
    if !optional {
        return vec![full];
    }
    let short = format!("/{}", base[..base.len() - 1].join("/"));
    vec![short, full]
}

fn lookup<'a>(list: &'a [(&str, &str)], at: &str) -> Option<&'a str> {
    list.iter().find(|(r, _)| *r == at).map(|(_, why)| *why)
}

#[test]
fn the_fixture_holds_every_route_of_the_site() {
    let all = routes();
    assert_eq!(all.len(), 31);
    assert!(all.contains(&"*".to_string()));
    assert!(all.contains(&"/".to_string()));
}

#[test]
fn every_route_maps_to_a_page_or_a_named_reason() {
    let mut wrong = Vec::new();
    for pattern in routes() {
        for r in concrete(&pattern) {
            match route(&r) {
                Some(page) if page != Page::NotFound => {
                    if let Some(why) = lookup(&MISSING, &pattern) {
                        wrong.push(format!(
                            "{pattern} maps to {} now, take it off the list ({why})",
                            page.name()
                        ));
                    }
                }
                Some(_) => {
                    if pattern != "*"
                        && lookup(&WEB_ONLY, &pattern)
                            .or_else(|| lookup(&MISSING, &pattern))
                            .is_none()
                    {
                        wrong.push(format!("{pattern} ({r}) maps to NotFound with no reason"));
                    }
                }
                None if lookup(&WEB_ONLY, &pattern).is_none() => {
                    wrong.push(format!("{pattern} ({r}) maps to nothing"));
                }
                None => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_route_that_has_no_page_falls_back_to_not_found() {
    assert_eq!(route("/nope/nope"), Some(Page::NotFound));
    assert_eq!(route("/debug"), None);
    assert_eq!(route("/embed/abc"), None);
    assert_eq!(Page::parse("not-found", None), Some(Page::NotFound));
    assert_eq!(
        route(&format!("/{SAMPLE_STREAM_ID}")),
        Some(Page::Stream(SAMPLE_STREAM_ID.to_string()))
    );
}

#[test]
fn every_listed_route_is_a_route_of_the_fixture() {
    let all = routes();
    for (r, why) in WEB_ONLY.iter().chain(MISSING.iter()) {
        assert!(all.contains(&r.to_string()), "{r} is not in the fixture");
        assert!(!why.is_empty(), "{r} has no reason");
    }
}
