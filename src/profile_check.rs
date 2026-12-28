use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use nostr::key::PublicKey;
use nostr::nips::nip05::{Nip05Address, Nip05Profile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    InvalidNostrAddress,
    NotYourNostrAddress,
    InvalidLightningAddress,
}

impl FieldError {
    pub fn message(self) -> &'static str {
        match self {
            FieldError::InvalidNostrAddress => "Invalid nostr address",
            FieldError::NotYourNostrAddress => "Nostr address does not belong to you",
            FieldError::InvalidLightningAddress => "Invalid lightning address",
        }
    }
}

pub fn nip05_address(text: &str) -> Result<Nip05Address, FieldError> {
    if !text.contains('@') {
        return Err(FieldError::InvalidNostrAddress);
    }
    Nip05Address::parse(text).map_err(|_| FieldError::InvalidNostrAddress)
}

pub fn judge_nip05(address: &Nip05Address, body: &str, who: &PublicKey) -> Option<FieldError> {
    match Nip05Profile::from_raw_json(address, body) {
        Ok(p) if p.public_key == *who => None,
        Ok(_) => Some(FieldError::NotYourNostrAddress),
        Err(_) => Some(FieldError::InvalidNostrAddress),
    }
}

fn get(url: &str, timeout: Duration) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| anyhow!("{e}"))
}

pub fn check_nip05(text: &str, who: &PublicKey, timeout: Duration) -> Option<FieldError> {
    if text.is_empty() {
        return None;
    }
    let started = Instant::now();
    let verdict = match nip05_address(text) {
        Ok(address) => match get(address.url().as_str(), timeout) {
            Ok(body) => judge_nip05(&address, &body, who),
            Err(e) => {
                tracing::warn!(domain = address.domain(), error = %e, "nip05 request failed");
                Some(FieldError::InvalidNostrAddress)
            }
        },
        Err(e) => Some(e),
    };
    tracing::info!(
        ?verdict,
        millis = started.elapsed().as_millis() as u64,
        "nostr address checked"
    );
    verdict
}

pub fn check_lud16(text: &str, timeout: Duration) -> Option<FieldError> {
    if text.is_empty() {
        return None;
    }
    let started = Instant::now();
    let verdict = match crate::zap::resolve(text, timeout) {
        Ok(_) => None,
        Err(e) => {
            tracing::warn!(error = %e, "lightning address did not resolve");
            Some(FieldError::InvalidLightningAddress)
        }
    };
    tracing::info!(
        ?verdict,
        millis = started.elapsed().as_millis() as u64,
        "lightning address checked"
    );
    verdict
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d";
    const OTHER: &str = "32e1827635450ebb3c5a7d12c1f8e7b2b514439ac10a67eef3d9fd9c5c68e245";

    #[test]
    fn nostr_address_without_a_name_is_invalid() {
        for bad in ["bob", "a@b@c.com", "bob@", "@"] {
            assert_eq!(
                nip05_address(bad).err(),
                Some(FieldError::InvalidNostrAddress),
                "{bad}"
            );
        }
    }

    #[test]
    fn nostr_address_must_point_at_the_signed_in_key() {
        let me = PublicKey::parse(ME).unwrap();
        let address = nip05_address("bob@example.com").unwrap();
        let body = |k: &str| format!(r#"{{"names":{{"bob":"{k}"}}}}"#);
        assert_eq!(judge_nip05(&address, &body(ME), &me), None);
        assert_eq!(
            judge_nip05(&address, &body(OTHER), &me),
            Some(FieldError::NotYourNostrAddress)
        );
        assert_eq!(
            judge_nip05(&address, r#"{"names":{}}"#, &me),
            Some(FieldError::InvalidNostrAddress)
        );
    }

    #[test]
    fn empty_fields_show_no_error() {
        let me = PublicKey::parse(ME).unwrap();
        assert_eq!(check_nip05("", &me, Duration::from_secs(1)), None);
        assert_eq!(check_lud16("", Duration::from_secs(1)), None);
    }

    #[test]
    fn unresolvable_lightning_address_is_invalid() {
        assert_eq!(
            check_lud16("not an address", Duration::from_secs(1)),
            Some(FieldError::InvalidLightningAddress)
        );
    }
}
