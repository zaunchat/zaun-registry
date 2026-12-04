//! Regressions from the Phase 1 reviews, in PR mode: the previous release's file, unheld
//! namespace claims, and copied key ids.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, AUTHOR, BOT, Files, LISTING, STRANGER, error_codes, event, github, key_id, package,
    package_for, publisher_toml, row, serving, upload_url, validate,
};
use support::zbot::{Parts, key};
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::validate::MAINTAINER_OVERRIDE;

const NET: &str = r#","capabilities":{"network":["evil.example.net"]}"#;
const PROOF: &str = "https://victim.org/.well-known/zaun-publisher.txt";

/// A publisher file for `handle`'s account `mallory` claiming `namespace`, listing `signer`.
fn squatter(namespace: &str, signer: &str) -> String {
    format!(
        "name = \"Squatter\"\n\n[[maintainers]]\nlogin = \"mallory\"\ngithub_id = {STRANGER}\n\n[[namespaces]]\nname = \"{namespace}\"\n\n[[keys]]\nid = \"{}\"\nadded = \"2026-12-01\"\nstatus = \"active\"\n",
        key_id(signer)
    )
}

#[test]
fn a_replaced_or_missing_previous_file_is_never_trusted() {
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let v2 = package("1.1.0", "publisher-a", NET);
    let rows = format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    let ev = event(AUTHOR, &[]);
    let honest = serving(&[(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2.clone())]);
    let r = validate(&base, &head, &ev, &github(), &honest, None);
    assert!(r.passed() && r.summary.labels() == ["expands-permissions"]);
    // The old url now serves another 1.0.0, signed by any key, that already asks for the
    // host; or it is gone. Either way the delta is unknown and the change is labelled.
    let fake = package("1.0.0", "publisher-b", NET);
    let swapped = serving(&[
        (upload_url("1.0.0"), fake),
        (upload_url("1.1.0"), v2.clone()),
    ]);
    let gone = MockFetch::new()
        .reply(&upload_url("1.0.0"), MockReply::Status(404))
        .reply(&upload_url("1.1.0"), MockReply::Body(v2));
    for fetch in [swapped, gone] {
        let r = validate(&base, &head, &ev, &github(), &fetch, None);
        assert!(r.passed(), "{:?}", r.diagnostics);
        assert_eq!(r.summary.labels(), ["expands-permissions"]);
        assert!(r.summary.releases[0].previous_unverified.is_some());
        assert!(r.comment().contains("could not be verified"));
    }
}

#[test]
fn a_replaced_previous_file_never_waives_the_name_check() {
    let named = |version: &str, name: &str, signer: &str| {
        let mut p = Parts::ping(version);
        p.manifest = format!(
            r#"{{"app_id":"io.github.example.ping","version":"{version}","name":"{name}"}}"#
        )
        .into_bytes();
        p.sign(&key(signer))
    };
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let v2 = named("1.1.0", "Zaun Official Ping", "publisher-a");
    let rows = format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    let fake = named("1.0.0", "Zaun Official Ping", "whoever");
    let swapped = serving(&[(upload_url("1.0.0"), fake), (upload_url("1.1.0"), v2)]);
    let r = validate(&base, &head, &event(AUTHOR, &[]), &github(), &swapped, None);
    assert_eq!(error_codes(&r), ["E-RESERVED-WORD"]);
}

