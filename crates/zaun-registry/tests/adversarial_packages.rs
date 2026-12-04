//! End-to-end adversarial packages (SEC-1, SEC-2, SEC-3, SEC-12, versions). Every case in
//! `fixtures/adversarial/packages/` is served as a new release and must be refused, with its
//! own code, at PR validation and again at catalog build (network copy and artifact
//! directory). Key and version attacks run through PR validation, then merge and build.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use std::path::Path;

use adversarial_common::{
    accepted, build_at, build_clean, errors, left_out, pr, pr_by, published, raw_row, refused,
    verify, whole,
};
use support::registry::{
    ADMIN, AUTHOR, BOT, Files, NOW, STRANGER, asset_url, github, key_id, package, publisher_toml,
    registry_toml, row, serving, upload_url,
};
use zaun_registry::build::{BuildInput, BuildOutput, DirSource, build};
use zaun_registry::spec::HttpsUrl;
use zaun_registry::validate::KEY_TRANSITION;

const ROWS: &str = "bots/io.github.example.ping/releases.toml";

/// A private registry whose `[policy]` takes the case's limit overrides.
fn base_for(case: &toml::Table) -> Files {
    let mut text = registry_toml("private") + "\n[policy]\n";
    for key in ["max_package_bytes", "max_memory_bytes"] {
        if let Some(v) = case.get(key) {
            text.push_str(&format!("{key} = {v}\n"));
        }
    }
    Files::base("private", None).with("registry.toml", &text)
}

/// Builds `files` from packages in `dir` (the artifact-directory source).
fn build_from_dir(files: &Files, dir: &Path) -> BuildOutput {
    let loaded = files.load();
    let policy = loaded.state.registry.clone().unwrap().policy;
    let source = DirSource::new(dir, &policy);
    let base: HttpsUrl = support::registry::ASSETS.parse().unwrap();
    let input = BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &base,
        now: NOW,
        previous: None,
        fetch: None,
    };
    build(&input).unwrap()
}

/// Runs one package through PR validation and both build sources; returns the failures.
fn stages(name: &str, base: &Files, bytes: &[u8], row: &str, expect: &[&str]) -> Vec<String> {
    let mut failed = Vec::new();
    let head = base.clone().bot(row);
    let report = pr_by(
        base,
        &head,
        AUTHOR,
        &serving(&[(upload_url("1.0.0"), bytes.to_vec())]),
    );
    let mut check = |stage: &str, found: Vec<&str>, listed: usize| {
        if found != expect || listed != usize::from(expect.is_empty()) {
            failed.push(format!(
                "{name} at {stage}: {found:?}, {listed} bots listed"
            ));
        }
    };
    check(
        "validate --pr",
        errors(&report.diagnostics),
        usize::from(expect.is_empty()),
    );
    let fetch = serving(&[(asset_url("1.0.0"), bytes.to_vec())]);
    let out = build_at(&head, &fetch, None, NOW).unwrap();
    // A release that was never published is left out with a warning at build, so one
    // broken upload never freezes the registry.
    check(
        "build (fetch)",
        left_out(&out.diagnostics),
        out.catalog.bots.len(),
    );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("adversarial-dir")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("io.github.example.ping-1.0.0.zbot"), bytes).unwrap();
    let out = build_from_dir(&head, &dir);
    let found: Vec<&str> = left_out(&out.diagnostics);
    let stray = errors(&out.diagnostics);
    check("build (dir)", found, out.catalog.bots.len());
    if !stray.is_empty() {
        failed.push(format!("{name} at build (dir): errors {stray:?}"));
    }
    failed
}

#[test]
fn every_package_fixture_is_refused_at_every_stage() {
    let good = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", None);
    assert_eq!(
        stages("valid", &base, &good, &row("1.0.0", &good), &[]),
        Vec::<String>::new()
    );
    let root = support::fixtures_dir().join("adversarial/packages");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    let mut failed = Vec::new();
    for dir in &dirs {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let case: toml::Table = std::fs::read_to_string(dir.join("case.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let bytes = std::fs::read(dir.join(case["file"].as_str().unwrap())).unwrap();
        let expect = case["expect"].as_str().unwrap();
        failed.extend(stages(
            &name,
            &base_for(&case),
            &bytes,
            &raw_row("1.0.0", &bytes),
            &[expect],
        ));
    }
    assert!(dirs.len() >= 20, "{} cases", dirs.len());
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

#[test]
fn a_key_outside_the_publisher_file_never_signs() {
    let base = Files::base("private", None);
    let by_b = package("1.0.0", "publisher-b", "");
    let head = base.clone().bot(&row("1.0.0", &by_b));
    let report = pr_by(
        &base,
        &head,
        AUTHOR,
        &serving(&[(upload_url("1.0.0"), by_b)]),
    );
    refused(&report.diagnostics, &["E-KEY-UNKNOWN"]);
}

#[test]
fn a_key_added_in_the_same_change_never_signs_even_with_the_label() {
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let v2 = package("1.1.0", "publisher-b", "");
    let keys = publisher_toml(&[("publisher-a", "active"), ("publisher-b", "active")]);
    let head = base
        .clone()
        .with("publishers/example.toml", &keys)
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    let fetch = serving(&[(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2)]);
    let report = pr(
        &base,
        &head,
        AUTHOR,
        &[(KEY_TRANSITION, ADMIN)],
        &github(),
        &fetch,
        None,
    );
    refused(&report.diagnostics, &["E-KEY-UNKNOWN"]);
}

#[test]
fn a_revoked_key_never_signs_and_is_published_as_revoked() {
    let advisory = format!(
        "id = \"ZBA-2026-0010\"\npublished = \"2026-12-03\"\nseverity = \"critical\"\nsummary = \"Key stolen.\"\nrevoked_keys = [\"{}\"]\n",
        key_id("publisher-a")
    );
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1)))
        .with("advisories/ZBA-2026-0010.toml", &advisory);
    let v2 = package("1.1.0", "publisher-a", "");
    let head = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    let fetch = serving(&[(upload_url("1.0.0"), v1.clone()), (upload_url("1.1.0"), v2)]);
    refused(
        &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
        &["E-KEY-REVOKED"],
    );
    // The merged base builds: the key is listed as revoked and nothing it signed is latest.
    let assets = serving(&[(asset_url("1.0.0"), v1.clone())]);
    let clean = Files::base("private", Some(&row("1.0.0", &v1)));
    let prev = published(&build_clean(&clean, &assets));
    let out = build_at(&base, &assets, Some(&prev), NOW + 60).unwrap();
    let v = verify(&out, NOW + 60).unwrap();
    assert_eq!(v.catalog.revoked_keys[0].id, key_id("publisher-a"));
    assert!(v.catalog.bots[0].latest.stable.is_none());
    // A release it signs that was never published is never published now.
    let out = build_at(&base, &assets, None, NOW).unwrap();
    assert_eq!(left_out(&out.diagnostics), ["E-KEY-UNKNOWN"]);
    assert!(out.catalog.bots.is_empty());
}

