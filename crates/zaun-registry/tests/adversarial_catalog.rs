//! End-to-end adversarial catalogs: real builds signed and verified as a client does.
//! Freshness and format attacks (SEC-19, SEC-20, SEC-36), rollback and equal-serial replays
//! with a stored serial (SEC-21), a key claiming Official (SEC-22), append-only history
//! (SEC-17), re-hosted files (SEC-4), yanks (SEC-39) and the registry key's kind (SEC-18).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use adversarial_common::{
    accepted, build_at, build_clean, errors, left_out, pinned, pr_by, published, refused, resigned,
    sign, verify, whole,
};
use support::registry::{
    AUTHOR, BOT, Files, NOW, asset_url, key_id, package, publisher_toml, row, serving, upload_url,
};
use support::zbot::key;
use zaun_registry::build::{BuildOutput, trust_signals};
use zaun_registry::fetch::MockReply;
use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::{
    FileSeenStore, SeenStore, sign_catalog, verify_catalog, verify_catalog_and_record,
};
use zaun_registry::spec::{Freshness, Origin, RegistryKey};

const DAY: u64 = 86_400;
const ROWS: &str = "bots/io.github.example.ping/releases.toml";

/// A registry with 1.0.0 and 1.1.0 of the ping bot, and the fetcher of its re-hosted copies.
fn registry() -> (Files, zaun_registry::fetch::MockFetch) {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let files = Files::base(
        "private",
        Some(&format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2))),
    );
    (
        files,
        serving(&[(asset_url("1.0.0"), v1), (asset_url("1.1.0"), v2)]),
    )
}

fn code<T: std::fmt::Debug>(r: Result<T, zaun_registry::Diagnostic>) -> &'static str {
    let d = r.unwrap_err();
    assert!(!d.hint.is_empty() && !d.message.is_empty());
    d.code.as_str()
}

#[test]
fn freshness_and_format_attacks_on_a_real_catalog() {
    let (files, fetch) = registry();
    let out = build_clean(&files, &fetch);
    let ok = verify(&out, NOW).unwrap();
    assert_eq!(ok.freshness, Freshness::Current);
    // Expired: still readable (advisories, yanks, revoked keys), never installable.
    let late = verify(&out, out.catalog.expires).unwrap();
    assert_eq!(late.freshness, Freshness::Expired);
    assert_eq!(code(late.installable()), "E-CATALOG-EXPIRED");
    let check = |edit: &dyn Fn(&mut serde_json::Value)| {
        let (bytes, sig) = resigned(&out.catalog_json, edit);
        code(verify_catalog(&pinned(), &bytes, &sig, NOW, None))
    };
    assert_eq!(
        check(&|c| c["serial"] = (NOW + 2 * DAY).into()),
        "E-CATALOG-FUTURE"
    );
    assert_eq!(
        check(&|c| c["issued_at"] = (NOW + 2 * DAY).into()),
        "E-CATALOG-FUTURE"
    );
    assert_eq!(
        check(&|c| c["expires"] = (NOW + 46 * DAY).into()),
        "E-CATALOG-LIFETIME"
    );
    assert_eq!(check(&|c| c["expires"] = NOW.into()), "E-CATALOG-LIFETIME");
    assert_eq!(check(&|c| c["spec"] = 2.into()), "E-CATALOG-SPEC");
    assert_eq!(
        check(&|c| {
            let b = c["bots"][0].clone();
            c["bots"].as_array_mut().unwrap().push(b)
        }),
        "E-CATALOG-INVALID"
    );
    assert_eq!(
        check(&|c| c["bots"][0]["latest"]["stable"]["yanked"] = "Bad.".into()),
        "E-CATALOG-INVALID"
    );
    assert_eq!(
        check(&|c| c["bots"][0]["listing"]["surprise"] = 1.into()),
        "E-PARSE"
    );
    // Nesting and size caps apply before anything is trusted.
    let deep = format!("{}{}", "[".repeat(64), "]".repeat(64));
    let mut bytes = out.catalog_json.clone();
    bytes.truncate(bytes.len() - 1);
    bytes.extend_from_slice(format!(",\"x\":{deep}}}").as_bytes());
    let sig = sign_catalog(&support::registry::registry_file("registry"), &bytes).unwrap();
    assert_eq!(
        code(verify_catalog(&pinned(), &bytes, &sig, NOW, None)),
        "E-LIMIT"
    );
    let mut huge = out.catalog_json.clone();
    huge.resize((16 << 20) + 1, b' ');
    assert_eq!(
        code(verify_catalog(&pinned(), &huge, &sign(&out), NOW, None)),
        "E-LIMIT"
    );
}

