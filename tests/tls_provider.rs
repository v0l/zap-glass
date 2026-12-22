#[allow(deprecated)]
fn client_config() {
    let _ = rustls::ClientConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth();
}

#[test]
fn client_config_panics_without_a_provider() {
    let r = std::panic::catch_unwind(client_config);
    assert!(r.is_err(), "both providers enabled must not pick one");
}

#[test]
fn client_config_builds_after_init_crypto() {
    zap_glass::tls::init_crypto();
    zap_glass::tls::init_crypto();
    client_config();
    assert!(rustls::crypto::CryptoProvider::get_default().is_some());
}

#[test]
fn only_init_crypto_installs_a_provider() {
    let mut hits = Vec::new();
    let mut stack = vec![std::path::PathBuf::from("src")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && p.file_name().unwrap() != "tls.rs"
                && std::fs::read_to_string(&p)
                    .unwrap()
                    .contains("install_default")
            {
                hits.push(p);
            }
        }
    }
    assert!(hits.is_empty(), "{hits:?}");
}

#[test]
fn every_process_entry_calls_init_crypto() {
    let lib = std::fs::read_to_string("src/lib.rs").unwrap();
    for entry in ["pub fn main_with", "pub fn run_gui", "fn android_main"] {
        let start = lib.find(entry).unwrap_or_else(|| panic!("{entry}"));
        let rest = &lib[start + entry.len()..];
        let end = rest
            .find("\nfn ")
            .into_iter()
            .chain(rest.find("\npub fn "))
            .min()
            .unwrap_or(rest.len());
        assert!(rest[..end].contains("tls::init_crypto()"), "{entry}");
    }
}