/// Base: keys A and B, 1.0.0 by A. Head: 1.1.0 by B.
fn key_change() -> (Files, Files, Vec<(String, Vec<u8>)>) {
    let keys = publisher_toml(&[("publisher-a", "active"), ("publisher-b", "active")]);
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-b", ""),
    );
    let base =
        Files::base("private", Some(&row("1.0.0", &v1))).with("publishers/example.toml", &keys);
    let head = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    (base, head, vec![("1.0.0".into(), v1), ("1.1.0".into(), v2)])
}

#[test]
fn a_key_change_needs_a_maintainer_label_and_is_marked_in_the_catalog() {
    let (base, head, pkgs) = key_change();
    let fetch = serving(
        &pkgs
            .iter()
            .map(|(v, b)| (upload_url(v), b.clone()))
            .collect::<Vec<_>>(),
    );
    let run = |labels: &[(&str, u64)]| pr(&base, &head, AUTHOR, labels, &github(), &fetch, None);
    refused(&run(&[]).diagnostics, &["E-KEY-CHANGED"]);
    refused(
        &run(&[(KEY_TRANSITION, STRANGER)]).diagnostics,
        &["E-LABEL-ACTOR", "E-KEY-CHANGED"],
    );
    refused(
        &run(&[(KEY_TRANSITION, AUTHOR)]).diagnostics,
        &["E-LABEL-ACTOR", "E-KEY-CHANGED"],
    );
    let approved = run(&[(KEY_TRANSITION, ADMIN)]);
    accepted(&approved.diagnostics);
    // Merged: whole-repo validation passes, and the catalog marks the release.
    accepted(&whole(&head, None));
    let assets = serving(
        &pkgs
            .iter()
            .map(|(v, b)| (asset_url(v), b.clone()))
            .collect::<Vec<_>>(),
    );
    let out = build_clean(&head, &assets);
    let latest = verify(&out, NOW).unwrap().catalog.bots[0]
        .latest
        .stable
        .clone()
        .unwrap();
    assert_eq!(
        (latest.version.as_str(), latest.key_changed),
        ("1.1.0", true)
    );
    assert_eq!(latest.key, key_id("publisher-b"));
}

#[test]
fn versions_only_go_up() {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let base = Files::base("private", Some(&row("1.1.0", &v2)));
    let fetch = serving(&[
        (upload_url("1.0.0"), v1.clone()),
        (upload_url("1.1.0"), v2.clone()),
    ]);
    let lower = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.1.0", &v2), row("1.0.0", &v1)));
    refused(
        &pr_by(&base, &lower, AUTHOR, &fetch).diagnostics,
        &["E-VERSION-ORDER"],
    );
    let twice = base
        .clone()
        .with(ROWS, &format!("{0}{0}", row("1.1.0", &v2)));
    refused(
        &pr_by(&base, &twice, AUTHOR, &fetch).diagnostics,
        &["E-VERSION-ORDER"],
    );
    // A row that names another version than the package holds.
    let v3 = package("1.2.0", "publisher-a", "");
    let lying = row("1.2.0", &v3).replace("version = \"1.2.0\"", "version = \"1.3.0\"");
    let lying = lying
        .replace("v1.2.0/", "v1.3.0/")
        .replace("-1.2.0.zbot", "-1.3.0.zbot");
    let head = base
        .clone()
        .with(ROWS, &format!("{}{lying}", row("1.1.0", &v2)));
    let fetch = serving(&[(upload_url("1.1.0"), v2), (upload_url("1.3.0"), v3)]);
    refused(
        &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
        &["E-VERSION"],
    );
    assert!(base.0.contains_key(&format!("{BOT}/README.md")));
}