#[test]
fn a_stored_serial_refuses_rollback_and_equal_serial_replays_across_restarts() {
    let (files, fetch) = registry();
    let first = build_clean(&files, &fetch);
    let second = build_at(&files, &fetch, Some(&published(&first)), NOW + 60).unwrap();
    assert_eq!(second.catalog.serial, NOW + 60);
    let readme = files
        .clone()
        .with(&format!("{BOT}/README.md"), "# Ping, other bytes\n");
    let twin = build_at(&readme, &fetch, Some(&published(&first)), NOW + 60).unwrap();
    assert_eq!(twin.catalog.serial, second.catalog.serial);
    assert_ne!(twin.catalog_json, second.catalog_json);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("adversarial-seen");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let record = |out: &BuildOutput| {
        let mut store = FileSeenStore::new(dir.join("seen.json"));
        verify_catalog_and_record(
            &mut store,
            &pinned(),
            &out.catalog_json,
            &sign(out),
            NOW + 60,
        )
    };
    record(&first).unwrap();
    record(&second).unwrap();
    assert_eq!(code(record(&first)), "E-CATALOG-SERIAL");
    assert_eq!(code(record(&twin)), "E-CATALOG-SERIAL");
    record(&second).unwrap();
    let store = FileSeenStore::new(dir.join("seen.json"));
    assert_eq!(store.get(&pinned().id()).unwrap().unwrap().serial, NOW + 60);
}

#[test]
fn a_catalog_signed_by_another_key_is_never_official() {
    let (files, fetch) = registry();
    let out = build_clean(&files, &fetch);
    let official = RegistryKey(key("official").public_key());
    let attacker = key("attacker");
    // Claims the official registry's id and profile, signed by the attacker.
    let official_id = official.id().to_string();
    let mut forged: serde_json::Value = serde_json::from_slice(&out.catalog_json).unwrap();
    forged["registry"]["id"] = official_id.into();
    forged["registry"]["profile"] = "official".into();
    let bytes = zaun_registry::build::canonical_json(&forged).unwrap();
    let sig = sign_catalog(&support::registry::registry_file("attacker"), &bytes).unwrap();
    assert_eq!(
        code(verify_catalog(&official, &bytes, &sig, NOW, None)),
        "E-CATALOG-SIGNATURE"
    );
    // Self-consistent under the attacker's key, which a user added as a third party.
    forged["registry"]["id"] = RegistryKey(attacker.public_key()).id().to_string().into();
    let bytes = zaun_registry::build::canonical_json(&forged).unwrap();
    let sig = sign_catalog(&support::registry::registry_file("attacker"), &bytes).unwrap();
    assert_eq!(
        code(verify_catalog(&official, &bytes, &sig, NOW, None)),
        "E-CATALOG-SIGNATURE"
    );
    let theirs =
        verify_catalog(&RegistryKey(attacker.public_key()), &bytes, &sig, NOW, None).unwrap();
    let bot = &theirs.catalog.bots[0];
    let signals = trust_signals(
        Origin::ThirdParty,
        &theirs.catalog,
        bot,
        bot.latest.stable.as_ref().unwrap(),
        true,
    );
    assert!(!signals.official() && !signals.community_reviewed());
}

