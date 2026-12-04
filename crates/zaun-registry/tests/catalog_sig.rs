//! Catalog signatures and client verification, with serial state.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::{
    FileSeenStore, MemorySeenStore, SeenStore, decode_signature, sign_catalog, verify_catalog,
    verify_catalog_and_record,
};
use zaun_registry::spec::{Freshness, KeyId, RegistryKey};

const DAY: u64 = 86_400;
const NOW: u64 = 100 * DAY;

fn key() -> (SecretKeyFile, RegistryKey) {
    let (secret, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    (secret, RegistryKey(public.key))
}

fn catalog(id: KeyId, serial: u64) -> Vec<u8> {
    format!(
        r#"{{"spec":1,"registry":{{"id":"{id}","name":"R","profile":"private",
        "catalog_url":"https://r.example/catalog.json","artifact_hosts":["github.com"],
        "redirect_hosts":["objects.githubusercontent.com"]}},
        "serial":{serial},"issued_at":{s},"expires":{e},"bots":[],"publishers":[],
        "advisories":[],"collections":[],"revoked_keys":[]}}"#,
        s = NOW,
        e = NOW + 30 * DAY
    )
    .into_bytes()
}

fn code<T: std::fmt::Debug>(r: Result<T, zaun_registry::Diagnostic>) -> &'static str {
    r.unwrap_err().code.as_str()
}

#[test]
fn sign_then_verify_over_exact_bytes() {
    let (secret, pinned) = key();
    let bytes = catalog(secret.id(), NOW);
    let sig = sign_catalog(&secret, &bytes).unwrap();
    assert_eq!(sig.len(), 4499);
    assert!(
        sig.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    );
    let v = verify_catalog(&pinned, &bytes, &format!("{sig}\r\n \t"), NOW, None).unwrap();
    assert_eq!(v.registry, secret.id());
    assert_eq!(v.freshness, Freshness::Current);
    assert_eq!(v.seen.serial, NOW);
    let late = verify_catalog(&pinned, &bytes, &sig, NOW + 31 * DAY, None).unwrap();
    assert_eq!(late.freshness, Freshness::Expired);
    assert!(v.installable().is_ok());
    assert_eq!(code(late.installable()), "E-CATALOG-EXPIRED");
}

#[test]
fn tampering_and_wrong_keys_are_refused() {
    let (secret, pinned) = key();
    let bytes = catalog(secret.id(), NOW);
    let sig = sign_catalog(&secret, &bytes).unwrap();
    // One byte of the catalog (white space only, still valid JSON).
    let mut tampered = bytes.clone();
    let at = tampered.iter().position(|b| *b == b'\n').unwrap();
    tampered[at] = b' ';
    assert_eq!(
        code(verify_catalog(&pinned, &tampered, &sig, NOW, None)),
        "E-CATALOG-SIGNATURE"
    );
    // Another pinned key.
    let (_, other) = key();
    assert_eq!(
        code(verify_catalog(&other, &bytes, &sig, NOW, None)),
        "E-CATALOG-SIGNATURE"
    );
    // Leading white space, padding, a cut signature, a foreign character.
    for bad in [
        format!(" {sig}"),
        format!("{sig}="),
        sig[1..].to_owned(),
        sig.replace('A', "+"),
    ] {
        assert_eq!(code(decode_signature(&bad)), "E-CATALOG-SIGNATURE");
    }
    // Signed by the pinned key but naming another registry.
    let (stranger, _) = key();
    let foreign = catalog(stranger.id(), NOW);
    let sig = sign_catalog(&secret, &foreign).unwrap();
    assert_eq!(
        code(verify_catalog(&pinned, &foreign, &sig, NOW, None)),
        "E-CATALOG-REGISTRY"
    );
    // A publisher's signature over the bytes with the package context never verifies.
    let pkg = zaun_community_protocol::crypto::sign(
        secret.secret(),
        zaun_community_protocol::crypto::Context::BotPackage,
        &bytes,
    )
    .unwrap();
    let text = zaun_community_protocol::b64::encode(pkg.as_bytes());
    assert_eq!(
        code(verify_catalog(&pinned, &bytes, &text, NOW, None)),
        "E-CATALOG-SIGNATURE"
    );
}

