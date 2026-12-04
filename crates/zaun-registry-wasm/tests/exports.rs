//! The browser exports, run natively: JSON in, JSON out, never a panic.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;
use zaun_community_protocol::b64;
use zaun_community_protocol::crypto::content_hash;
use zaun_community_protocol::signed::{BotPackage, write_unsigned_package};
use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::{sign_catalog, sign_package};
use zaun_registry_wasm::{
    inspect_package, inspect_package_with, verify_catalog, verify_catalog_with, verify_history,
};

const DAY: u64 = 86_400;
const NOW: u64 = 100 * DAY;

fn unsigned() -> Vec<u8> {
    unsigned_for("zaun:bot/bot@0.2.0")
}

fn unsigned_for(world: &str) -> Vec<u8> {
    let manifest = br#"{"app_id":"io.github.alice.ping","version":"1.2.0","name":"Ping"}"#;
    let component = b"\0asm\x0d\0\x01\0".to_vec();
    let header = BotPackage {
        app_id: "io.github.alice.ping".into(),
        version: "1.2.0".into(),
        publisher_key: None,
        world: world.into(),
        manifest_sha3: content_hash(manifest),
        component_sha3: content_hash(&component),
        created_at: 1,
    };
    write_unsigned_package(&header, manifest, &component).unwrap()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn codes(v: &Value) -> Vec<String> {
    v["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["code"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn inspect_reports_fields_signature_and_findings() {
    let (key, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let signed = sign_package(&unsigned(), &key, 7).unwrap();
    let v = json(&inspect_package(&signed.bytes));
    assert_eq!(v["app_id"], "io.github.alice.ping");
    assert_eq!(v["version"], "1.2.0");
    assert_eq!(v["world"], "zaun:bot/bot@0.2.0");
    assert_eq!(v["publisher_id"], key.id().to_string());
    assert_eq!(v["signed_ok"], true);
    assert_eq!(v["manifest"]["name"], "Ping");
    assert_eq!(v["sha3"], signed.sha3.to_string());
    assert_eq!(v["header_hash"], signed.header_hash.to_string());
    assert_eq!(v["component_size"], 8);
    assert_eq!(v["valid"], true, "{v}");
    assert!(codes(&v).is_empty());

    // Signed, but for a world no host runs: the signature is fine, the package is not.
    let other_world = sign_package(&unsigned_for("zaun:bot/bot@9.0.0"), &key, 7).unwrap();
    let v = json(&inspect_package(&other_world.bytes));
    assert_eq!(
        (v["signed_ok"].clone(), v["valid"].clone()),
        (true.into(), false.into())
    );
    assert_eq!(codes(&v), ["E-WORLD"]);

    let v = json(&inspect_package(&unsigned()));
    assert_eq!(v["signed_ok"], false);
    assert_eq!(v["publisher_id"], Value::Null);
    // What an unsigned file claims is never shown as fact.
    assert_eq!(v["app_id"], Value::Null);
    assert_eq!(v["claimed"]["app_id"], "io.github.alice.ping");
    assert_eq!(codes(&v)[0], "E-UNSIGNED");

    let v = json(&inspect_package(b"ZBOT\x01junk"));
    assert_eq!(v["app_id"], Value::Null);
    assert_eq!(codes(&v), ["E-PACKAGE"]);
}

fn catalog(id: &str, serial: u64) -> Vec<u8> {
    format!(
        r#"{{"spec":1,"registry":{{"id":"{id}","name":"R","profile":"community",
        "catalog_url":"https://r.example/catalog.json","artifact_hosts":["github.com"],
        "redirect_hosts":["objects.githubusercontent.com"]}},
        "serial":{serial},"issued_at":{NOW},"expires":{e},"bots":[],"publishers":[],
        "advisories":[],"collections":[],"revoked_keys":[]}}"#,
        e = NOW + 30 * DAY
    )
    .into_bytes()
}

