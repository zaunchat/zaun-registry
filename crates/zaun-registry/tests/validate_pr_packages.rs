//! PR mode: new release rows (artifact URL, repository id, revoked keys), domain namespace
//! proofs (SEC-10) and the official catalog (SEC-11).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, ASSETS, AUTHOR, BOT, Files, REPO_ID, error_codes, event, github, key_id,
    official_registry_toml, package, package_for, publisher_toml, row, serving, upload_url,
    validate,
};
use zaun_registry::build::{BuildInput, FetchSource, build};
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::signing::{VerifiedCatalog, sign_catalog, verify_catalog};
use zaun_registry::spec::{HttpsUrl, RegistryKey};
use zaun_registry::validate::{MAINTAINER_OVERRIDE, MockGitHub};

const ROWS: &str = "bots/io.github.example.ping/releases.toml";

/// Base with 1.0.0; head adds 1.1.0 (both key A unless `signer`), with `edit` on the row.
fn update(base: Files, signer: &str, edit: impl Fn(String) -> String) -> (Files, Files, MockFetch) {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", signer, ""),
    );
    let base = base.bot(&row("1.0.0", &v1));
    let head = base.clone().with(
        ROWS,
        &format!("{}{}", row("1.0.0", &v1), edit(row("1.1.0", &v2))),
    );
    (
        base,
        head,
        serving(&[(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2)]),
    )
}

fn codes(base: &Files, head: &Files, gh: &MockGitHub, fetch: &MockFetch) -> Vec<&'static str> {
    error_codes(&validate(base, head, &event(AUTHOR, &[]), gh, fetch, None))
}

#[test]
fn a_url_outside_the_source_repo_is_refused_before_any_fetch() {
    let (base, head, fetch) = update(Files::base("private", None), "publisher-a", |r| {
        r.replace("github.com/example/zaun-ping/", "github.com/mallory/evil/")
    });
    assert_eq!(codes(&base, &head, &github(), &fetch), ["E-ARTIFACT-URL"]);
    assert!(
        !fetch.requests().iter().any(|u| u.contains("mallory")),
        "{:?}",
        fetch.requests()
    );
}

#[test]
fn the_repository_id_must_match_github_and_the_previous_release() {
    let (base, head, fetch) = update(Files::base("private", None), "publisher-a", |r| r);
    let moved = github().repo("example", "zaun-ping", REPO_ID + 1);
    assert_eq!(codes(&base, &head, &moved, &fetch), ["E-SOURCE-REPO"]);
    let (base, head, fetch) = update(Files::base("private", None), "publisher-a", |r| {
        r.replace(
            &format!("repo_id = {REPO_ID}"),
            &format!("repo_id = {}", REPO_ID + 1),
        )
    });
    let gh = github().repo("example", "zaun-ping", REPO_ID + 1);
    assert_eq!(codes(&base, &head, &gh, &fetch), ["E-SOURCE-REPO"]);
    let over = validate(
        &base,
        &head,
        &event(AUTHOR, &[(MAINTAINER_OVERRIDE, ADMIN)]),
        &gh,
        &fetch,
        None,
    );
    assert!(over.passed(), "{:?}", over.diagnostics);
}

#[test]
fn revoked_keys_never_sign() {
    let revoked = Files::base("private", None).with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "revoked")]),
    );
    let (base, head, fetch) = update(revoked, "publisher-a", |r| r);
    assert!(codes(&base, &head, &github(), &fetch).contains(&"E-KEY-REVOKED"));
    let advisory = format!(
        "id = \"ZBA-2026-0009\"\npublished = \"2026-12-03\"\nseverity = \"high\"\nsummary = \"Key leaked.\"\nrevoked_keys = [\"{}\"]\n",
        key_id("publisher-a")
    );
    let (base, head, fetch) = update(
        Files::base("private", None).with("advisories/ZBA-2026-0009.toml", &advisory),
        "publisher-a",
        |r| r,
    );
    assert_eq!(codes(&base, &head, &github(), &fetch), ["E-KEY-REVOKED"]);
}

const PROOF: &str = "https://example.org/.well-known/zaun-publisher.txt";

