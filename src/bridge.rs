use anyhow::{Context, Result, bail};
use serde_json::Value;

pub fn reply(raw: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(raw).context("bad bridge reply")?;
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        bail!("{e}");
    }
    Ok(v)
}
