#[test]
#[allow(deprecated)]
fn client_config_panics_without_a_provider() {
    let r = std::panic::catch_unwind(|| {
        rustls::ClientConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth()
    });
    assert!(r.is_err(), "both providers enabled must not pick one");
}
