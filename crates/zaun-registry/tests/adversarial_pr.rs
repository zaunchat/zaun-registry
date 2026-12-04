//! End-to-end adversarial pull requests: who may change what (SEC-6, SEC-8, SEC-13), whose
//! namespaces and keys (SEC-9, SEC-18), the official registry (SEC-11), repository moves
//! (SEC-40) and network failures (SEC-43). Every refusal has a passing control next to it.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use adversarial_common::{accepted, build_clean, pr, pr_by, refused};
use support::registry::{
    ADMIN, AUTHOR, BOT, Files, LISTING, NOW, REPO_ID, STRANGER, asset_url, github, key_id,
    official_registry_toml, package, package_for, publisher_toml, row, serving, upload_url,
};
use support::zbot::key;
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::signing::{VerifiedCatalog, sign_catalog, verify_catalog};
use zaun_registry::spec::RegistryKey;
use zaun_registry::validate::{Account, MAINTAINER_OVERRIDE, PrEvent, PrInput, validate_pr};

const OVER: [(&str, u64); 1] = [(MAINTAINER_OVERRIDE, ADMIN)];
const ROWS: &str = "bots/io.github.example.ping/releases.toml";

/// Base with 1.0.0 of the ping bot, and the fetcher that serves it.
fn released(profile: &str) -> (Files, MockFetch) {
    let v1 = package("1.0.0", "publisher-a", "");
    (
        Files::base(profile, Some(&row("1.0.0", &v1))),
        serving(&[(upload_url("1.0.0"), v1)]),
    )
}

#[test]
fn identity_is_the_numeric_author_id_never_the_login() {
    let (base, fetch) = released("private");
    let head = base
        .clone()
        .with(&format!("{BOT}/README.md"), "# Mine now\n");
    accepted(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics);
    refused(
        &pr_by(&base, &head, STRANGER, &fetch).diagnostics,
        &["E-OWNERSHIP"],
    );
    // The stranger's event claims the owner's login: still the stranger.
    let (b, h) = (base.load(), head.load());
    let ev = PrEvent {
        author: Account {
            github_id: STRANGER,
            login: "example".into(),
        },
        labels: Vec::new(),
        changed_files: Vec::new(),
        head_since: None,
    };
    let input = PrInput {
        base: &b.state,
        head: &h,
        event: &ev,
        github: &github(),
        fetch: &fetch,
        official: None,
        known: &[],
    };
    refused(&validate_pr(&input).diagnostics, &["E-OWNERSHIP"]);
    // An override the stranger applied to their own change counts for nothing.
    let self_labelled = pr(
        &base,
        &head,
        STRANGER,
        &[(MAINTAINER_OVERRIDE, STRANGER)],
        &github(),
        &fetch,
        None,
    );
    refused(
        &self_labelled.diagnostics,
        &["E-LABEL-ACTOR", "E-OWNERSHIP"],
    );
}

#[test]
fn the_path_allowlist_holds_for_non_maintainers() {
    let (base, fetch) = released("private");
    let other = "bots/io.github.example.pong";
    let two = base
        .clone()
        .with(&format!("{BOT}/README.md"), "# Ping 2\n")
        .with(&format!("{other}/listing.toml"), LISTING)
        .with(&format!("{other}/README.md"), "# Pong\n")
        .with(&format!("{other}/releases.toml"), "");
    refused(
        &pr_by(&base, &two, AUTHOR, &fetch).diagnostics,
        &["E-PR-SHAPE"],
    );
    let advisory = "id = \"ZBA-2026-0099\"\npublished = \"2026-12-03\"\nseverity = \"low\"\nsummary = \"Mine.\"\n\n[[affected]]\napp_id = \"io.github.example.ping\"\ndelisted = true\n";
    let registry = support::registry::registry_toml("private").replace("Test Bots", "Mallory Bots");
    for (path, text) in [
        (".github/workflows/x.yml", "on: push\n"),
        ("registry.toml", registry.as_str()),
        ("advisories/ZBA-2026-0099.toml", advisory),
    ] {
        let head = base.clone().with(path, text);
        refused(
            &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
            &["E-PROTECTED-PATH"],
        );
    }
    for path in ["notes.txt", "scripts/run.sh"] {
        let head = base.clone().with(path, "echo hi\n");
        // Refused (the exact code is a_stray_path_is_a_shape_error's subject).
        let found = adversarial_common::errors(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics);
        assert_eq!(found.len(), 1, "{path}: {found:?}");
    }
    let readme = format!("{BOT}/README.md");
    let cases: [(&str, &[&str]); 2] = [
        (&readme, &["E-PROTECTED-PATH", "E-README"]),
        // The deletion would also leave the bot without its publisher on main.
        ("publishers/example.toml", &["E-PROTECTED-PATH", "E-PARSE"]),
    ];
    for (gone, expect) in cases {
        let head = base.clone().without(gone);
        refused(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics, expect);
    }
    // A registry maintainer may touch repository configuration.
    let ci = base.clone().with(".github/workflows/x.yml", "on: push\n");
    accepted(&pr_by(&base, &ci, ADMIN, &fetch).diagnostics);
}

