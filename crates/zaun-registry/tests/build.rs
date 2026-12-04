//! Catalog and history build: determinism, signing, serials, append-only history (SEC-17),
//! re-hosted package checks (SEC-4), yanks, revocations, delisting and trust signals.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ASSETS, BOT, Files, NOW, asset_url, key_id, package, publisher_toml, registry_key, row, serving,
};
use zaun_registry::build::{
    BuildInput, BuildOutput, FetchSource, Published, build, next_serial, trust_signals,
};
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::signing::{sign_catalog, verify_catalog};
use zaun_registry::spec::{Freshness, History, HttpsUrl, Origin, RegistryKey, read};
use zaun_registry::{Diagnostic, Severity};

const NET: &str = r#","capabilities":{"network":["api.example.org"]}"#;

struct Setup {
    files: Files,
    fetch: MockFetch,
}

fn setup() -> Setup {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", NET),
    );
    let rows = format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2));
    Setup {
        files: Files::base("community", Some(&rows)),
        fetch: serving(&[(asset_url("1.0.0"), v1), (asset_url("1.1.0"), v2)]),
    }
}

fn run(
    files: &Files,
    fetch: &MockFetch,
    previous: Option<&Published>,
) -> Result<BuildOutput, Vec<Diagnostic>> {
    let loaded = files.load();
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let policy = loaded.state.registry.as_ref().unwrap().policy.clone();
    let source = FetchSource::new(fetch, &policy);
    let base: HttpsUrl = ASSETS.parse().unwrap();
    build(&BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &base,
        now: NOW,
        previous,
        fetch: None,
    })
}

fn published(out: &BuildOutput) -> Published {
    let histories = out.histories.iter().map(|(path, bytes)| {
        let h: History = read(path, bytes).unwrap();
        (h.app_id.to_string(), h)
    });
    Published {
        catalog: out.catalog.clone(),
        histories: histories.collect(),
    }
}

fn errors(d: &[Diagnostic]) -> Vec<&'static str> {
    d.iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.as_str())
        .collect()
}

/// Releases left out because they were never published (warnings).
fn left_out(d: &[Diagnostic]) -> Vec<&'static str> {
    d.iter()
        .filter(|d| d.severity == Severity::Warning && d.message.starts_with("left out"))
        .map(|d| d.code.as_str())
        .collect()
}

#[test]
fn builds_the_same_bytes_twice_and_signs_them() {
    let s = setup();
    let (a, b) = (
        run(&s.files, &s.fetch, None).unwrap(),
        run(&s.files, &s.fetch, None).unwrap(),
    );
    assert_eq!(a.catalog_json, b.catalog_json);
    assert_eq!(a.histories, b.histories);
    assert_eq!(errors(&a.diagnostics), Vec::<&str>::new());
    let bot = &a.catalog.bots[0];
    let stable = bot.latest.stable.as_ref().unwrap();
    assert_eq!(stable.version.as_str(), "1.1.0");
    assert_eq!(stable.url.as_str(), asset_url("1.1.0"));
    assert_eq!(
        stable.delta.as_ref().unwrap().network_added,
        ["api.example.org"]
    );
    assert_eq!(bot.history.releases, 2);
    assert!(a.files.contains_key(&format!("{BOT}/README.md")));
    assert_eq!(
        (a.catalog.serial, a.catalog.issued_at, a.catalog.expires),
        (NOW, NOW, NOW + 30 * 86_400)
    );
    let sig = sign_catalog(
        &support::registry::registry_file("registry"),
        &a.catalog_json,
    )
    .unwrap();
    let pinned = RegistryKey(registry_key().public_key());
    let verified = verify_catalog(&pinned, &a.catalog_json, &sig, NOW, None).unwrap();
    assert_eq!(verified.freshness, Freshness::Current);
    let signals = trust_signals(Origin::Community, &verified.catalog, bot, stable, false);
    assert!(
        signals.namespace_verified && signals.publisher_signature && signals.community_reviewed()
    );
    assert!(!signals.official() && !signals.build_provenance);
}

#[test]
fn the_serial_rule() {
    assert_eq!(next_serial(None, NOW).unwrap(), NOW);
    assert_eq!(next_serial(Some(NOW - 100), NOW).unwrap(), NOW);
    assert_eq!(next_serial(Some(NOW + 10), NOW).unwrap(), NOW + 11);
    assert_eq!(
        next_serial(Some(NOW + 86_400), NOW)
            .unwrap_err()
            .code
            .as_str(),
        "E-CATALOG-FUTURE"
    );
    let s = setup();
    let first = run(&s.files, &s.fetch, None).unwrap();
    let mut prev = published(&first);
    prev.catalog.serial = NOW + 5;
    assert_eq!(
        run(&s.files, &s.fetch, Some(&prev)).unwrap().catalog.serial,
        NOW + 6
    );
}

