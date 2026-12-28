use crate::model::RawEvent;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    pub mime: Option<String>,
    pub size: Option<(u32, u32)>,
    pub fallbacks: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Device<'a> {
    pub longest_side: Option<u32>,
    pub decodes: &'a [&'static str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub url: String,
    pub refused: Option<String>,
}

const VIDEO_CODECS: [(&str, &str); 11] = [
    ("avc1", "h264"),
    ("avc3", "h264"),
    ("h264", "h264"),
    ("hvc1", "hevc"),
    ("hev1", "hevc"),
    ("hevc", "hevc"),
    ("av01", "av1"),
    ("vp08", "vp8"),
    ("vp8", "vp8"),
    ("vp09", "vp9"),
    ("vp9", "vp9"),
];

pub const CODECS: [&str; 5] = ["h264", "hevc", "av1", "vp8", "vp9"];

const HLS_TYPES: [&str; 2] = ["application/x-mpegurl", "application/vnd.apple.mpegurl"];

fn dimensions(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.split_once('x')?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

fn web(url: &str) -> Option<String> {
    let at = url::Url::parse(url).ok()?;
    matches!(at.scheme(), "http" | "https").then(|| url.to_string())
}

impl Source {
    fn read<'a>(fields: impl Iterator<Item = (&'a str, &'a str)>) -> Option<Source> {
        let mut source = Source::default();
        for (name, value) in fields {
            match name {
                "url" => source.url = web(value)?,
                "m" => source.mime = Some(value.to_string()),
                "dim" => source.size = dimensions(value),
                "fallback" => source.fallbacks.extend(web(value)),
                _ => {}
            }
        }
        (!source.url.is_empty()).then_some(source)
    }

    pub fn all(e: &RawEvent) -> Vec<Source> {
        let named = |name: &str| {
            let name = name.to_string();
            e.tags
                .iter()
                .filter(move |t| t.first().is_some_and(|n| *n == name))
        };
        let mut found: Vec<Source> = if named("imeta").next().is_some() {
            named("imeta")
                .filter_map(|t| Source::read(t.iter().skip(1).filter_map(|f| f.split_once(' '))))
                .collect()
        } else {
            let fields = e
                .tags
                .iter()
                .filter(|t| t.len() > 1)
                .map(|t| (t[0].as_str(), t[1].as_str()));
            Source::read(fields).into_iter().collect()
        };
        found.sort_by_key(|s| std::cmp::Reverse(s.pixels()));
        found
    }

    fn pixels(&self) -> u64 {
        self.size.map_or(0, |(w, h)| u64::from(w) * u64::from(h))
    }

    fn codecs(&self) -> impl Iterator<Item = &str> {
        let list = self
            .mime
            .as_deref()
            .and_then(|m| m.split_once("codecs="))
            .map_or("", |c| c.1);
        list.trim_matches(['"', ' ', ';'])
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
    }

    pub fn refused(&self, device: &Device) -> Option<String> {
        let kind = self
            .mime
            .as_deref()
            .map(|m| m.split(';').next().unwrap_or(m).trim().to_lowercase());
        if let Some(kind) = kind.filter(|k| {
            !k.is_empty() && !k.starts_with("video/") && !HLS_TYPES.contains(&k.as_str())
        }) {
            return Some(format!(
                "{} holds {kind}, not a video",
                crate::play::host_of(&self.url)
            ));
        }
        for codec in self.codecs() {
            let head = codec.split('.').next().unwrap_or(codec).to_lowercase();
            let known = VIDEO_CODECS.iter().find(|(tag, _)| *tag == head);
            if let Some((_, name)) = known
                && !device.decodes.contains(name)
            {
                return Some(format!("no {name} decoder on this device"));
            }
        }
        match (self.size, device.longest_side) {
            (Some((w, h)), Some(most)) if w.max(h) > most => {
                Some(format!("{w}x{h} is over the {most} px the GPU takes"))
            }
            _ => None,
        }
    }
}