/// The official registry's catalog listing `io.github.example.ping`, signed by `signer`
/// and verified at `at` under `signer`'s key.
fn official(signer: &str, at: u64) -> VerifiedCatalog {
    let v1 = package("1.0.0", "publisher-a", "");
    let theirs = zaun_community_protocol::b64::encode(key(signer).public_key().as_bytes());
    let ours = zaun_community_protocol::b64::encode(key("official").public_key().as_bytes());
    let files = Files::base("official", Some(&row("1.0.0", &v1))).with(
        "registry.toml",
        &official_registry_toml().replace(&ours, &theirs),
    );
    let out = build_clean(&files, &serving(&[(asset_url("1.0.0"), v1)]));
    let sig = sign_catalog(&support::registry::registry_file(signer), &out.catalog_json).unwrap();
    verify_catalog(
        &RegistryKey(key(signer).public_key()),
        &out.catalog_json,
        &sig,
        at,
        None,
    )
    .unwrap()
}

/// A new bot `app_id` by the example publisher (whose file `publisher` replaces).
fn new_bot(app_id: &str, publisher: &str) -> (Files, Files, MockFetch) {
    let pkg = package_for(app_id, "1.0.0", "publisher-a");
    let base = Files::base("community", None).with("publishers/example.toml", publisher);
    let dir = format!("bots/{app_id}");
    let head = base
        .clone()
        .with(&format!("{dir}/listing.toml"), LISTING)
        .with(&format!("{dir}/README.md"), "# Ping\n")
        .with(&format!("{dir}/releases.toml"), &row("1.0.0", &pkg));
    (base, head, serving(&[(upload_url("1.0.0"), pkg)]))
}

#[test]
fn a_community_registry_keeps_out_of_official_names() {
    let good = official("official", NOW);
    let plain = publisher_toml(&[("publisher-a", "active")]);
    let (base, head, fetch) = new_bot("io.github.example.pong", &plain);
    let run = |head: &Files, fetch: &MockFetch, cat: Option<&VerifiedCatalog>| {
        pr(&base, head, AUTHOR, &[], &github(), fetch, cat)
    };
    accepted(&run(&head, &fetch, Some(&good)).diagnostics);
    // The official catalog could not be had, or was verified under another key.
    refused(&run(&head, &fetch, None).diagnostics, &["E-FETCH"]);
    let forged = official("attacker", NOW);
    refused(
        &run(&head, &fetch, Some(&forged)).diagnostics,
        &["E-CATALOG-REGISTRY"],
    );
    // The official registry already lists this app id.
    let (_, taken, fetch2) = new_bot("io.github.example.ping", &plain);
    refused(
        &run(&taken, &fetch2, Some(&good)).diagnostics,
        &["E-OFFICIAL-CONFLICT"],
    );
    // A reserved namespace claimed by a community publisher.
    let claim = plain.replace(
        "[[keys]]",
        "[[namespaces]]\nname = \"chat.zaun\"\n\n[[keys]]",
    );
    let head = base.clone().with("publishers/example.toml", &claim);
    refused(
        &run(&head, &MockFetch::new(), Some(&good)).diagnostics,
        &["E-RESERVED"],
    );
    // Bots with official app ids, under the publisher's own claim and otherwise.
    for app_id in ["chat.zaun.ping", "org.zaun.ping"] {
        let ns = &app_id[..app_id.len() - 5];
        let claim = plain.replace(
            "[[keys]]",
            &format!("[[namespaces]]\nname = \"{ns}\"\n\n[[keys]]"),
        );
        let (b, h, f) = new_bot(app_id, &claim);
        let report = pr(&b, &h, AUTHOR, &[], &github(), &f, Some(&good));
        let found = adversarial_common::errors(&report.diagnostics);
        assert!(found.contains(&"E-RESERVED"), "{app_id}: {found:?}");
        let (b, h, f) = new_bot(app_id, &plain);
        let report = pr(&b, &h, AUTHOR, &[], &github(), &f, Some(&good));
        let found = adversarial_common::errors(&report.diagnostics);
        assert!(found.contains(&"E-RESERVED"), "{app_id}: {found:?}");
    }
}

#[test]
fn a_stray_path_is_a_shape_error() {
    let (base, fetch) = released("private");
    for path in ["notes.txt", "scripts/run.sh"] {
        let head = base.clone().with(path, "echo hi\n");
        refused(
            &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
            &["E-PR-SHAPE"],
        );
    }
}

