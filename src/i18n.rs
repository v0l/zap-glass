use std::collections::HashMap;

use glasswork::widgets::Tree;
use serde_json::Value;

pub const DEFAULT: &str = "en-US";
pub const SYSTEM: &str = "auto";
const SHORTEST_ANCHOR_WORD: usize = 3;

macro_rules! catalog {
    ($file:literal) => {
        include_str!(concat!("../assets/translations/", $file, ".json"))
    };
}

pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    messages: &'static str,
}

const fn language(code: &'static str, name: &'static str, messages: &'static str) -> Language {
    Language {
        code,
        name,
        messages,
    }
}

pub const LANGUAGES: [Language; 22] = [
    language(
        "ar-SA",
        "العربية (المملكة العربية السعودية)",
        catalog!("ar_SA"),
    ),
    language("bg-BG", "Български (България)", catalog!("bg_BG")),
    language("bn-BD", "বাংলা (বাংলাদেশ)", catalog!("bn_BD")),
    language("da-DK", "Dansk (Danmark)", catalog!("da_DK")),
    language("de-DE", "Deutsch (Deutschland)", catalog!("de_DE")),
    language(DEFAULT, "American English", catalog!("en")),
    language("es-ES", "Español De España", catalog!("es_ES")),
    language("fa-IR", "فارسی (ایران)", catalog!("fa_IR")),
    language("fi-FI", "Suomi (Suomi)", catalog!("fi_FI")),
    language("fr-FR", "Français (France)", catalog!("fr_FR")),
    language("hu-HU", "Magyar (Magyarország)", catalog!("hu_HU")),
    language("it-IT", "Italiano (Italia)", catalog!("it_IT")),
    language("ja-JP", "日本語 (日本)", catalog!("ja_JP")),
    language("ko-KR", "한국어(대한민국)", catalog!("ko_KR")),
    language("nl-NL", "Nederlands (Nederland)", catalog!("nl_NL")),
    language("pt-BR", "Português (Brasil)", catalog!("pt_BR")),
    language("ru-RU", "Русский (Россия)", catalog!("ru_RU")),
    language("sv-SE", "Svenska (Sverige)", catalog!("sv_SE")),
    language("sw-KE", "Kiswahili (Kenya)", catalog!("sw_KE")),
    language("th-TH", "ไทย (ไทย)", catalog!("th_TH")),
    language("zh-CN", "中文（中国）", catalog!("zh_CN")),
    language("zh-TW", "中文（台灣）", catalog!("zh_TW")),
];

const CONTENT_PARTS: [&str; 28] = [
    "chat_name",
    "chat_name_host",
    "chat_zap_message",
    "reel_comment",
    "profile_clip_text",
    "profile_supporter_name",
    "live_chatter_name",
    "live_highlight_message",
    "card_title",
    "card_by",
    "clip_title",
    "clip_host_name",
    "video_title",
    "video_host",
    "stream_title",
    "stream_summary",
    "stream_host_name",
    "stream_bar_title",
    "stream_tag_text",
    "profile_name",
    "profile_handle",
    "profile_about_text",
    "profile_clip_name",
    "profile_live_title",
    "popular_name",
    "person_text",
    "chat_zap_name",
    "reel_name",
];

fn prefix(code: &str) -> &str {
    code.split(['-', '_', '.']).next().unwrap_or(code)
}

pub fn short_of(code: &str) -> String {
    prefix(code).to_uppercase()
}

pub fn flag_of(code: &str) -> String {
    let country = code.split('-').nth(1).unwrap_or("us");
    format!("flag-{}", country.to_ascii_lowercase())
}

pub fn find(code: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(code))
        .or_else(|| {
            let wanted = prefix(code);
            LANGUAGES
                .iter()
                .find(|l| prefix(l.code).eq_ignore_ascii_case(wanted))
        })
}

fn messages(json: &str) -> serde_json::Result<HashMap<String, String>> {
    let raw: HashMap<String, Value> = serde_json::from_str(json)?;
    Ok(raw
        .into_iter()
        .filter_map(|(id, v)| {
            let text = v.as_str().or_else(|| v.get("defaultMessage")?.as_str())?;
            Some((id, text.to_string()))
        })
        .collect())
}