pub fn plan(sources: &[Source], device: &Device) -> Vec<Choice> {
    sources
        .iter()
        .flat_map(|s| {
            let refused = s.refused(device);
            std::iter::once(&s.url)
                .chain(&s.fallbacks)
                .map(move |url| Choice {
                    url: url.clone(),
                    refused: refused.clone(),
                })
        })
        .collect()
}

pub fn playable(sources: &[Source], device: &Device) -> Vec<String> {
    plan(sources, device)
        .into_iter()
        .filter(|c| c.refused.is_none())
        .map(|c| c.url)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(tags: &[&[&str]]) -> RawEvent {
        RawEvent {
            id: "v".into(),
            pubkey: "k".into(),
            created_at: 1,
            kind: 21,
            tags: tags
                .iter()
                .map(|t| t.iter().map(|s| s.to_string()).collect())
                .collect(),
            content: String::new(),
            sig: String::new(),
        }
    }

    fn device<'a>(decodes: &'a [&'static str], longest_side: Option<u32>) -> Device<'a> {
        Device {
            longest_side,
            decodes,
        }
    }

    #[test]
    fn the_largest_variant_the_device_can_play_comes_first() {
        let e = event(&[
            &[
                "imeta",
                "url https://a.example/small.mp4",
                "m video/mp4",
                "dim 640x360",
            ],
            &[
                "imeta",
                "url https://a.example/big.mp4",
                "m video/mp4; codecs=\"av01.0.08M.08, mp4a.40.2\"",
                "dim 3840x2160",
                "fallback https://b.example/big.mp4",
            ],
            &[
                "imeta",
                "url https://a.example/mid.webm",
                "m video/webm; codecs=\"vp9\"",
                "dim 1920x1080",
            ],
            &[
                "imeta",
                "url https://a.example/poster.jpg",
                "m image/jpeg",
                "dim 4000x4000",
            ],
        ]);
        let all = Source::all(&e);
        let full = device(&CODECS, Some(16384));
        assert_eq!(
            playable(&all, &full),
            [
                "https://a.example/big.mp4",
                "https://b.example/big.mp4",
                "https://a.example/mid.webm",
                "https://a.example/small.mp4"
            ]
        );
        assert_eq!(
            playable(&all, &device(&["h264", "vp9"], Some(16384)))[0],
            "https://a.example/mid.webm"
        );
        assert_eq!(
            playable(&all, &device(&CODECS, Some(1280))),
            ["https://a.example/small.mp4"]
        );
    }

    #[test]
    fn every_device_gets_a_route_or_a_reason() {
        let e = event(&[
            &[
                "imeta",
                "url https://a.example/1.mp4",
                "m video/mp4; codecs=\"hvc1.1.6\"",
                "dim 3840x2160",
            ],
            &[
                "imeta",
                "url https://a.example/2.mp4",
                "m video/mp4; codecs=\"avc1.64001f\"",
                "dim 1280x720",
            ],
        ]);
        let all = Source::all(&e);
        for bits in 0..1u32 << CODECS.len() {
            let has: Vec<&'static str> = CODECS
                .iter()
                .enumerate()
                .filter(|(i, _)| bits >> i & 1 == 1)
                .map(|(_, c)| *c)
                .collect();
            for side in [None, Some(1024), Some(2048), Some(8192)] {
                let plan = plan(&all, &device(&has, side));
                assert_eq!(plan.len(), 2);
                for (choice, (codec, longest)) in plan.iter().zip([("hevc", 3840), ("h264", 1280)])
                {
                    let fits = has.contains(&codec) && side.is_none_or(|s| s >= longest);
                    assert_eq!(choice.refused.is_none(), fits, "{codec} {has:?} {side:?}");
                    assert!(choice.refused.as_ref().is_none_or(|r| !r.is_empty()));
                }
            }
        }
    }

    #[test]
    fn an_event_without_imeta_uses_its_url_tag_and_unsafe_addresses_are_dropped() {
        let bare = event(&[&["url", "https://a.example/v.mp4"], &["dim", "1080x1920"]]);
        assert_eq!(Source::all(&bare)[0].size, Some((1080, 1920)));
        let bad = event(&[&["imeta", "url file:///etc/passwd", "m video/mp4"]]);
        assert!(Source::all(&bad).is_empty());
    }
}
