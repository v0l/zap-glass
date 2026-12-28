use anyhow::{Result, bail};

pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn redacted_source(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(u) => format!(
            "{}://{}{}",
            u.scheme(),
            u.host_str().unwrap_or("?"),
            u.path()
        ),
        Err(_) => "unparsable".to_string(),
    }
}

pub struct CheckRequest<'a> {
    pub url: &'a str,
    pub seconds: f64,
    pub software: bool,
    pub hardware: bool,
    pub null_audio: bool,
    pub variant_height: Option<u32>,
    pub json: bool,
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub fn run_check(req: &CheckRequest) -> Result<String> {
    use lumina_video_core::probe::{CheckOptions, ProbeOptions, check};
    if !(req.url.starts_with("http://") || req.url.starts_with("https://")) {
        bail!("play check takes an http or https URL");
    }
    tracing::info!(host = %host_of(req.url), seconds = req.seconds, software = req.software, "play check start");
    let started = std::time::Instant::now();
    let options = CheckOptions {
        probe: ProbeOptions {
            variant_height: req.variant_height,
            ..ProbeOptions::default()
        },
        seconds: req.seconds,
        null_audio: req.null_audio,
        software: req.software,
        hardware: req.hardware,
        pause_for: None,
        prepared: false,
        switch_audio: None,
        rewind_after: None,
        rewind_to: None,
    };
    let report = check(req.url, &options).map_err(|e| {
        tracing::error!(host = %host_of(req.url), reason = %strip_query(&e), "play check failed");
        anyhow::anyhow!("{}", strip_query(&e))
    })?;
    tracing::info!(
        host = %host_of(req.url),
        ms = started.elapsed().as_millis() as u64,
        "play check done"
    );
    let text = if req.json {
        serde_json::to_string_pretty(&report.json)?
    } else {
        report.text()
    };
    Ok(strip_query(&text))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn run_check(_req: &CheckRequest) -> Result<String> {
    bail!("play check needs a desktop build, lumina-video-core runs FFmpeg there")
}

pub fn strip_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '?' && out.contains("://") {
            while let Some(n) = chars.peek() {
                if n.is_whitespace() || matches!(n, '"' | '\'' | ',' | ')') {
                    break;
                }
                chars.next();
            }
            out.push_str("REDACTED");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_strings_never_survive() {
        let s = strip_query("source: https://a.example/x/live.m3u8?token=SECRET&x=1 ok");
        assert!(!s.contains("SECRET"));
        assert!(s.contains("a.example/x/live.m3u8"));
    }

    #[test]
    fn host_only() {
        assert_eq!(
            host_of("https://api-uk.zap.stream/a/b.m3u8?t=1"),
            "api-uk.zap.stream"
        );
        assert_eq!(
            redacted_source("https://h.example/p.m3u8?t=1"),
            "https://h.example/p.m3u8"
        );
    }
}