#[test]
fn published_rows_never_disappear_but_may_be_yanked() {
    let s = setup();
    let prev = published(&run(&s.files, &s.fetch, None).unwrap());
    let path = format!("{BOT}/releases.toml");
    let v1 = row("1.0.0", &package("1.0.0", "publisher-a", ""));
    let v2 = row("1.1.0", &package("1.1.0", "publisher-a", NET));
    let dropped = s.files.clone().with(&path, &v2);
    assert_eq!(
        errors(&run(&dropped, &s.fetch, Some(&prev)).unwrap_err()),
        ["E-APPEND-ONLY"]
    );
    let yanked = s
        .files
        .clone()
        .with(&path, &format!("{v1}{v2}yanked = \"Leaks tokens.\"\n"));
    let out = run(&yanked, &s.fetch, Some(&prev)).unwrap();
    assert_eq!(
        out.catalog.bots[0]
            .latest
            .stable
            .as_ref()
            .unwrap()
            .version
            .as_str(),
        "1.0.0"
    );
    assert_eq!(out.catalog.bots[0].history.releases, 2);
}

#[test]
fn a_rehosted_file_that_differs_is_left_out() {
    let s = setup();
    let swapped = s.fetch.reply(
        &asset_url("1.1.0"),
        MockReply::Body(package("1.1.0", "publisher-a", "")),
    );
    let out = run(&s.files, &swapped, None).unwrap();
    assert_eq!(errors(&out.diagnostics), Vec::<&str>::new());
    let found = left_out(&out.diagnostics);
    assert!(
        !found.is_empty() && found.iter().all(|c| *c == "E-DIGEST"),
        "{found:?}"
    );
    // The row is named once in the typed list, however many findings it had.
    let tags: Vec<_> = out.left_out.iter().map(|l| l.tag()).collect();
    assert_eq!(tags, ["io.github.example.ping@1.1.0"]);
    assert_eq!(
        out.catalog.bots[0]
            .latest
            .stable
            .as_ref()
            .unwrap()
            .version
            .as_str(),
        "1.0.0"
    );
}

#[test]
fn revoked_keys_and_delisting() {
    let s = setup();
    let revoked = s.files.clone().with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "revoked")]),
    );
    // Published releases stay, as if yanked; unpublished ones are never published.
    let prev = published(&run(&s.files, &s.fetch, None).unwrap());
    let out = run(&revoked, &s.fetch, Some(&prev)).unwrap();
    assert_eq!(out.catalog.revoked_keys[0].id, key_id("publisher-a"));
    assert!(out.catalog.bots[0].latest.stable.is_none());
    assert!(
        out.left_out.is_empty(),
        "published releases are never left out"
    );
    let out = run(&revoked, &s.fetch, None).unwrap();
    assert_eq!(
        left_out(&out.diagnostics),
        ["E-KEY-UNKNOWN", "E-KEY-UNKNOWN"]
    );
    assert_eq!(out.left_out.len(), 2);
    assert!(out.catalog.bots.is_empty());
    let advisory = "id = \"ZBA-2026-0002\"\npublished = \"2026-12-03\"\nseverity = \"critical\"\nsummary = \"Malicious.\"\n\n[[affected]]\napp_id = \"io.github.example.ping\"\ndelisted = true\n";
    let delisted = s
        .files
        .clone()
        .with("advisories/ZBA-2026-0002.toml", advisory);
    let out = run(&delisted, &s.fetch, None).unwrap();
    assert!(
        out.catalog.bots.is_empty()
            && out.catalog.publishers.is_empty()
            && out.histories.is_empty()
    );
    assert_eq!(out.catalog.advisories.len(), 1);
}

#[test]
fn unsigned_packages_never_reach_the_catalog() {
    let s = setup();
    let unsigned = support::zbot::Parts::ping("1.0.0").unsigned();
    let fetch = s
        .fetch
        .reply(&asset_url("1.0.0"), MockReply::Body(unsigned));
    let out = run(&s.files, &fetch, None).unwrap();
    assert!(
        left_out(&out.diagnostics).contains(&"E-UNSIGNED"),
        "{:?}",
        out.diagnostics
    );
    assert_eq!(out.catalog.bots[0].history.releases, 1);
}

#[test]
fn canonical_json_sorts_keys_at_every_level() {
    let value: serde_json::Value =
        serde_json::from_str(r#"{"b":1,"a":{"z":[{"y":1,"x":2}],"c":3}}"#).unwrap();
    let bytes = zaun_registry::build::canonical_json(&value).unwrap();
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        r#"{"a":{"c":3,"z":[{"x":2,"y":1}]},"b":1}"#
    );
}

#[test]
fn a_published_release_keeps_its_url() {
    let s = setup();
    let first = run(&s.files, &s.fetch, None).unwrap();
    let previous = published(&first);
    let loaded = s.files.load();
    let policy = loaded.state.registry.as_ref().unwrap().policy.clone();
    let source = FetchSource::new(&s.fetch, &policy);
    let moved: HttpsUrl = ASSETS
        .replacen("/releases/", "-moved/releases/", 1)
        .parse()
        .unwrap();
    let found = build(&BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &moved,
        now: NOW + 60,
        previous: Some(&previous),
        fetch: None,
    })
    .unwrap_err();
    assert_eq!(
        errors(&found),
        ["E-APPEND-ONLY", "E-APPEND-ONLY"],
        "{found:?}"
    );
    assert!(found[0].message.contains("would move it to"), "{found:?}");
    let base = ASSETS.trim_end_matches('/');
    assert!(
        found[0].hint.contains(&format!("--asset-base {base}.")),
        "{found:?}"
    );
    // The same base builds again.
    let again = run(&s.files, &s.fetch, Some(&previous)).unwrap();
    assert_eq!(errors(&again.diagnostics), Vec::<&str>::new());
}