#[test]
fn published_history_is_append_only_on_main() {
    let (files, fetch) = registry();
    let prev = published(&build_clean(&files, &fetch));
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let dropped = files.clone().with(ROWS, &row("1.1.0", &v2));
    refused(
        &build_at(&dropped, &fetch, Some(&prev), NOW + 60).unwrap_err(),
        &["E-APPEND-ONLY"],
    );
    let edited = files.clone().with(
        ROWS,
        &format!(
            "{}changelog = \"New.\"\n{}",
            row("1.0.0", &v1),
            row("1.1.0", &v2)
        ),
    );
    refused(
        &build_at(&edited, &fetch, Some(&prev), NOW + 60).unwrap_err(),
        &["E-APPEND-ONLY"],
    );
    let yanked = files.clone().with(
        ROWS,
        &format!(
            "{}{}yanked = \"Leaks.\"\n",
            row("1.0.0", &v1),
            row("1.1.0", &v2)
        ),
    );
    let out = build_at(&yanked, &fetch, Some(&prev), NOW + 60).unwrap();
    let latest = verify(&out, NOW + 60).unwrap().catalog.bots[0]
        .latest
        .stable
        .clone()
        .unwrap();
    assert_eq!(
        latest.version.as_str(),
        "1.0.0",
        "a yanked release is never latest"
    );
}

#[test]
fn removing_a_published_bot_directory_is_refused_at_build() {
    let (files, fetch) = registry();
    let prev = published(&build_clean(&files, &fetch));
    let gone = files
        .without(&format!("{BOT}/listing.toml"))
        .without(&format!("{BOT}/README.md"))
        .without(ROWS);
    let result = build_at(&gone, &fetch, Some(&prev), NOW + 60);
    assert!(
        result.is_err(),
        "{:?}",
        result.map(|o| errors(&o.diagnostics).len())
    );
}

#[test]
fn a_rehosted_file_that_differs_from_the_merged_row_never_reaches_the_catalog() {
    // The change passes with the publisher's upload, and is merged.
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let head = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    let uploads = serving(&[
        (upload_url("1.0.0"), v1.clone()),
        (upload_url("1.1.0"), v2.clone()),
    ]);
    accepted(&pr_by(&base, &head, AUTHOR, &uploads).diagnostics);
    accepted(&whole(&head, None));
    // At build the registry's copy is another validly signed file, or a damaged one.
    let other = package(
        "1.1.0",
        "publisher-a",
        r#","capabilities":{"network":["evil.example"]}"#,
    );
    let mut flipped = v2.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    for (bytes, expect) in [(other, "E-DIGEST"), (flipped, "E-PACKAGE")] {
        let assets = serving(&[(asset_url("1.0.0"), v1.clone())])
            .reply(&asset_url("1.1.0"), MockReply::Body(bytes));
        let out = build_at(&head, &assets, None, NOW).unwrap();
        let found = left_out(&out.diagnostics);
        assert_eq!(errors(&out.diagnostics), Vec::<&str>::new());
        assert!(
            !found.is_empty() && found.iter().all(|c| *c == expect),
            "{found:?}"
        );
        let v = verify(&out, NOW).unwrap();
        assert_eq!(
            v.catalog.bots[0]
                .latest
                .stable
                .as_ref()
                .unwrap()
                .version
                .as_str(),
            "1.0.0"
        );
        assert_eq!(v.catalog.bots[0].history.releases, 1);
    }
}

#[test]
fn the_registry_key_is_never_a_publisher_key() {
    // A publisher file that lists the registry's own key fails whole-repo validation.
    let files = Files::base("private", None).with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "active")]).replace(
            &key_id("publisher-a").to_string(),
            &key_id("registry").to_string(),
        ),
    );
    assert_eq!(errors(&whole(&files, None)), ["E-KEY-DUPLICATE"]);
    // A publisher key file is refused where a registry key is expected.
    let (secret, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let armor = secret.to_armor();
    let parsed = SecretKeyFile::from_armor(&armor).unwrap();
    assert_eq!(code(parsed.expect_kind(KeyKind::Registry)), "E-KEY-FILE");
    let edited = armor.replace("Kind: publisher", "Kind: registry");
    assert_eq!(code(SecretKeyFile::from_armor(&edited)), "E-KEY-FILE");
    // The signing functions take key files and check their kind themselves.
    assert_eq!(code(sign_catalog(&secret, b"{}")), "E-KEY-FILE");
    let registry = support::registry::registry_file("registry");
    let pkg = package("1.0.0", "publisher-a", "");
    assert_eq!(
        code(zaun_registry::signing::sign_package(&pkg, &registry, 1)),
        "E-KEY-FILE"
    );
}