#[test]
fn verify_catalog_reports_and_refuses_rollback_with_seen_state() {
    let (secret, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let pinned = b64::encode(public.key.as_bytes());
    let id = secret.id().to_string();
    let new = catalog(&id, NOW + 2);
    let new_sig = sign_catalog(&secret, &new).unwrap();
    let now = NOW as f64;
    let v = json(&verify_catalog_with(&new, &new_sig, &pinned, now, None));
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["registry_id"], id);
    assert_eq!(v["profile"], "community");
    assert_eq!(v["expired"], false);
    assert_eq!(v["installable"], true);
    assert!(codes(&v).is_empty());
    let seen = v["seen"].to_string();
    assert_eq!(v["seen"]["serial"], NOW + 2);

    let old = catalog(&id, NOW + 1);
    let old_sig = sign_catalog(&secret, &old).unwrap();
    let v = json(&verify_catalog_with(
        &old,
        &old_sig,
        &pinned,
        now,
        Some(seen.clone()),
    ));
    assert_eq!(codes(&v), ["E-CATALOG-SERIAL"]);
    assert_eq!(v["ok"], false);

    let mut tampered = new.clone();
    tampered[0] = b' ';
    let v = json(&verify_catalog_with(
        &tampered,
        &new_sig,
        &pinned,
        now,
        Some(seen),
    ));
    assert_eq!(codes(&v), ["E-CATALOG-SIGNATURE"]);

    let v = json(&verify_catalog_with(&new, &new_sig, "nope", now, None));
    assert_eq!(codes(&v), ["E-KEY-FILE"]);
    let v = json(&verify_catalog_with(
        &new,
        &new_sig,
        &pinned,
        f64::NAN,
        None,
    ));
    assert_eq!(codes(&v), ["E-CATALOG-FUTURE"]);
    let v = json(&verify_catalog_with(
        &new,
        &new_sig,
        &pinned,
        now,
        Some("{".into()),
    ));
    assert_eq!(codes(&v), ["E-CATALOG-SERIAL"]);
    let late = (NOW + 31 * DAY) as f64;
    let v = json(&verify_catalog_with(&new, &new_sig, &pinned, late, None));
    assert_eq!(
        (v["ok"].clone(), v["expired"].clone()),
        (true.into(), true.into())
    );
    assert_eq!(v["installable"], false);
    assert_eq!(codes(&v), ["E-CATALOG-EXPIRED"]);
    // Natively there is no browser clock: the three-argument form says so.
    let v = json(&verify_catalog(&new, &new_sig, &pinned));
    assert_eq!(codes(&v), ["E-CATALOG-FUTURE"]);
}

#[test]
fn history_and_limits_exports_answer_in_json() {
    let (secret, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let pinned = b64::encode(public.key.as_bytes());
    let cat = catalog(&secret.id().to_string(), NOW + 2);
    let sig = sign_catalog(&secret, &cat).unwrap();
    let v = json(&verify_history(
        &cat,
        &sig,
        &pinned,
        NOW as f64,
        "io.github.a.b",
        b"{}",
    ));
    assert_eq!(
        (v["ok"].clone(), codes(&v)),
        (false.into(), vec!["E-CATALOG-INVALID".to_owned()])
    );
    let v = json(&verify_history(
        &cat,
        &sig,
        &pinned,
        f64::NAN,
        "io.github.a.b",
        b"{}",
    ));
    assert_eq!(codes(&v), ["E-CATALOG-FUTURE"]);
    // A registry whose policy caps packages below this file's size refuses it.
    let (key, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let signed = sign_package(&unsigned(), &key, 7).unwrap();
    let v = json(&inspect_package_with(&signed.bytes, 16.0, None));
    assert_eq!(
        (v["valid"].clone(), codes(&v)),
        (false.into(), vec!["E-LIMIT".to_owned()])
    );
    let v = json(&inspect_package_with(&signed.bytes, 1e9, Some(1e9)));
    assert_eq!(v["valid"], true, "{v}");
    assert_eq!(
        codes(&json(&inspect_package_with(&signed.bytes, -1.0, None))),
        ["E-LIMIT"]
    );
}
