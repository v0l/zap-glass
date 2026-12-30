use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use redb::{Database, ReadableTable, TableDefinition};

pub const SCHEMA_VERSION: u32 = 1;

const SETTINGS: TableDefinition<&str, &str> = TableDefinition::new("settings");
const META: TableDefinition<&str, &str> = TableDefinition::new("meta");
const VERSION_KEY: &str = "schema";
const SEEDED_KEY: &str = "seeded";
pub const AGE_SETTING: &str = "ui.content_warning_accepted";
pub const LANGUAGE_SETTING: &str = "ui.language";
pub const VOLUME_SETTING: &str = "player.volume";
pub const MUTED_SETTING: &str = "player.muted";
pub const LIST_SETTINGS: [&str; 2] = ["ui.videos_filter", "ui.shorts_filter"];

pub struct Setting {
    pub key: &'static str,
    pub default: &'static str,
    pub help: &'static str,
}

pub const WEB_APP_DEFAULT_RELAYS: &str = "wss://relay.snort.social,wss://nos.lol,wss://relay.damus.io,wss://nostr.wine,wss://relay.primal.net,wss://relay.fountain.fm,wss://relay.divine.video/";

pub const WEB_APP_SEARCH_RELAYS: &str = "wss://search.nos.today,wss://relay.noswhere.com,wss://relay.ditto.pub,wss://nostr.polyserv.xyz";

pub const SPEED_SETTING: &str = "player.speed";

pub const SETTINGS_LIST: [Setting; 18] = [
    Setting {
        key: SPEED_SETTING,
        default: "1",
        help: "playback speed of recorded video, a number the player supports; live streams play at 1",
    },
    Setting {
        key: VOLUME_SETTING,
        default: "100",
        help: "volume of every player, a whole number from 0 to 100",
    },
    Setting {
        key: MUTED_SETTING,
        default: "false",
        help: "true when the players are muted, else false",
    },
    Setting {
        key: AGE_SETTING,
        default: "false",
        help: "true once the viewer confirmed being over 18 on a stream with a content warning, else false",
    },
    Setting {
        key: "live.api_url",
        default: "https://api-core.zap.stream",
        help: "base URL of the zap-stream-core API for the dashboard, without /api/v1; the default is the url of DEFAULT_CONFIG in the web app src/hooks/stream-provider.ts line 21",
    },
    Setting {
        key: "live.api_timeout_secs",
        default: "15",
        help: "seconds to wait for one dashboard API call, a number above zero",
    },
    Setting {
        key: "account.relays",
        default: WEB_APP_DEFAULT_RELAYS,
        help: "comma separated relay URLs for browsing, the profile and follows; the default is defaultRelays in the web app src/const.ts line 43",
    },
    Setting {
        key: "account.search_relays",
        default: WEB_APP_SEARCH_RELAYS,
        help: "comma separated NIP-50 relay URLs that search asks; the default is SearchRelays in the web app src/pages/search.tsx line 10",
    },
    Setting {
        key: "account.provider_relays",
        default: "wss://relay.ditto.pub",
        help: "comma separated relay URLs asked for stream providers besides account.relays; the default is PROVIDER_DISCOVERY_RELAYS in the web app src/const.ts",
    },
    Setting {
        key: "account.relay_timeout_secs",
        default: "10",
        help: "seconds to wait for relays when loading or publishing, a number above zero",
    },
    Setting {
        key: "auth.signer_timeout_secs",
        default: "120",
        help: "seconds to wait for a remote signer to answer, a number above zero",
    },
    Setting {
        key: "ui.language",
        default: "auto",
        help: "auto (the system language) or a code such as de-DE",
    },
    Setting {
        key: "ui.theme",
        default: "zap_stream",
        help: "zap_stream (the web app look), cinema or daylight",
    },
    Setting {
        key: "ui.accent",
        default: "#ffb000",
        help: "accent colour of the zap_stream look, one of #ffb000 #7f006a #e206bf #7406e2 #3f06e2 #393939 #ff563f #ff8d2b #34d2fe",
    },
    Setting {
        key: "ui.scale",
        default: "auto",
        help: "auto (the window's scale factor) or a number above zero",
    },
    Setting {
        key: LIST_SETTINGS[0],
        default: "",
        help: "sort and filter of the videos page as JSON: all, sort (newest, zapped, liked, commented), topic, author, search",
    },
    Setting {
        key: LIST_SETTINGS[1],
        default: "",
        help: "sort and filter of the shorts page, the same JSON as ui.videos_filter",
    },
    Setting {
        key: "log.level",
        default: "info",
        help: "error, warn, info, debug or trace",
    },
];

