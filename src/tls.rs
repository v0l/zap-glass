use rustls::crypto::{CryptoProvider, aws_lc_rs};

pub fn provider_name() -> &'static str {
    "aws-lc-rs"
}

pub fn installed() -> bool {
    CryptoProvider::get_default().is_some()
}

pub fn init_crypto() {
    if CryptoProvider::get_default().is_some() {
        tracing::debug!(provider = provider_name(), "tls provider already installed");
        return;
    }
    match aws_lc_rs::default_provider().install_default() {
        Ok(()) => tracing::info!(provider = provider_name(), "tls provider installed"),
        Err(_) if CryptoProvider::get_default().is_some() => {
            tracing::debug!(
                provider = provider_name(),
                "tls provider installed concurrently"
            )
        }
        Err(_) => tracing::error!(provider = provider_name(), "tls provider install failed"),
    }
}
