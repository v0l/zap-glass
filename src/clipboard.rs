use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};

pub trait ClipboardSink: Send + Sync {
    fn available(&self) -> bool;
    fn set(&self, text: &str) -> Result<()>;
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct OsClipboard;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl ClipboardSink for OsClipboard {
    fn available(&self) -> bool {
        true
    }

    fn set(&self, text: &str) -> Result<()> {
        let mut board = arboard::Clipboard::new().map_err(|e| anyhow!("clipboard: {e}"))?;
        board
            .set_text(text.to_string())
            .map_err(|e| anyhow!("clipboard: {e}"))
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
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Arc::new(OsClipboard)
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        Arc::new(NoClipboard)
    }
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