struct Template {
    parts: Vec<String>,
    names: Vec<String>,
    to: String,
}

fn split(message: &str) -> Option<(Vec<String>, Vec<String>)> {
    let mut parts = Vec::new();
    let mut names = Vec::new();
    let mut rest = message;
    while let Some(open) = rest.find('{') {
        let close = open + rest[open..].find('}')?;
        let name = &rest[open + 1..close];
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        parts.push(rest[..open].to_string());
        names.push(name.to_string());
        rest = &rest[close + 1..];
    }
    parts.push(rest.to_string());
    Some((parts, names))
}

fn bounded(parts: &[String]) -> bool {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    let worded = parts.iter().any(|p| {
        p.split(|c: char| !c.is_alphabetic())
            .any(|word| word.chars().count() >= SHORTEST_ANCHOR_WORD)
    });
    let last = parts.len() - 1;
    worded
        && parts.iter().enumerate().all(|(i, p)| {
            (i == 0 || !letter(p.chars().next())) && (i == last || !letter(p.chars().last()))
        })
}

impl Template {
    fn fill(&self, text: &str) -> Option<String> {
        let mut rest = text.strip_prefix(self.parts[0].as_str())?;
        let mut out = self.to.clone();
        for (i, name) in self.names.iter().enumerate() {
            let next = self.parts[i + 1].as_str();
            let end = match (next.is_empty(), i + 1 == self.names.len()) {
                (true, true) => rest.len(),
                (true, false) => return None,
                (false, true) => rest.strip_suffix(next)?.len(),
                (false, false) => rest.find(next)?,
            };
            out = out.replace(&format!("{{{name}}}"), &rest[..end]);
            rest = rest.get(end + next.len()..).unwrap_or("");
        }
        Some(out)
    }
}

pub struct Translator {
    pub language: &'static Language,
    exact: HashMap<String, String>,
    templates: Vec<Template>,
}

impl Default for Translator {
    fn default() -> Translator {
        Translator {
            language: find(DEFAULT).unwrap_or(&LANGUAGES[0]),
            exact: HashMap::new(),
            templates: Vec::new(),
        }
    }
}

impl Translator {
    pub fn new(code: &str) -> anyhow::Result<Translator> {
        let language = find(code)
            .ok_or_else(|| anyhow::anyhow!("no translation for the language {code:?}"))?;
        let mut out = Translator {
            language,
            ..Translator::default()
        };
        if language.code == DEFAULT {
            return Ok(out);
        }
        let english = messages(catalog!("en"))?;
        let other = messages(language.messages)?;
        for (id, from) in english {
            let Some(to) = other.get(&id).filter(|to| **to != from) else {
                continue;
            };
            if !from.contains('{') {
                out.exact.insert(from, to.clone());
            } else if let Some((parts, names)) = split(&from)
                && bounded(&parts)
            {
                out.templates.push(Template {
                    parts,
                    names,
                    to: to.clone(),
                });
            }
        }
        out.templates
            .sort_by_key(|t| std::cmp::Reverse(t.parts.iter().map(String::len).sum::<usize>()));
        Ok(out)
    }

    pub fn translate(&self, text: &str) -> Option<String> {
        if let Some(found) = self.exact.get(text) {
            return Some(found.clone());
        }
        self.templates.iter().find_map(|t| t.fill(text))
    }

    pub fn apply(&self, t: &mut Tree) {
        if self.exact.is_empty() {
            return;
        }
        for i in 0..t.nodes.len() {
            let n = &t.nodes[i];
            let (from, len) = n.text;
            let part = t.part_names.get(n.part as usize);
            if len == 0 || n.rich.runs.1 > 0 || part.is_some_and(|p| CONTENT_PARTS.contains(p)) {
                continue;
            }
            let shown = t.text.get(from as usize..(from + len) as usize);
            let Some(to) = shown.and_then(|s| self.translate(s)) else {
                continue;
            };
            t.nodes[i].text = (t.text.len() as u32, to.len() as u32);
            t.text.push_str(&to);
        }
    }
}

pub fn system_code() -> String {
    sys_locale::get_locale().unwrap_or_else(|| DEFAULT.to_string())
}
