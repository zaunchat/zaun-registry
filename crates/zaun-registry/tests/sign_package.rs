//! Signing a `.zbot` package with a publisher key.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_community_protocol::crypto::content_hash;
use zaun_community_protocol::signed::{
    BotPackage, parse_package, verify_package, write_unsigned_package,
};
use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::sign_package;

const WORLD: &str = "zaun:bot/bot@0.2.0";

fn unsigned() -> Vec<u8> {
    let manifest = br#"{"app_id":"io.github.alice.ping","version":"1.2.0","name":"Ping"}"#;
    let component = b"\0asm\x0d\0\x01\0".to_vec();
    let header = BotPackage {
        app_id: "io.github.alice.ping".into(),
        version: "1.2.0".into(),
        publisher_key: None,
        world: WORLD.into(),
        manifest_sha3: content_hash(manifest),
        component_sha3: content_hash(&component),
        created_at: 1,
    };
    write_unsigned_package(&header, manifest, &component).unwrap()
}

#[test]
fn unsigned_package_is_signed_and_verifies_as_a_host_checks_it() {
    let input = unsigned();
    assert!(verify_package(parse_package(&input).unwrap(), false).is_err());
    let (key, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let signed = sign_package(&input, &key, 1_796_200_000_000).unwrap();
    let verified = verify_package(parse_package(&signed.bytes).unwrap(), false).unwrap();
    assert_eq!(
        verified.publisher.map(zaun_registry::spec::KeyId),
        Some(key.id())
    );
    assert_eq!(signed.key, key.id());
    assert_eq!(verified.header.world, WORLD);
    assert_eq!(verified.header.created_at, 1_796_200_000_000);
    assert_eq!(verified.header.app_id, "io.github.alice.ping");
    assert_eq!(
        signed.sha3.as_str(),
        zaun_registry::spec::to_hex(&content_hash(&signed.bytes))
    );
    assert_eq!(
        signed.header_hash.as_str(),
        zaun_registry::spec::to_hex(&verified.header_hash)
    );
    let before = parse_package(&input).unwrap();
    assert_eq!(verified.manifest, before.manifest);
    assert_eq!(verified.component, before.component);

    // Re-signing with another key moves the package to that key.
    let (other, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let again = sign_package(&signed.bytes, &other, 5).unwrap();
    let verified = verify_package(parse_package(&again.bytes).unwrap(), false).unwrap();
    assert_eq!(
        verified.publisher.map(zaun_registry::spec::KeyId),
        Some(other.id())
    );
}

#[test]
fn damaged_packages_are_not_signed() {
    let (key, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let code = |bytes: &[u8]| sign_package(bytes, &key, 1).unwrap_err().code.as_str();
    assert_eq!(code(b"not a package"), "E-PACKAGE");
    let mut changed = unsigned();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    assert_eq!(code(&changed), "E-PACKAGE");
}