pub trait ConfigStore {
    fn get(&self, key: &str) -> Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> Result<()>;
    fn list(&self) -> Result<BTreeMap<String, String>>;
    fn migrate(&self) -> Result<u32>;
}

pub fn parse_speed(value: &str) -> Result<f32> {
    use crate::player_state::{MAX_SPEED, MIN_SPEED};
    match value.parse::<f32>() {
        Ok(s) if (MIN_SPEED..=MAX_SPEED).contains(&s) => Ok(s),
        _ => {
            bail!("{SPEED_SETTING} must be a number from {MIN_SPEED} to {MAX_SPEED}, not {value:?}")
        }
    }
}

pub fn validate(key: &str, value: &str) -> Result<()> {
    match key {
        "ui.theme" if matches!(value, "zap_stream" | "cinema" | "daylight") => Ok(()),
        "ui.theme" => bail!("ui.theme must be zap_stream, cinema or daylight, not {value:?}"),
        "ui.accent" if crate::theme::ACCENTS.contains(&value) => Ok(()),
        "ui.accent" => bail!("ui.accent must be one of the accent colours, not {value:?}"),
        AGE_SETTING if matches!(value, "true" | "false") => Ok(()),
        AGE_SETTING => bail!("{AGE_SETTING} must be true or false, not {value:?}"),
        VOLUME_SETTING => match value.parse::<u32>() {
            Ok(v) if v <= 100 => Ok(()),
            _ => bail!("{VOLUME_SETTING} must be a whole number from 0 to 100, not {value:?}"),
        },
        MUTED_SETTING if matches!(value, "true" | "false") => Ok(()),
        MUTED_SETTING => bail!("{MUTED_SETTING} must be true or false, not {value:?}"),
        SPEED_SETTING => parse_speed(value).map(|_| ()),
        "account.relays" => parse_relays(value).map(|_| ()),
        "account.search_relays" | "account.provider_relays" => {
            parse_relay_list(key, value).map(|_| ())
        }
        "account.relay_timeout_secs" => match value.parse::<u64>() {
            Ok(v) if v > 0 => Ok(()),
            _ => {
                bail!("account.relay_timeout_secs must be a whole number above zero, not {value:?}")
            }
        },
        "auth.signer_timeout_secs" => match value.parse::<u64>() {
            Ok(v) if v > 0 => Ok(()),
            _ => bail!("auth.signer_timeout_secs must be a whole number above zero, not {value:?}"),
        },
        "live.api_url" => parse_api_url(value).map(|_| ()),
        "live.api_timeout_secs" => match value.parse::<u64>() {
            Ok(v) if v > 0 => Ok(()),
            _ => bail!("live.api_timeout_secs must be a whole number above zero, not {value:?}"),
        },
        "ui.language" if value == crate::i18n::SYSTEM || crate::i18n::find(value).is_some() => {
            Ok(())
        }
        "ui.language" => bail!("ui.language must be auto or a translated language, not {value:?}"),
        k if LIST_SETTINGS.contains(&k) => crate::listing::ListFilter::parse(value)
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("{k} is not a list filter: {e}")),
        "ui.scale" if value == "auto" => Ok(()),
        "ui.scale" => match value.parse::<f32>() {
            Ok(v) if v.is_finite() && v > 0.0 => Ok(()),
            _ => bail!("ui.scale must be auto or a number above zero, not {value:?}"),
        },
        "log.level" if matches!(value, "error" | "warn" | "info" | "debug" | "trace") => Ok(()),
        "log.level" => bail!("log.level must be error, warn, info, debug or trace, not {value:?}"),
        other => bail!("unknown setting {other:?}"),
    }
}