fn domain(proof: Option<MockReply>, labels: &[(&str, u64)]) -> (Vec<&'static str>, Vec<String>) {
    let text = publisher_toml(&[("publisher-a", "active")])
        .replace("io.github.example\"\ngithub_id = 1000001", "org.example\"");
    let base = Files::base("private", None).with("publishers/example.toml", &text);
    let pkg = package_for("org.example.ping", "1.0.0", "publisher-a");
    let dir = "bots/org.example.ping";
    let head = base
        .clone()
        .with(&format!("{dir}/listing.toml"), support::registry::LISTING)
        .with(&format!("{dir}/README.md"), "# Ping\n")
        .with(&format!("{dir}/releases.toml"), &row("1.0.0", &pkg));
    let mut fetch = serving(&[(upload_url("1.0.0"), pkg)]);
    if let Some(reply) = proof {
        fetch = fetch.reply(PROOF, reply);
    }
    let report = validate(
        &base,
        &head,
        &event(AUTHOR, labels),
        &github(),
        &fetch,
        None,
    );
    (error_codes(&report), fetch.requests())
}

#[test]
fn a_domain_namespace_needs_a_proof_listing_the_signing_key() {
    let listing =
        |name: &str| MockReply::Body(format!("# keys\n\n  {}  \n", key_id(name)).into_bytes());
    assert_eq!(
        domain(Some(listing("publisher-a")), &[]).0,
        Vec::<&str>::new()
    );
    let (found, requests) = domain(Some(listing("publisher-b")), &[]);
    assert_eq!(found, ["E-NAMESPACE-PROOF"]);
    assert!(requests.contains(&PROOF.to_owned()));
    let redirect = MockReply::Redirect("https://evil.example.net/proof.txt".to_owned());
    assert_eq!(domain(Some(redirect), &[]).0, ["E-NAMESPACE-PROOF"]);
    assert_eq!(
        domain(Some(MockReply::Body(vec![b'#'; 5000])), &[]).0,
        ["E-NAMESPACE-PROOF"]
    );
    assert_eq!(domain(None, &[]).0, ["E-NAMESPACE-PROOF"]);
    assert_eq!(
        domain(None, &[(MAINTAINER_OVERRIDE, ADMIN)]).0,
        Vec::<&str>::new()
    );
}

/// The official registry's catalog listing io.github.example.ping, verified.
fn official_catalog() -> VerifiedCatalog {
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("official", Some(&row("1.0.0", &v1)))
        .with("registry.toml", &official_registry_toml());
    let loaded = files.load();
    let fetch = serving(&[(support::registry::asset_url("1.0.0"), v1)]);
    let policy = loaded.state.registry.clone().unwrap().policy;
    let source = FetchSource::new(&fetch, &policy);
    let base: HttpsUrl = ASSETS.parse().unwrap();
    let input = BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &base,
        now: support::registry::NOW,
        previous: None,
        fetch: None,
    };
    let out = build(&input).unwrap();
    let key = support::zbot::key("official");
    let sig = sign_catalog(
        &support::registry::registry_file("official"),
        &out.catalog_json,
    )
    .unwrap();
    verify_catalog(
        &RegistryKey(key.public_key()),
        &out.catalog_json,
        &sig,
        support::registry::NOW,
        None,
    )
    .unwrap()
}

#[test]
fn a_community_registry_refuses_official_app_ids() {
    let official = official_catalog();
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("community", None);
    let head = base.clone().bot(&row("1.0.0", &v1));
    let fetch = serving(&[(upload_url("1.0.0"), v1.clone())]);
    let report = validate(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &fetch,
        Some(&official),
    );
    assert_eq!(
        error_codes(&report),
        ["E-OFFICIAL-CONFLICT"],
        "{:?}",
        report.diagnostics
    );
    let edit = Files::base("community", None).with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "retired")]),
    );
    let report = validate(
        &base,
        &edit,
        &event(AUTHOR, &[]),
        &github(),
        &MockFetch::new(),
        Some(&official),
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
    assert!(head.0.contains_key(&format!("{BOT}/listing.toml")));
}