/// A new publisher file by the stranger, claiming `namespace` and listing key `key_name`.
fn newcomer(namespace: &str, key_name: &str) -> String {
    publisher_toml(&[(key_name, "active")])
        .replace("name = \"Example\"", "name = \"Newcomer\"")
        .replace(
            "login = \"example\"\ngithub_id = 1000001",
            "login = \"mallory\"\ngithub_id = 2000002",
        )
        .replace(
            "name = \"io.github.example\"\ngithub_id = 1000001",
            &format!("name = \"{namespace}\""),
        )
}

#[test]
fn namespaces_and_proven_keys_belong_to_one_publisher_whatever_the_handle_order() {
    let domain = publisher_toml(&[("publisher-a", "active")])
        .replace("io.github.example\"\ngithub_id = 1000001", "org.example\"");
    let v1 = package_for("org.example.ping", "1.0.0", "publisher-a");
    let base = Files::base("private", None)
        .with("publishers/example.toml", &domain)
        .with("bots/org.example.ping/listing.toml", LISTING)
        .with("bots/org.example.ping/README.md", "# Ping\n")
        .with("bots/org.example.ping/releases.toml", &row("1.0.0", &v1));
    let run = |handle: &str, ns: &str, key_name: &str| {
        let head = base.clone().with(
            &format!("publishers/{handle}.toml"),
            &newcomer(ns, key_name),
        );
        pr_by(&base, &head, STRANGER, &MockFetch::new()).diagnostics
    };
    for handle in ["aaa", "zzz"] {
        accepted(&run(handle, "org.mallory", "publisher-b"));
        refused(
            &run(handle, "org.example", "publisher-b"),
            &["E-NAMESPACE-TAKEN"],
        );
        // Both files are named: the files alone cannot say who owns a signed key.
        refused(
            &run(handle, "org.mallory", "publisher-a"),
            &["E-KEY-DUPLICATE", "E-KEY-DUPLICATE"],
        );
        // A GitHub namespace of a login that is not the author's.
        refused(
            &run(handle, "io.github.someone-else", "publisher-b"),
            &["E-NAMESPACE"],
        );
        // The registry's own key as a publisher key (SEC-18).
        let reg = key_id("registry").to_string();
        let file = newcomer("org.mallory", "publisher-b")
            .replace(&key_id("publisher-b").to_string(), &reg);
        let head = base
            .clone()
            .with(&format!("publishers/{handle}.toml"), &file);
        refused(
            &pr_by(&base, &head, STRANGER, &MockFetch::new()).diagnostics,
            &["E-KEY-DUPLICATE"],
        );
    }
}

/// Base with 1.0.0; head adds 1.1.0. `gh`, `fetch` and labels vary per step.
fn update() -> (Files, Files, Vec<(String, Vec<u8>)>) {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let head = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    (
        base,
        head,
        vec![(upload_url("1.0.0"), v1), (upload_url("1.1.0"), v2)],
    )
}

#[test]
fn every_network_step_fails_closed() {
    let (base, head, served) = update();
    let ok = serving(&served);
    accepted(&pr_by(&base, &head, AUTHOR, &ok).diagnostics);
    // Artifact: a timeout, a connection failure, a server error.
    for reply in [
        MockReply::Timeout,
        MockReply::Fail("reset".into()),
        MockReply::Status(503),
    ] {
        let fetch = serving(&served[..1]).reply(&served[1].0, reply);
        refused(
            &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
            &["E-FETCH"],
        );
    }
    // Repository id: GitHub does not know the repository any more.
    let gh = zaun_registry::validate::MockGitHub::new()
        .account(AUTHOR, "example")
        .maintainer(ADMIN);
    refused(
        &pr(&base, &head, AUTHOR, &[], &gh, &ok, None).diagnostics,
        &["E-FETCH"],
    );
    // Label actor: GitHub cannot be asked.
    let offline = pr(&base, &head, AUTHOR, &OVER, &github().offline(), &ok, None);
    // The repository id and the label actor each fail, never pass.
    refused(
        &offline.diagnostics,
        &["E-FETCH", "E-LABEL-ACTOR", "E-FETCH"],
    );
    // Domain proof and the official catalog are covered in adversarial_listing and above.
}

#[test]
fn a_moved_source_repository_needs_an_override() {
    let (base, head, served) = update();
    let moved = github().repo("example", "zaun-ping", REPO_ID + 7);
    let fetch = serving(&served);
    refused(
        &pr(&base, &head, AUTHOR, &[], &moved, &fetch, None).diagnostics,
        &["E-SOURCE-REPO"],
    );
}

#[test]
fn an_expired_official_catalog_is_not_current() {
    let stale = official("official", NOW + 31 * 86_400);
    assert_eq!(stale.freshness, zaun_registry::spec::Freshness::Expired);
    let plain = publisher_toml(&[("publisher-a", "active")]);
    let (base, head, fetch) = new_bot("io.github.example.pong", &plain);
    let report = pr(&base, &head, AUTHOR, &[], &github(), &fetch, Some(&stale));
    assert!(!report.passed(), "an expired official catalog was used");
}
