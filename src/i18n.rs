use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use formatjs_icu_messageformat::{Value, Values};
use formatjs_intl::{Intl, IntlCache, MessageCatalog, MessageDescriptor};

use crate::model::category_label;

pub const DEFAULT: &str = "en-US";
pub const SYSTEM: &str = "auto";

macro_rules! messages {
    ($($name:ident = $id:literal, $text:literal;)*) => {
        pub mod msg {
            use formatjs_intl::MessageDescriptor;
            $(pub const $name: MessageDescriptor = MessageDescriptor::new($id, $text);)*
            pub const ALL: &[MessageDescriptor] = &[$($name),*];
        }
    };
}

messages! {
    SEARCH = "xmcVZ0", "Search";
    GO_LIVE = "gIIEfK", "Go Live";
    LOGIN = "AyGauy", "Login";
    UPLOAD = "p4N05H", "Upload";
    WIDGETS = "jgOqxt", "Widgets";
    PROFILE = "itPgxd", "Profile";
    SETTINGS = "D3idYv", "Settings";
    FAQ = "W8nHSd", "FAQ";
    CHAT = "WTrOy3", "Chat";
    LOGOUT = "C81/uG", "Logout";
    STREAMS = "GwbTAz", "Streams";
    VIDEOS = "4XfMux", "Videos";
    SHORTS = "w+2Vw7", "Shorts";
    CATEGORIES = "VKb1MS", "Categories";
    FOLLOWING = "cPIKU2", "Following";
    ANON = "bfvyfs", "Anon";
    LIVE_NOW = "+sdKx8", "Live now";
    WATCH_STREAM = "sgT7ox", "Watch stream";
    ZAPPED_TODAY = "4zBR3P", "Zapped in the last 24 hours";
    SATS = "VThwOz", "sats";
    N_SATS = "CsCUYo", "{n} sats";
    ALL_LIVE = "yxk302", "All live";
    LOADING_STREAMS = "6s9fVA", "Loading streams";
    RELAYS_UNREACHABLE = "mDHxcV", "Could not load from any relay";
    NOBODY_IS_LIVE = "047+RT", "Nobody is live";
    LIVE = "Dn82AL", "Live";
    PLANNED = "kp0NPF", "Planned";
    ENDED = "TP/cMX", "Ended";
    STREAM = "uYw2LD", "Stream";
    N_WATCHING = "EAY/hu", "{n} watching";
    N_LIVE = "/ajjV2", "{n} live";
    NOBODY_LIVE = "CJ2DC3", "Nobody live";
    POPULAR_CATEGORIES = "pq2lMA", "Popular categories";
    IRL = "/w4RM6", "IRL";
    GAMING = "I2AKfn", "Gaming";
    MUSIC = "79lLl+", "Music";
    TALK = "zEYkgY", "Talk";
    ART = "twCRVi", "Art";
    GAMBLING = "w3btjR", "Gambling";
    SCIENCE = "Axo/o5", "Science & Technology";
    IN_GAME = "Qd3nS0", "in {game}";
    LANGUAGE_NOT_CHANGED = "JxcDY2", "Could not change the language: {e}";
    LANGUAGE_NOT_SAVED = "c1kQ7s", "Could not save the language: {e}";
    BROWSER_NOT_OPENED = "r8Vd2m", "Could not open the browser: {e}";
}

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

pub fn site_messages(json: &str) -> serde_json::Result<HashMap<String, String>> {
    let raw: HashMap<String, serde_json::Value> = serde_json::from_str(json)?;
    Ok(raw
        .into_iter()
        .filter_map(|(id, v)| {
            let text = v.as_str().or_else(|| v.get("defaultMessage")?.as_str())?;
            Some((id, text.to_string()))
        })
        .collect())
}

pub fn system_code() -> String {
    sys_locale::get_locale().unwrap_or_else(|| DEFAULT.to_string())
}

#[derive(Clone)]
pub struct Translator {
    pub language: &'static Language,
    intl: Option<Arc<Intl>>,
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Translator({})", self.language.code)
    }
}

impl Default for Translator {
    fn default() -> Translator {
        Translator {
            language: find(DEFAULT).unwrap_or(&LANGUAGES[0]),
            intl: None,
        }
    }
}

impl Translator {
    pub fn new(code: &str) -> Result<Translator> {
        let language =
            find(code).with_context(|| format!("no translation for the language {code:?}"))?;
        let messages = site_messages(language.messages)
            .with_context(|| format!("read the {} messages", language.code))?;
        Translator::with_messages(language, messages)
    }

    pub fn with_messages(
        language: &'static Language,
        messages: HashMap<String, String>,
    ) -> Result<Translator> {
        let mut catalog = MessageCatalog::new();
        catalog.insert(language.code, messages)?;
        if language.code != DEFAULT {
            catalog.insert(DEFAULT, HashMap::new())?;
        }
        let intl = Intl::try_new(
            [language.code],
            DEFAULT,
            Arc::new(catalog),
            Arc::new(IntlCache::new()),
        )?
        .with_on_error(|e| tracing::debug!("{e}"));
        Ok(Translator {
            language,
            intl: Some(Arc::new(intl)),
        })
    }

    pub fn category(&self, name: &str) -> String {
        category_label(name).map_or_else(|| name.to_string(), |m| self.text(m))
    }

    pub fn section(&self, key: &str) -> String {
        match key {
            "Following" => self.text(msg::FOLLOWING),
            "Live" => self.text(msg::LIVE),
            "Planned" => self.text(msg::PLANNED),
            "Ended" => self.text(msg::ENDED),
            other => other.to_string(),
        }
    }

    pub fn text(&self, message: MessageDescriptor) -> String {
        self.with(message, &[])
    }

    pub fn with(&self, message: MessageDescriptor, values: &[(&str, &str)]) -> String {
        if let Some(intl) = &self.intl {
            let values: Values = values
                .iter()
                .map(|(k, v)| (k.to_string(), Value::from(*v)))
                .collect();
            match intl.format_message_to_string(message, &values) {
                Ok(out) => return out,
                Err(e) => tracing::warn!(id = message.id, "message not formatted: {e}"),
            }
        }
        values
            .iter()
            .fold(message.default_message.to_string(), |out, (k, v)| {
                out.replace(&format!("{{{k}}}"), v)
            })
    }
}
