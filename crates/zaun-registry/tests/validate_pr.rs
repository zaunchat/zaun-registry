//! PR mode (spec section 24): who may change what, append-only releases, package checks.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, AUTHOR, BOT, Files, STRANGER, event, github, package, publisher_toml, row, serving,
    upload_url,
};
use zaun_registry::fetch::MockFetch;
use zaun_registry::validate::{
    KEY_TRANSITION, MockGitHub, PrEvent, PrInput, PrReport, validate_pr,
};

const NET: &str = r#","capabilities":{"network":["api.example.org"]}"#;

fn run(base: &Files, head: &Files, ev: &PrEvent, gh: &MockGitHub, fetch: &MockFetch) -> PrReport {
    let base = base.load();
    assert!(base.diagnostics.is_empty(), "{:?}", base.diagnostics);
    let head = head.load();
    validate_pr(&PrInput {
        base: &base.state,
        head: &head,
        event: ev,
        github: gh,
        fetch,
        official: None,
        known: &[],
    })
}

fn codes(report: &PrReport) -> Vec<&'static str> {
    report
        .diagnostics
        .iter()
        .filter(|d| d.severity == zaun_registry::Severity::Error)
        .map(|d| d.code.as_str())
        .collect()
}

/// Base with 1.0.0 (key A), and the packages the tests serve.
fn released() -> (Files, Vec<(String, Vec<u8>)>) {
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    (base, vec![(upload_url("1.0.0"), v1)])
}

#[test]
fn new_bot_passes_and_summarises() {
    let v1 = package("1.0.0", "publisher-a", NET);
    let base = Files::base("private", None);
    let head = base.clone().bot(&row("1.0.0", &v1));
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    let report = run(&base, &head, &event(AUTHOR, &[]), &github(), &fetch);
    assert!(report.passed(), "{:?}", report.diagnostics);
    assert!(report.summary.new_bot);
    let r = &report.summary.releases[0];
    assert_eq!(r.new_network_hosts, ["api.example.org"]);
    assert!(r.compare.as_deref().unwrap().contains("/tree/"));
    assert!(report.comment().contains("io.github.example.ping"));
}