fn rollback_with(store: &mut dyn SeenStore) {
    let (secret, pinned) = key();
    let signed = |serial| {
        let bytes = catalog(secret.id(), serial);
        let sig = sign_catalog(&secret, &bytes).unwrap();
        (bytes, sig)
    };
    let (new, new_sig) = signed(NOW + 10);
    let (old, old_sig) = signed(NOW + 5);
    verify_catalog_and_record(store, &pinned, &new, &new_sig, NOW).unwrap();
    assert_eq!(store.get(&secret.id()).unwrap().unwrap().serial, NOW + 10);
    // The older catalog is a rollback; the store keeps the newer serial.
    let err = verify_catalog_and_record(store, &pinned, &old, &old_sig, NOW).unwrap_err();
    assert_eq!(err.code.as_str(), "E-CATALOG-SERIAL");
    assert_eq!(store.get(&secret.id()).unwrap().unwrap().serial, NOW + 10);
    // The same catalog again is fine; the same serial with other bytes is not.
    verify_catalog_and_record(store, &pinned, &new, &new_sig, NOW).unwrap();
    let mut other = new.clone();
    other.push(b'\n');
    let other_sig = sign_catalog(&secret, &other).unwrap();
    let err = verify_catalog_and_record(store, &pinned, &other, &other_sig, NOW).unwrap_err();
    assert_eq!(err.code.as_str(), "E-CATALOG-SERIAL");
    // A failed signature stores nothing.
    let (newest, _) = signed(NOW + 20);
    assert!(verify_catalog_and_record(store, &pinned, &newest, &new_sig, NOW).is_err());
    assert_eq!(store.get(&secret.id()).unwrap().unwrap().serial, NOW + 10);
    // Only an explicit reset forgets.
    store.reset(&secret.id()).unwrap();
    verify_catalog_and_record(store, &pinned, &old, &old_sig, NOW).unwrap();
}

#[test]
fn serial_rollback_is_refused_in_memory() {
    rollback_with(&mut MemorySeenStore::new());
}

#[test]
fn serial_rollback_is_refused_on_disk_and_a_corrupt_store_fails_closed() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("seen");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("seen.json");
    let mut store = FileSeenStore::new(&path);
    rollback_with(&mut store);
    // A fresh handle reads what the first wrote.
    let (secret, pinned) = key();
    let bytes = catalog(secret.id(), NOW + 1);
    let sig = sign_catalog(&secret, &bytes).unwrap();
    verify_catalog_and_record(&mut store, &pinned, &bytes, &sig, NOW).unwrap();
    let reopened = FileSeenStore::new(&path);
    assert_eq!(reopened.get(&secret.id()).unwrap().unwrap().serial, NOW + 1);
    // A damaged file is an error, never "nothing seen".
    std::fs::write(&path, b"{not json").unwrap();
    let err = verify_catalog_and_record(&mut store, &pinned, &bytes, &sig, NOW).unwrap_err();
    assert_eq!(err.code.as_str(), "E-CATALOG-SERIAL");
    assert_eq!(std::fs::read(&path).unwrap(), b"{not json");
}

#[test]
fn oversized_catalogs_are_refused_before_verifying() {
    let (secret, pinned) = key();
    let big = vec![b' '; (16 << 20) + 1];
    assert_eq!(code(sign_catalog(&secret, &big)), "E-LIMIT");
    let sig = sign_catalog(&secret, b"{}").unwrap();
    assert_eq!(
        code(verify_catalog(&pinned, &big, &sig, NOW, None)),
        "E-LIMIT"
    );
}