pub fn parse_api_url(value: &str) -> Result<String> {
    let url = url::Url::parse(value.trim())
        .map_err(|e| anyhow::anyhow!("live.api_url is not a URL: {e}"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        bail!("live.api_url must be an http or https URL, not {value:?}");
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

pub fn parse_relays(value: &str) -> Result<Vec<String>> {
    parse_relay_list("account.relays", value)
}

pub fn parse_relay_list(key: &str, value: &str) -> Result<Vec<String>> {
    let list: Vec<String> = value
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if list.is_empty() {
        bail!("{key} needs at least one relay URL");
    }
    for url in &list {
        nostr::types::url::RelayUrl::parse(url)
            .map_err(|e| anyhow::anyhow!("{key} has a bad URL {url:?}: {e}"))?;
    }
    Ok(list)
}

pub fn effective(store: &dyn ConfigStore) -> Result<BTreeMap<String, String>> {
    let stored = store.list()?;
    Ok(SETTINGS_LIST
        .iter()
        .map(|s| {
            let v = stored
                .get(s.key)
                .cloned()
                .unwrap_or_else(|| s.default.to_string());
            (s.key.to_string(), v)
        })
        .collect())
}

pub fn get_effective(store: &dyn ConfigStore, key: &str) -> Result<String> {
    let Some(setting) = SETTINGS_LIST.iter().find(|s| s.key == key) else {
        bail!("unknown setting {key:?}");
    };
    Ok(store
        .get(key)?
        .unwrap_or_else(|| setting.default.to_string()))
}

pub fn is_secret(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    ["secret", "token", "password", "nsec", "privkey", "key"]
        .iter()
        .any(|w| k.contains(w))
}

pub fn redacted(values: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(k, v)| {
            let v = if is_secret(k) {
                "<redacted>".to_string()
            } else {
                v.clone()
            };
            (k.clone(), v)
        })
        .collect()
}

pub struct RedbStore {
    db: Database,
}

impl RedbStore {
    pub fn open(path: &Path) -> Result<RedbStore> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        let db = Database::create(path)
            .with_context(|| format!("open settings store {}", path.display()))?;
        let store = RedbStore { db };
        store.migrate()?;
        Ok(store)
    }

    fn read_meta(&self, key: &str) -> Result<Option<String>> {
        let tx = self.db.begin_read()?;
        let Ok(table) = tx.open_table(META) else {
            return Ok(None);
        };
        Ok(table.get(key)?.map(|v| v.value().to_string()))
    }

    fn write_meta(&self, key: &str, value: &str) -> Result<()> {
        let tx = self.db.begin_write()?;
        {
            let mut table = tx.open_table(META)?;
            table.insert(key, value)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<u32> {
        match self.read_meta(VERSION_KEY)? {
            Some(v) => v.parse().context("schema version is not a number"),
            None => Ok(0),
        }
    }

    pub fn seeded_from(&self) -> Result<Option<String>> {
        self.read_meta(SEEDED_KEY)
    }

    pub fn seed_once(&self, seed_file: &Path) -> Result<bool> {
        if self.seeded_from()?.is_some() || !self.list()?.is_empty() || !seed_file.exists() {
            return Ok(false);
        }
        let text = std::fs::read_to_string(seed_file)
            .with_context(|| format!("read {}", seed_file.display()))?;
        let values = parse_seed(&text).with_context(|| format!("seed {}", seed_file.display()))?;
        for (k, v) in &values {
            validate(k, v)?;
        }
        for (k, v) in &values {
            self.set(k, v)?;
        }
        self.write_meta(SEEDED_KEY, &seed_file.display().to_string())?;
        tracing::info!(file = %seed_file.display(), keys = values.len(), "config seeded once from file");
        Ok(true)
    }
}

pub fn import(store: &dyn ConfigStore, values: &BTreeMap<String, String>) -> Result<()> {
    for (k, v) in values {
        validate(k, v)?;
    }
    for (k, v) in values {
        store.set(k, v)?;
    }
    Ok(())
}

fn flatten(prefix: &str, value: &toml::Value, out: &mut BTreeMap<String, String>) -> Result<()> {
    match value {
        toml::Value::Table(t) => {
            for (k, v) in t {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&key, v, out)?;
            }
            Ok(())
        }
        toml::Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
            Ok(())
        }
        toml::Value::Integer(i) => {
            out.insert(prefix.to_string(), i.to_string());
            Ok(())
        }
        toml::Value::Float(f) => {
            out.insert(prefix.to_string(), f.to_string());
            Ok(())
        }
        toml::Value::Boolean(b) => {
            out.insert(prefix.to_string(), b.to_string());
            Ok(())
        }
        _ => bail!("setting {prefix:?} has a value that is not text or a number"),
    }
}

pub fn parse_seed(text: &str) -> Result<BTreeMap<String, String>> {
    let table: toml::Table = text.parse().context("not valid TOML")?;
    let mut out = BTreeMap::new();
    flatten("", &toml::Value::Table(table), &mut out)?;
    Ok(out)
}

impl ConfigStore for RedbStore {
    fn get(&self, key: &str) -> Result<Option<String>> {
        let tx = self.db.begin_read()?;
        let Ok(table) = tx.open_table(SETTINGS) else {
            return Ok(None);
        };
        Ok(table.get(key)?.map(|v| v.value().to_string()))
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        validate(key, value)?;
        let tx = self.db.begin_write()?;
        {
            let mut table = tx.open_table(SETTINGS)?;
            table.insert(key, value)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn list(&self) -> Result<BTreeMap<String, String>> {
        let tx = self.db.begin_read()?;
        let Ok(table) = tx.open_table(SETTINGS) else {
            return Ok(BTreeMap::new());
        };
        let mut out = BTreeMap::new();
        for row in table.iter()? {
            let (k, v) = row?;
            out.insert(k.value().to_string(), v.value().to_string());
        }
        Ok(out)
    }

    fn migrate(&self) -> Result<u32> {
        let from = self.schema_version()?;
        if from > SCHEMA_VERSION {
            bail!("settings store is schema {from}, this build reads up to {SCHEMA_VERSION}");
        }
        if from < 1 {
            let tx = self.db.begin_write()?;
            {
                let mut table = tx.open_table(SETTINGS)?;
                let old = table.remove("theme")?.map(|v| v.value().to_string());
                if let Some(v) = old {
                    table.insert("ui.theme", v.as_str())?;
                }
            }
            tx.commit()?;
        }
        if from != SCHEMA_VERSION {
            self.write_meta(VERSION_KEY, &SCHEMA_VERSION.to_string())?;
            tracing::info!(from, to = SCHEMA_VERSION, "settings store migrated");
        }
        Ok(SCHEMA_VERSION)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, RedbStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = RedbStore::open(&dir.path().join("s.redb")).unwrap();
        (dir, s)
    }

    #[test]
    fn set_then_get_and_list_round_trip() {
        let (_d, s) = store();
        assert_eq!(s.get("ui.theme").unwrap(), None);
        s.set("ui.theme", "daylight").unwrap();
        assert_eq!(s.get("ui.theme").unwrap().as_deref(), Some("daylight"));
        assert_eq!(s.list().unwrap().len(), 1);
        assert_eq!(get_effective(&s, "log.level").unwrap(), "info");
    }

    #[test]
    fn bad_values_and_unknown_keys_are_refused() {
        let (_d, s) = store();
        assert!(s.set("ui.theme", "neon").is_err());
        assert!(s.set("ui.scale", "0").is_err());
        assert!(s.set("nope", "x").is_err());
        assert!(s.list().unwrap().is_empty());
    }

    #[test]
    fn a_version_zero_store_migrates_to_current() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.redb");
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            {
                let mut t = tx.open_table(SETTINGS).unwrap();
                t.insert("theme", "daylight").unwrap();
            }
            tx.commit().unwrap();
        }
        let s = RedbStore::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(s.get("ui.theme").unwrap().as_deref(), Some("daylight"));
        assert_eq!(s.get("theme").unwrap(), None);
    }

    #[test]
    fn a_newer_store_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.redb");
        {
            let s = RedbStore::open(&path).unwrap();
            s.write_meta(VERSION_KEY, "99").unwrap();
        }
        assert!(RedbStore::open(&path).is_err());
    }

    #[test]
    fn the_seed_file_is_read_once_and_never_again() {
        let dir = tempfile::tempdir().unwrap();
        let seed = dir.path().join("zap-glass.toml");
        std::fs::write(&seed, "[ui]\ntheme = \"daylight\"\n").unwrap();
        let s = RedbStore::open(&dir.path().join("s.redb")).unwrap();
        assert!(s.seed_once(&seed).unwrap());
        assert_eq!(s.get("ui.theme").unwrap().as_deref(), Some("daylight"));
        s.set("ui.theme", "cinema").unwrap();
        std::fs::write(&seed, "[ui]\ntheme = \"daylight\"\n").unwrap();
        assert!(!s.seed_once(&seed).unwrap());
        assert_eq!(s.get("ui.theme").unwrap().as_deref(), Some("cinema"));
        assert!(seed.exists());
    }

    #[test]
    fn a_seed_with_an_unknown_key_names_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let seed = dir.path().join("zap-glass.toml");
        std::fs::write(&seed, "bogus = 1\n").unwrap();
        let s = RedbStore::open(&dir.path().join("s.redb")).unwrap();
        let err = format!("{:#}", s.seed_once(&seed).unwrap_err());
        assert!(err.contains("bogus"), "{err}");
    }

    #[test]
    fn secrets_are_redacted_in_listings() {
        let mut m = BTreeMap::new();
        m.insert("signer.token".to_string(), "hunter2".to_string());
        m.insert("ui.theme".to_string(), "cinema".to_string());
        let r = redacted(&m);
        assert_eq!(r["signer.token"], "<redacted>");
        assert_eq!(r["ui.theme"], "cinema");
    }
}
