//! Regressions from the Phase 2 reviews, in PR mode and the review comment: an unusable
//! baseline counts as widening, removals and changed publisher files are shown, a broken
//! base blocks domain releases, and the comment renders values that copy correctly.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    AUTHOR, Files, STRANGER, event, github, key_id, package, package_for, publisher_toml, row,
    serving, upload_url, validate,
};
use zaun_registry::spec::{KeyId, Version};
use zaun_registry::validate::{OwnershipChange, ProvenanceStatus, ReleaseReview, ReviewSummary};

const ROWS: &str = "bots/io.github.example.ping/releases.toml";
const NET: &str = r#","capabilities":{"network":["evil.example.net"]}"#;

#[test]
fn a_release_after_only_yanked_ones_is_labelled_as_widening() {
    let v1 = package("1.0.0", "publisher-a", "");
    let yanked = format!("{}yanked = \"broken\"\n", row("1.0.0", &v1));
    let base = Files::base("private", Some(&yanked));
    let v2 = package("1.1.0", "publisher-a", NET);
    let head = base
        .clone()
        .with(ROWS, &format!("{yanked}{}", row("1.1.0", &v2)));
    let fetch = serving(&[(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2)]);
    let report = validate(&base, &head, &event(AUTHOR, &[]), &github(), &fetch, None);
    assert!(report.passed(), "{:?}", report.diagnostics);
    assert!(
        report.summary.labels().contains(&"expands-permissions"),
        "{:?}",
        report.summary
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "E-YANKED")
    );
}

#[test]
fn removals_and_changed_publisher_files_are_in_the_summary() {
    let base = Files::base("private", None).with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "active")]).replace(
            "\n[[keys]]",
            "\n[[namespaces]]\nname = \"org.example\"\n\n[[keys]]",
        ),
    );
    let head = base.clone().with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "active")]),
    );
    let report = validate(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&[]),
        None,
    );
    let s = &report.summary;
    assert!(
        s.ownership.iter().any(|(h, w, v)| h == "example"
            && *w == OwnershipChange::RemovesNamespace
            && v == "org.example"),
        "{s:?}"
    );
    assert_eq!(s.publisher_files, ["publishers/example.toml"]);
    assert!(report.comment().contains("Publisher files changed"));
}

#[test]
fn a_broken_base_publisher_file_blocks_releases_under_a_domain() {
    let base = Files::base("private", None).with(
        "publishers/other.toml",
        &format!(
            "{}bogus = 1\n",
            publisher_toml(&[("publisher-b", "active")])
        ),
    );
    let v1 = package_for("org.victim.ping", "1.0.0", "publisher-a");
    let dir = "bots/org.victim.ping";
    let head = base
        .clone()
        .with(&format!("{dir}/listing.toml"), support::registry::LISTING)
        .with(&format!("{dir}/README.md"), "# Ping\n")
        .with(&format!("{dir}/releases.toml"), &row("1.0.0", &v1));
    let report = validate(
        &base,
        &head,
        &event(STRANGER, &[]),
        &github(),
        &serving(&[]),
        None,
    );
    assert!(
        report.diagnostics.iter().any(|d| d
            .message
            .contains("a release under a domain namespace is added")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn the_comment_renders_values_that_copy_correctly() {
    let key: KeyId = key_id("publisher-a");
    let summary = ReviewSummary {
        app_id: Some("io.github.example.ping".parse().unwrap()),
        publisher: Some("example".into()),
        new_bot: true,
        new_publisher: false,
        releases: vec![ReleaseReview {
            version: "1.0.0".parse::<Version>().unwrap(),
            delta: None,
            requested: vec!["send messages".into()],
            new_network_hosts: Vec::new(),
            compare: None,
            provenance: ProvenanceStatus::NotChecked,
            size: 10,
            world: "zaun:bot/bot@0.1.0".into(),
            key,
            key_changed: false,
            previous_unverified: None,
        }],
        ownership: vec![(
            "example".into(),
            OwnershipChange::ChangesKeyStatus,
            format!("{key} to retired"),
        )],
        publisher_files: vec!["publishers/example.toml".into()],
    };
    let md = summary.to_markdown(&[]);
    assert!(md.contains(&format!("`{key}` to `retired`")), "{md}");
    assert!(md.contains(&format!("Signing key `{key}`")), "{md}");
    assert!(md.contains("world `zaun:bot/bot@0.1.0`"), "{md}");
    assert!(!md.contains("\n\n\n"), "{md}");
    assert_eq!(summary.labels(), ["expands-permissions", "new-bot"]);
}
