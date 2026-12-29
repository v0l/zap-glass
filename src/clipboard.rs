use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};

#[cfg(target_os = "android")]
use crate::android as platform;
#[cfg(target_os = "ios")]
use crate::ios as platform;

pub trait ClipboardSink: Send + Sync {
    fn available(&self) -> bool;
    fn set(&self, text: &str) -> Result<()>;
}

pub struct OsClipboard;

impl ClipboardSink for OsClipboard {
    fn available(&self) -> bool {
        true
    }

    fn set(&self, text: &str) -> Result<()> {
        let out = platform::set_clipboard(text).map_err(|e| anyhow!("clipboard: {e:#}"));
        match &out {
            Ok(()) => tracing::info!(chars = text.chars().count(), "text copied"),
            Err(e) => tracing::error!("{e:#}"),
        }
        out
    }
}

pub struct NoClipboard;

impl ClipboardSink for NoClipboard {
    fn available(&self) -> bool {
        false
    }

    fn set(&self, _: &str) -> Result<()> {
        Err(anyhow!("this device has no clipboard"))
    }
}

pub fn platform_sink() -> Arc<dyn ClipboardSink> {
    Arc::new(OsClipboard)
}

#[derive(Default)]
pub struct MemorySink {
    pub last: Mutex<Option<String>>,
}

impl ClipboardSink for MemorySink {
    fn available(&self) -> bool {
        true
    }

    fn set(&self, text: &str) -> Result<()> {
        *self.last.lock().map_err(|_| anyhow!("sink poisoned"))? = Some(text.to_string());
        Ok(())
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod platform {
    use anyhow::Result;

    pub fn set_clipboard(text: &str) -> Result<()> {
        arboard::Clipboard::new()?.set_text(text.to_string())?;
        Ok(())
    }
}
