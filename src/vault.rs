use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Result, anyhow};

pub const SERVICE: &str = "zap-glass";
pub const ACCOUNT: &str = "session";

pub trait SecretStore: Send + Sync {
    fn name(&self) -> &'static str;
    fn get(&self, account: &str) -> Result<Option<String>>;
    fn set(&self, account: &str, secret: &str) -> Result<()>;
    fn delete(&self, account: &str) -> Result<()>;
}

#[derive(Default)]
pub struct MemoryStore {
    map: Mutex<HashMap<String, String>>,
}

impl SecretStore for MemoryStore {
    fn name(&self) -> &'static str {
        "memory"
    }
    fn get(&self, account: &str) -> Result<Option<String>> {
        let map = self.map.lock().map_err(|_| anyhow!("store poisoned"))?;
        Ok(map.get(account).cloned())
    }
    fn set(&self, account: &str, secret: &str) -> Result<()> {
        let mut map = self.map.lock().map_err(|_| anyhow!("store poisoned"))?;
        map.insert(account.to_string(), secret.to_string());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<()> {
        let mut map = self.map.lock().map_err(|_| anyhow!("store poisoned"))?;
        map.remove(account);
        Ok(())
    }
}

pub struct UnavailableStore {
    pub reason: String,
}

impl SecretStore for UnavailableStore {
    fn name(&self) -> &'static str {
        "unavailable"
    }
    fn get(&self, _: &str) -> Result<Option<String>> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> Result<()> {
        Err(anyhow!("no credential store: {}", self.reason))
    }
    fn delete(&self, _: &str) -> Result<()> {
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
pub struct KeyringStore;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use keyring::{Entry, Error as KeyError};
#[cfg(target_os = "ios")]
use keyring_core::{Entry, Error as KeyError};

#[cfg(target_os = "ios")]
fn credential_entry(account: &str) -> Result<Entry> {
    static STORE: std::sync::OnceLock<std::result::Result<(), String>> = std::sync::OnceLock::new();
    STORE
        .get_or_init(|| {
            apple_native_keyring_store::protected::Store::new()
                .map(|store| keyring_core::set_default_store(store))
                .map_err(|e| e.to_string())
        })
        .clone()
        .map_err(|e| anyhow!("credential store: {e}"))?;
    Entry::new(SERVICE, account).map_err(|e| anyhow!("credential store: {e}"))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn credential_entry(account: &str) -> Result<Entry> {
    Entry::new(SERVICE, account).map_err(|e| anyhow!("credential store: {e}"))
}

#[cfg(not(target_os = "android"))]
impl SecretStore for KeyringStore {
    fn name(&self) -> &'static str {
        "platform credential store"
    }
    fn get(&self, account: &str) -> Result<Option<String>> {
        match credential_entry(account)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(KeyError::NoEntry) => Ok(None),
            Err(e) => Err(anyhow!("credential store: {e}")),
        }
    }
    fn set(&self, account: &str, secret: &str) -> Result<()> {
        credential_entry(account)?
            .set_password(secret)
            .map_err(|e| anyhow!("credential store: {e}"))
    }
    fn delete(&self, account: &str) -> Result<()> {
        match credential_entry(account)?.delete_credential() {
            Ok(()) | Err(KeyError::NoEntry) => Ok(()),
            Err(e) => Err(anyhow!("credential store: {e}")),
        }
    }
}

pub fn platform_store() -> Box<dyn SecretStore> {
    #[cfg(not(target_os = "android"))]
    {
        Box::new(KeyringStore)
    }
    #[cfg(target_os = "android")]
    {
        Box::new(UnavailableStore {
            reason: "this platform has no credential store crate wired yet".to_string(),
        })
    }
}
