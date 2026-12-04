//! Regressions from the Phase 2 security re-review: a publisher file that does not parse
//! on base must not let anyone else take its keys or namespaces, and only a registry
//! maintainer repairs such a file.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, Files, STRANGER, error_codes, event, github, key_id, package, publisher_toml, row,
    serving, upload_url, validate,
};
use zaun_registry::validate::MAINTAINER_OVERRIDE;

const MALLORY: &str = "publishers/mallory.toml";
const EXAMPLE: &str = "publishers/example.toml";

/// mallory's publisher file with the given keys and an extra claim text.
fn mallory(keys: &[(&str, &str)], extra_claim: &str) -> String {
    publisher_toml(keys)
        .replace("name = \"Example\"", "name = \"Mallory\"")
        .replace("login = \"example\"", "login = \"mallory\"")
        .replace("io.github.example", "io.github.mallory")
        .replace("github_id = 1000001", "github_id = 2000002")
        .replace("\n[[keys]]", &format!("{extra_claim}\n[[keys]]"))
}

/// example (key A, which signed ping 1.0.0) and mallory (key B).
fn healthy() -> (Files, Vec<u8>) {
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1)))
        .with(MALLORY, &mallory(&[("publisher-b", "active")], ""));
    (files, v1)
}

#[test]
fn a_broken_publisher_file_on_base_does_not_free_its_keys() {
    let (base, v1) = healthy();
    let broken = base.clone().with(
        EXAMPLE,
        &format!(
            "{}bogus = 1\n",
            publisher_toml(&[("publisher-a", "active")])
        ),
    );
    let copies = mallory(&[("publisher-b", "active"), ("publisher-a", "active")], "");
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    // On a healthy base the copied key id is a duplicate of example's proven key.
    let head = base.clone().with(MALLORY, &copies);
    let report = validate(&base, &head, &event(STRANGER, &[]), &github(), &fetch, None);
    assert!(
        error_codes(&report).contains(&"E-KEY-DUPLICATE"),
        "{:?}",
        report.diagnostics
    );
    // With example's file broken, the same change is refused instead of passing.
    let head = broken.clone().with(MALLORY, &copies);
    let report = validate(
        &broken,
        &head,
        &event(STRANGER, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(
        error_codes(&report).contains(&"E-PARSE"),
        "{:?}",
        report.diagnostics
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.message.contains("does not parse on the base branch")),
        "{:?}",
        report.diagnostics
    );
    // Nor does the key count as mallory's proven key while example's file is broken.
    let state = head.load().state;
    assert!(
        !state
            .proven_keys("mallory")
            .contains(&key_id("publisher-a"))
    );
    // A new namespace claim waits for the repair too.
    let claim = "\n[[namespaces]]\nname = \"org.victim\"\n";
    let head = broken
        .clone()
        .with(MALLORY, &mallory(&[("publisher-b", "active")], claim));
    let report = validate(
        &broken,
        &head,
        &event(STRANGER, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(
        error_codes(&report).contains(&"E-PARSE"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn only_a_registry_maintainer_repairs_an_unreadable_publisher_file() {
    let (base, v1) = healthy();
    let broken = base.clone().with(EXAMPLE, "name = [");
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    // The override label alone does not let another account rewrite the file.
    let over = [(MAINTAINER_OVERRIDE, ADMIN)];
    let report = validate(
        &broken,
        &base,
        &event(STRANGER, &over),
        &github(),
        &fetch,
        None,
    );
    assert!(
        error_codes(&report).contains(&"E-PARSE"),
        "{:?}",
        report.diagnostics
    );
    // A registry maintainer opens the repair; a second maintainer approves and labels it.
    let reviewed = [(MAINTAINER_OVERRIDE, support::registry::REVIEWER)];
    let report = validate(
        &broken,
        &base,
        &event(ADMIN, &reviewed),
        &github(),
        &fetch,
        None,
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
    // Regression (self-approval): the author's own label never counts.
    let report = validate(
        &broken,
        &base,
        &event(ADMIN, &over),
        &github(),
        &fetch,
        None,
    );
    assert!(
        error_codes(&report).contains(&"E-LABEL-ACTOR"),
        "{:?}",
        report.diagnostics
    );
}
