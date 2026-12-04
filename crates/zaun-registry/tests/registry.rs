//! `registry.toml`: identity, policy bounds and the registry id.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_community_protocol::crypto::{SECRET_KEY_LEN, SecretKey};
use zaun_registry::spec::{KeyId, RegistryConfig, RegistryKey, read};

fn key() -> String {
    let public = SecretKey::from_bytes(&[7; SECRET_KEY_LEN]).public_key();
    serde_json::to_value(RegistryKey(public))
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

fn registry(profile: &str, policy: &str) -> Result<RegistryConfig, String> {
    let text = format!(
        "spec = 1\nname = \"Test\"\nprofile = \"{profile}\"\nkey = \"{}\"\n\
         catalog_url = \"https://r.example/catalog.json\"\n{policy}",
        key()
    );
    read::<RegistryConfig>("registry.toml", text.as_bytes()).map_err(|d| d.message)
}

#[test]
fn registry_reads_with_default_policy() {
    let r = registry("private", "").unwrap();
    assert_eq!(r.policy.catalog_lifetime_days.get(), 30);
    assert_eq!(r.policy.artifact_hosts[0].as_str(), "github.com");
    assert_eq!(r.id(), KeyId::of(&r.key.0));
    let again: RegistryConfig = toml::from_str(&toml::to_string(&r).unwrap()).unwrap();
    assert_eq!(again, r);
}

#[test]
fn registry_policy_is_bounded() {
    assert!(registry("private", "[policy]\ncatalog_lifetime_days = 45\n").is_ok());
    assert!(registry("private", "[policy]\ncatalog_lifetime_days = 46\n").is_err());
    assert!(registry("private", "[policy]\ncatalog_lifetime_days = 4294967295\n").is_err());
    assert!(registry("private", "[policy]\nmax_package_bytes = 68157441\n").is_err());
    for hosts in [r#"["*"]"#, r#"["127.0.0.1"]"#, r#"[""]"#, "[]"] {
        assert!(
            registry("private", &format!("[policy]\nartifact_hosts = {hosts}\n")).is_err(),
            "{hosts}"
        );
    }
    let both = "[policy]\nredirect_hosts = [\"github.com\"]\n";
    assert!(
        registry("private", both).is_err(),
        "artifact and redirect host at once"
    );
    assert!(
        registry("community", "").is_err(),
        "community needs policy.official"
    );
    let spec2 = registry("private", "").map(|_| ()).and_then(|()| {
        let text = format!("spec = 2\nname = \"T\"\nprofile = \"private\"\nkey = \"{}\"\ncatalog_url = \"https://r.example/c.json\"\n", key());
        read::<RegistryConfig>("r", text.as_bytes()).map(|_| ()).map_err(|d| d.message)
    });
    assert!(spec2.is_err());
}