#[test]
fn update_reports_the_permission_delta() {
    let (base, mut served) = released();
    let v2 = package("1.1.0", "publisher-a", NET);
    let rows = format!("{}{}", row("1.0.0", &served[0].1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    served.push((upload_url("1.1.0"), v2));
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
    let r = &report.summary.releases[0];
    assert_eq!(r.delta.as_ref().unwrap().network_added, ["api.example.org"]);
    assert!(r.compare.as_deref().unwrap().contains("/compare/"));
    assert_eq!(report.summary.labels(), ["expands-permissions"]);
    assert!(report.comment().contains("Reaches new internet hosts"));
}

#[test]
fn a_stranger_cannot_edit_a_bot() {
    let (base, served) = released();
    let head = base
        .clone()
        .with(&format!("{BOT}/README.md"), "# Mine now\n");
    let report = run(
        &base,
        &head,
        &event(STRANGER, &[]),
        &github(),
        &serving(&served),
    );
    assert_eq!(codes(&report), ["E-OWNERSHIP"]);
}

#[test]
fn one_bot_per_change() {
    let (base, served) = released();
    let other = "bots/io.github.example.pong";
    let head = base
        .clone()
        .with(&format!("{BOT}/README.md"), "# Ping 2\n")
        .with(&format!("{other}/listing.toml"), support::registry::LISTING)
        .with(&format!("{other}/README.md"), "# Pong\n")
        .with(&format!("{other}/releases.toml"), "");
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert!(
        codes(&report).contains(&"E-PR-SHAPE"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn protected_paths_need_a_registry_maintainer() {
    let (base, served) = released();
    for path in [
        ".github/workflows/x.yml",
        "registry.toml",
        "collections/new.toml",
    ] {
        let head = base.clone().with(path, "x = 1\n");
        let report = run(
            &base,
            &head,
            &event(AUTHOR, &[]),
            &github(),
            &serving(&served),
        );
        assert!(
            codes(&report).contains(&"E-PROTECTED-PATH"),
            "{path}: {:?}",
            report.diagnostics
        );
    }
    let head = base.clone().with(".github/workflows/x.yml", "on: push\n");
    let report = run(
        &base,
        &head,
        &event(ADMIN, &[]),
        &github(),
        &serving(&served),
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
    let deleted = base.clone().without(&format!("{BOT}/README.md"));
    let report = run(
        &base,
        &deleted,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert!(codes(&report).contains(&"E-PROTECTED-PATH"));
}

#[test]
fn merged_rows_are_append_only_except_yanking() {
    let (base, served) = released();
    let path = format!("{BOT}/releases.toml");
    let edited = row("1.0.0", &served[0].1) + "changelog = \"Rewritten history.\"\n";
    let report = run(
        &base,
        &base.clone().with(&path, &edited),
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert_eq!(codes(&report), ["E-APPEND-ONLY"]);
    let yanked = row("1.0.0", &served[0].1) + "yanked = \"Crashes on start.\"\n";
    let report = run(
        &base,
        &base.clone().with(&path, &yanked),
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
}

#[test]
fn a_duplicate_version_is_a_version_order_error() {
    let (base, served) = released();
    let twice = format!("{0}{0}", row("1.0.0", &served[0].1));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &twice);
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert!(
        codes(&report).contains(&"E-VERSION-ORDER"),
        "{:?}",
        report.diagnostics
    );
}

fn key_change(labels: &[(&str, u64)]) -> PrReport {
    let (base, mut served) = released();
    let keys = publisher_toml(&[("publisher-a", "active"), ("publisher-b", "active")]);
    let base = base.with("publishers/example.toml", &keys);
    let v2 = package("1.1.0", "publisher-b", "");
    let rows = format!("{}{}", row("1.0.0", &served[0].1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    served.push((upload_url("1.1.0"), v2));
    run(
        &base,
        &head,
        &event(AUTHOR, labels),
        &github(),
        &serving(&served),
    )
}

#[test]
fn a_key_change_needs_the_label_from_a_maintainer() {
    assert_eq!(codes(&key_change(&[])), ["E-KEY-CHANGED"]);
    let by_stranger = key_change(&[(KEY_TRANSITION, STRANGER)]);
    assert_eq!(codes(&by_stranger), ["E-LABEL-ACTOR", "E-KEY-CHANGED"]);
    let approved = key_change(&[(KEY_TRANSITION, ADMIN)]);
    assert!(approved.passed(), "{:?}", approved.diagnostics);
    assert!(approved.summary.releases[0].key_changed);
}

#[test]
fn package_and_key_rules_hold_for_new_rows() {
    let (base, served) = released();
    let path = format!("{BOT}/releases.toml");
    let unsigned = support::zbot::Parts::ping("1.1.0").unsigned();
    let sha3 = zaun_registry::spec::Sha3Hex::from_bytes(
        &zaun_community_protocol::crypto::content_hash(&unsigned),
    );
    let good = row("1.1.0", &package("1.1.0", "publisher-a", ""));
    let fake = good
        .lines()
        .map(|l| match l.split_once(" = ") {
            Some(("sha3", _)) => format!("sha3 = \"{sha3}\""),
            Some(("size", _)) => format!("size = {}", unsigned.len()),
            _ => l.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let rows = format!("{}{fake}\n", row("1.0.0", &served[0].1));
    let fetch = serving(&[served[0].clone(), (upload_url("1.1.0"), unsigned)]);
    let report = run(
        &base,
        &base.clone().with(&path, &rows),
        &event(AUTHOR, &[]),
        &github(),
        &fetch,
    );
    assert_eq!(codes(&report), ["E-UNSIGNED"], "{:?}", report.diagnostics);
    // A key added in this change cannot sign it.
    let v2 = package("1.1.0", "publisher-b", "");
    let keys = publisher_toml(&[("publisher-a", "active"), ("publisher-b", "active")]);
    let rows = format!("{}{}", row("1.0.0", &served[0].1), row("1.1.0", &v2));
    let head = base
        .clone()
        .with("publishers/example.toml", &keys)
        .with(&path, &rows);
    let fetch = serving(&[served[0].clone(), (upload_url("1.1.0"), v2)]);
    let report = run(&base, &head, &event(AUTHOR, &[]), &github(), &fetch);
    assert!(
        codes(&report).contains(&"E-KEY-UNKNOWN"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn network_failures_fail_the_change() {
    let (base, served) = released();
    let head = base.clone().with(&format!("{BOT}/README.md"), "# Ping 2\n");
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github().offline(),
        &serving(&served),
    );
    assert!(!report.passed());
    let v2 = package("1.1.0", "publisher-a", "");
    let rows = format!("{}{}", row("1.0.0", &served[0].1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &serving(&served),
    );
    assert_eq!(codes(&report), ["E-FETCH"]);
}

#[test]
fn a_community_registry_needs_the_official_catalog() {
    let base = Files::base("community", None);
    let head = base.clone().with(
        "publishers/example.toml",
        &publisher_toml(&[("publisher-a", "active"), ("publisher-b", "active")]),
    );
    let report = run(
        &base,
        &head,
        &event(AUTHOR, &[]),
        &github(),
        &MockFetch::new(),
    );
    assert!(
        codes(&report).contains(&"E-FETCH"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn the_review_comment_escapes_what_the_change_wrote() {
    use zaun_registry::validate::escape_inline;
    assert_eq!(escape_inline("@org/team", 50), "`＠org/team`");
    assert_eq!(
        escape_inline("<img src=x onerror=alert(1)>", 50),
        "`<img src=x onerror=alert(1)>`"
    );
    assert_eq!(escape_inline("a`b``c", 50), "`a'b''c`");
    assert_eq!(
        escape_inline("[x](javascript:alert(1))", 50),
        "`[x](javascript:alert(1))`"
    );
    assert_eq!(escape_inline("line\nbreak\u{202e}", 50), "`line break`");
    assert_eq!(escape_inline("abcdef", 3), "`abc…`");
    assert_eq!(escape_inline("", 3), "`-`");
}
