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

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct KeyringStore;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl SecretStore for KeyringStore {
    fn name(&self) -> &'static str {
        "platform credential store"
    }
    fn get(&self, account: &str) -> Result<Option<String>> {
        let entry =
            keyring::Entry::new(SERVICE, account).map_err(|e| anyhow!("credential store: {e}"))?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(anyhow!("credential store: {e}")),
        }
    }
    fn set(&self, account: &str, secret: &str) -> Result<()> {
        let entry =
            keyring::Entry::new(SERVICE, account).map_err(|e| anyhow!("credential store: {e}"))?;
        entry
            .set_password(secret)
            .map_err(|e| anyhow!("credential store: {e}"))
    }
    fn delete(&self, account: &str) -> Result<()> {
        let entry =
            keyring::Entry::new(SERVICE, account).map_err(|e| anyhow!("credential store: {e}"))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(anyhow!("credential store: {e}")),
        }
    }
}

pub fn platform_store() -> Box<dyn SecretStore> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Box::new(KeyringStore)
    }
    #[cfg(target_os = "android")]
    {
        Box::new(crate::android::KeystoreStore)
    }
    #[cfg(target_os = "ios")]
    {
        Box::new(UnavailableStore {
            reason: "this platform has no credential store crate wired yet".to_string(),
        })
    }
}
