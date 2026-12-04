//! Regressions from the Phase 2 developer-experience review: a key given in the wrong
//! form says what it is, a secret key in a registry is called a leak, and parse errors
//! name values in plain words.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;

use zaun_registry::keys::{KeyKind, SecretKeyFile, looks_like_secret};
use zaun_registry::repo::RepoState;
use zaun_registry::spec::{RegistryConfig, read};

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_public_key_file_given_as_the_secret_one_is_named() {
    let dir = tmp("dx-pub-as-secret");
    let (secret, public) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let path = dir.join("publisher.key");
    secret.write(&path).unwrap();
    let pub_path = dir.join("publisher.key.pub");
    public.write(&pub_path).unwrap();
    let err = SecretKeyFile::read(&pub_path, KeyKind::Publisher).unwrap_err();
    assert!(err.message.contains("public key file"), "{err:?}");
    assert!(err.hint.contains("without .pub"), "{err:?}");
    assert!(SecretKeyFile::read(&path, KeyKind::Publisher).is_ok());
}

#[test]
fn a_secret_key_in_a_registry_is_called_a_leak_without_quoting_it() {
    let (secret, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let armor = secret.to_armor();
    assert!(looks_like_secret(armor.as_bytes()));
    let mut files = BTreeMap::new();
    files.insert(
        "bots/io.github.example.ping/publisher.key".to_owned(),
        armor.as_bytes().to_vec(),
    );
    files.insert("publisher.key".to_owned(), armor.as_bytes().to_vec());
    let loaded = RepoState::from_files(files);
    let leaks: Vec<_> = loaded
        .diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "E-KEY-FILE")
        .collect();
    assert_eq!(leaks.len(), 2, "{:?}", loaded.diagnostics);
    let body = armor.lines().nth(3).unwrap();
    for d in leaks {
        assert!(d.message.contains("secret key"), "{d:?}");
        assert!(!format!("{d:?}").contains(body), "never quoted");
    }
}

#[test]
fn parse_errors_name_values_in_plain_words() {
    let text = "spec = 1\nname = \"X\"\nprofile = \"private\"\nkey = \"AAAA\"\ncatalog_url = \"http://x.example/catalog.json\"\n";
    let err = read::<RegistryConfig>("registry.toml", text.as_bytes()).unwrap_err();
    assert_eq!(
        err.message,
        "not a valid https link: must start with https://"
    );
    let text = text.replace("http://", "https://");
    let err = read::<RegistryConfig>("registry.toml", text.as_bytes()).unwrap_err();
    assert!(!err.message.contains("PublicKey"), "{err:?}");
    assert!(
        err.hint
            .contains("https://github.com/zaunchat/zaun-registry"),
        "{err:?}"
    );
}