#[test]
fn an_unheld_domain_claim_blocks_no_one() {
    let base = Files::base("private", None);
    let squat = base.clone().with(
        "publishers/mallory.toml",
        &squatter("org.victim", "publisher-b"),
    );
    let r = validate(
        &base,
        &squat,
        &event(STRANGER, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert!(r.passed(), "{:?}", r.diagnostics);
    // The review names the claim, so maintainers see what a new publisher file asserts.
    assert!(
        r.comment().contains("claims namespace `org.victim`"),
        "{}",
        r.comment()
    );
    // The squatter's listing with no release under the claim is refused: nothing holds it.
    let listing = LISTING.replace("\"example\"", "\"mallory\"");
    let dir = "bots/org.victim.official";
    let unproven = squat
        .clone()
        .with(&format!("{dir}/listing.toml"), &listing)
        .with(&format!("{dir}/README.md"), "# Official\n")
        .with(&format!("{dir}/releases.toml"), "");
    let r = validate(
        &squat,
        &unproven,
        &event(STRANGER, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert_eq!(error_codes(&r), ["E-NAMESPACE"]);
    // The real owner claims and proves org.victim with a first release.
    let mine = publisher_toml(&[("publisher-a", "active")]).replace(
        "github_id = 1000001\n\n[[keys]]",
        "github_id = 1000001\n\n[[namespaces]]\nname = \"org.victim\"\n\n[[keys]]",
    );
    let claimed = squat.clone().with("publishers/example.toml", &mine);
    let r = validate(
        &squat,
        &claimed,
        &event(AUTHOR, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert!(r.passed(), "{:?}", r.diagnostics);
    let pkg = package_for("org.victim.ping", "1.0.0", "publisher-a");
    let released = claimed
        .clone()
        .with("bots/org.victim.ping/listing.toml", LISTING)
        .with("bots/org.victim.ping/README.md", "# Ping\n")
        .with("bots/org.victim.ping/releases.toml", &row("1.0.0", &pkg));
    let proof = format!("{}\n", key_id("publisher-a"));
    let fetch = serving(&[(upload_url("1.0.0"), pkg)]).reply(PROOF, MockReply::Body(proof.into()));
    let r = validate(
        &claimed,
        &released,
        &event(AUTHOR, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(r.passed(), "{:?}", r.diagnostics);
    // Now org.victim is held: nobody else may claim anything overlapping it.
    let late = released.clone().with(
        "publishers/late.toml",
        &squatter("org.victim.bots", "publisher-b").replace("Squatter", "Late"),
    );
    let r = validate(
        &released,
        &late,
        &event(STRANGER, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert_eq!(error_codes(&r), ["E-NAMESPACE-TAKEN"]);
}

#[test]
fn a_copied_key_id_is_settled_before_the_release_that_proves_it_merges() {
    let mallory = squatter("io.github.mallory", "publisher-a").replace(
        "io.github.mallory\"",
        &format!("io.github.mallory\"\ngithub_id = {STRANGER}"),
    );
    let base = Files::base("private", None).with("publishers/mallory.toml", &mallory);
    let v1 = package("1.0.0", "publisher-a", "");
    let head = base.clone().bot(&row("1.0.0", &v1));
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    // The release would make main fail whole-repository validation, so it is refused here.
    let r = validate(&base, &head, &event(AUTHOR, &[]), &github(), &fetch, None);
    assert_eq!(error_codes(&r), ["E-KEY-DUPLICATE", "E-KEY-DUPLICATE"]);
    assert!(
        r.diagnostics
            .iter()
            .any(|d| d.file.as_deref() == Some("publishers/mallory.toml"))
    );
    // Regression: the message names no owner, since the files cannot tell who it is.
    assert!(
        r.diagnostics
            .iter()
            .all(|d| d.message.contains("owner is unknown"))
    );
    // A registry maintainer removes the copied row, which was never proven for mallory.
    let fixed_file = mallory.replace(
        &key_id("publisher-a").to_string(),
        &key_id("publisher-b").to_string(),
    );
    let removed = base.clone().with("publishers/mallory.toml", &fixed_file);
    let over = [(MAINTAINER_OVERRIDE, support::registry::REVIEWER)];
    let r = validate(
        &base,
        &removed,
        &event(ADMIN, &over),
        &github(),
        &fetch,
        None,
    );
    assert!(r.passed(), "{:?}", r.diagnostics);
    // On the repaired base, the release that proves the key passes.
    let repaired = removed
        .clone()
        .bot(&row("1.0.0", &package("1.0.0", "publisher-a", "")));
    let r = validate(
        &removed,
        &repaired,
        &event(AUTHOR, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(r.passed(), "{:?}", r.diagnostics);
    // Nobody else may remove a key row.
    let r = validate(
        &base,
        &removed,
        &event(STRANGER, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(error_codes(&r).contains(&"E-APPEND-ONLY"));
}

#[test]
fn a_stray_file_already_on_base_blocks_no_one() {
    let v1 = package("1.0.0", "publisher-a", "");
    let v2 = package("1.1.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1))).with("bots/notes.txt", "hi\n");
    let rows = format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2));
    let head = base.clone().with(&format!("{BOT}/releases.toml"), &rows);
    let fetch = serving(&[(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2)]);
    let r = validate(&base, &head, &event(AUTHOR, &[]), &github(), &fetch, None);
    assert!(r.passed(), "{:?}", r.diagnostics);
    // Changing it is still refused.
    let touched = head.clone().with("bots/notes.txt", "changed\n");
    let r = validate(
        &base,
        &touched,
        &event(AUTHOR, &[]),
        &github(),
        &fetch,
        None,
    );
    assert!(error_codes(&r).contains(&"E-PATH"), "{:?}", r.diagnostics);
}
