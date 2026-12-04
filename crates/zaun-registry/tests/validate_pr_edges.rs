//! PR mode edge cases: overrides that must stay narrow, unreadable base files, the event's
//! file list and label actors, and bot names checked against known catalogs.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, ASSETS, AUTHOR, BOT, Files, LISTING, NOW, REPO_ID, STRANGER, error_codes, event, github,
    package, publisher_toml, row, serving, upload_url, validate,
};
use support::zbot::{Parts, key};
use zaun_registry::build::{BuildInput, FetchSource, build};
use zaun_registry::fetch::MockFetch;
use zaun_registry::spec::{Catalog, HttpsUrl};
use zaun_registry::validate::{Label, MAINTAINER_OVERRIDE, PrInput, validate_pr};

const OVER: [(&str, u64); 1] = [(MAINTAINER_OVERRIDE, ADMIN)];
/// The override applied by a second maintainer, for changes the first one opens.
const BY_REVIEWER: [(&str, u64); 1] = [(MAINTAINER_OVERRIDE, support::registry::REVIEWER)];

#[test]
fn an_override_never_grants_a_fresh_github_namespace() {
    let base = Files::base("private", None);
    let text = publisher_toml(&[("publisher-a", "active")]).replace(
        "[[keys]]",
        "[[namespaces]]\nname = \"io.github.mallory\"\ngithub_id = 1000001\n\n[[keys]]",
    );
    let head = base.clone().with("publishers/example.toml", &text);
    let report = validate(
        &base,
        &head,
        &event(AUTHOR, &OVER),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert_eq!(error_codes(&report), ["E-NAMESPACE"]);
}

#[test]
fn unreadable_base_files_block_everyone_but_a_maintainer_repair() {
    for path in ["publishers/example.toml", &format!("{BOT}/listing.toml")] {
        let good = Files::base("private", Some(""));
        let broken = good.clone().with(path, "x = [");
        let by_stranger = validate(
            &broken,
            &good,
            &event(STRANGER, &[]),
            &github(),
            &MockFetch::new(),
            None,
        );
        assert!(
            error_codes(&by_stranger).contains(&"E-PARSE"),
            "{path}: {:?}",
            by_stranger.diagnostics
        );
        // The repair is checked as if the file were new, and only a registry maintainer
        // makes it, since base cannot say who owns the file (a second maintainer applies the
        // override for what the publisher's own maintainers would otherwise do).
        let repair = validate(
            &broken,
            &good,
            &event(ADMIN, &BY_REVIEWER),
            &github(),
            &MockFetch::new(),
            None,
        );
        assert!(repair.passed(), "{path}: {:?}", repair.diagnostics);
    }
}

#[test]
fn the_override_label_does_not_let_a_publisher_repair_an_unreadable_bot_file() {
    // Regression: under `maintainer-override` the repair of a broken listing took its
    // publisher from the change itself. Only a registry maintainer repairs it now, as for
    // a publisher file; the label applied by another maintainer is not enough.
    for rel in ["listing.toml", "releases.toml"] {
        let path = format!("{BOT}/{rel}");
        let good = Files::base("private", Some(""));
        let broken = good.clone().with(&path, "x = [");
        let by_publisher = validate(
            &broken,
            &good,
            &event(AUTHOR, &BY_REVIEWER),
            &github(),
            &MockFetch::new(),
            None,
        );
        assert!(
            error_codes(&by_publisher).contains(&"E-PARSE"),
            "{rel}: {:?}",
            by_publisher.diagnostics
        );
        // A repair that also moves the bot to another publisher is refused the same way.
        let moved = good.clone().with(
            &format!("{BOT}/listing.toml"),
            &LISTING.replace("publisher = \"example\"", "publisher = \"mallory\""),
        );
        let hijack = validate(
            &broken,
            &moved,
            &event(STRANGER, &BY_REVIEWER),
            &github(),
            &MockFetch::new(),
            None,
        );
        assert!(!hijack.passed(), "{rel}: {:?}", hijack.diagnostics);
    }
}

#[test]
fn a_repaired_listing_is_not_a_new_bot() {
    let v1 = package("1.0.0", "publisher-a", "");
    let good = Files::base("private", Some(&row("1.0.0", &v1)));
    let broken = good.clone().with(&format!("{BOT}/listing.toml"), "x = [");
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    let repair = validate(
        &broken,
        &good,
        &event(ADMIN, &BY_REVIEWER),
        &github(),
        &fetch,
        None,
    );
    assert!(repair.passed(), "{:?}", repair.diagnostics);
    assert!(!repair.summary.new_bot);
    assert!(!repair.summary.labels().contains(&"new-bot"));
    // A release of a bot whose base rows cannot be read has nothing to compare with: it
    // still counts as expanding permissions when it asks for anything, new bot or not.
    let rows = format!("{BOT}/releases.toml");
    let asks = package(
        "1.0.0",
        "publisher-a",
        r#","capabilities":{"network":["x.example"]}"#,
    );
    let unread = good.clone().with(&rows, "x = [");
    let head = good.clone().with(&rows, &row("1.0.0", &asks));
    let report = validate(
        &unread,
        &head,
        &event(ADMIN, &BY_REVIEWER),
        &github(),
        &serving(&[(upload_url("1.0.0"), asks)]),
        None,
    );
    assert!(report.passed(), "{:?}", report.diagnostics);
    assert!(!report.summary.new_bot);
    assert_eq!(report.summary.labels(), ["expands-permissions"]);
}

#[test]
fn a_repair_of_an_unreadable_base_file_still_checks_every_release() {
    let v1 = package("1.0.0", "publisher-a", "");
    let rows = format!("{BOT}/releases.toml");
    let good = Files::base("private", Some(&row("1.0.0", &v1)));
    let broken = good.clone().with(&rows, "x = [");
    let honest = serving(&[(upload_url("1.0.0"), v1.clone())]);
    let repair = validate(
        &broken,
        &good,
        &event(ADMIN, &BY_REVIEWER),
        &github(),
        &honest,
        None,
    );
    assert!(repair.passed(), "{:?}", repair.diagnostics);
    // The same repair also slips in a release signed by a key the publisher never listed,
    // and one whose file is not the row's: both are checked as new rows.
    let rogue = package("1.1.0", "publisher-b", "");
    let other = package("1.2.0", "publisher-a", "");
    let head = good.clone().with(
        &rows,
        &format!(
            "{}{}{}",
            row("1.0.0", &v1),
            row("1.1.0", &rogue),
            row("1.2.0", &other)
        ),
    );
    let fetch = serving(&[
        (upload_url("1.0.0"), v1),
        (upload_url("1.1.0"), rogue),
        (
            upload_url("1.2.0"),
            package(
                "1.2.0",
                "publisher-a",
                r#","capabilities":{"network":["x.example"]}"#,
            ),
        ),
    ]);
    let report = validate(
        &broken,
        &head,
        &event(ADMIN, &BY_REVIEWER),
        &github(),
        &fetch,
        None,
    );
    let found = error_codes(&report);
    assert!(found.contains(&"E-KEY-UNKNOWN"), "{found:?}");
    assert!(found.contains(&"E-DIGEST"), "{found:?}");
}

#[test]
fn moving_the_source_repository_needs_an_override() {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let base = Files::base("private", Some(&row("1.0.0", &v1)));
    let moved = row("1.1.0", &v2)
        .replace("example/zaun-ping/", "example/zaun-ping2/")
        .replace(&format!("repo_id = {REPO_ID}"), "repo_id = 99");
    let head = base
        .clone()
        .with(
            &format!("{BOT}/listing.toml"),
            &LISTING.replace("zaun-ping\"", "zaun-ping2\""),
        )
        .with(
            &format!("{BOT}/releases.toml"),
            &format!("{}{moved}", row("1.0.0", &v1)),
        );
    let fetch = serving(&[
        (upload_url("1.0.0"), v1),
        (upload_url("1.1.0").replace("zaun-ping/", "zaun-ping2/"), v2),
    ]);
    let gh = github().repo("example", "zaun-ping2", 99);
    let plain = validate(&base, &head, &event(AUTHOR, &[]), &gh, &fetch, None);
    assert_eq!(error_codes(&plain), ["E-SOURCE-REPO"]);
    let over = validate(&base, &head, &event(AUTHOR, &OVER), &gh, &fetch, None);
    assert!(over.passed(), "{:?}", over.diagnostics);
    // A label applied before the last push does not carry over to the new commits; one
    // applied after it counts. An unknown time counts as before.
    let at = |applied: Option<u64>| {
        let mut ev = event(AUTHOR, &OVER);
        ev.head_since = Some(NOW);
        ev.labels[0].applied_at = applied;
        validate(&base, &head, &ev, &gh, &fetch, None)
    };
    for stale in [Some(NOW - 1), Some(NOW), None] {
        let report = at(stale);
        assert_eq!(error_codes(&report), ["E-LABEL-ACTOR", "E-SOURCE-REPO"]);
        assert!(
            report.diagnostics[0]
                .message
                .contains("before the last push")
        );
    }
    assert!(at(Some(NOW + 1)).passed());
    // Regression (label binding on `labeled` events): when the push time is unknown, the
    // label still counts only while its actor's approval is of the current commit.
    let unapproved = github_without_approval().repo("example", "zaun-ping2", 99);
    let report = validate(
        &base,
        &head,
        &event(AUTHOR, &OVER),
        &unapproved,
        &fetch,
        None,
    );
    assert_eq!(error_codes(&report), ["E-LABEL-ACTOR", "E-SOURCE-REPO"]);
    assert!(report.diagnostics[0].message.contains("has not approved"));
}

/// The tests' GitHub, except that the registry maintainer approved nothing.
fn github_without_approval() -> zaun_registry::validate::MockGitHub {
    zaun_registry::validate::MockGitHub::new()
        .maintainer(ADMIN)
        .account(AUTHOR, "example")
        .account(ADMIN, "registry-admin")
        .repo("example", "zaun-ping", REPO_ID)
}

#[test]
fn the_event_file_list_and_label_actors_are_checked() {
    let base = Files::base("private", None);
    let mut ev = event(AUTHOR, &[]);
    ev.changed_files = vec!["../etc/passwd".into(), ".github/workflows/x.yml".into()];
    let report = validate(&base, &base, &ev, &github(), &MockFetch::new(), None);
    assert_eq!(error_codes(&report), ["E-PATH", "E-PROTECTED-PATH"]);
    let mut ev = event(AUTHOR, &[]);
    ev.labels.push(Label {
        name: MAINTAINER_OVERRIDE.into(),
        actor: None,
        applied_at: None,
    });
    let report = validate(&base, &base, &ev, &github(), &MockFetch::new(), None);
    assert_eq!(error_codes(&report), ["E-LABEL-ACTOR"]);
}

/// A verified-looking catalog in which another publisher (`other`) lists a bot named Ping.
fn known_catalog() -> Catalog {
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1)))
        .without("publishers/example.toml")
        .with(
            "publishers/other.toml",
            &publisher_toml(&[("publisher-a", "active")]),
        )
        .with(
            &format!("{BOT}/listing.toml"),
            &LISTING.replace("\"example\"", "\"other\""),
        );
    let loaded = files.load();
    let fetch = serving(&[(support::registry::asset_url("1.0.0"), v1)]);
    let policy = loaded.state.registry.clone().unwrap().policy;
    let base: HttpsUrl = ASSETS.parse().unwrap();
    let source = FetchSource::new(&fetch, &policy);
    let input = BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &base,
        now: NOW,
        previous: None,
        fetch: None,
    };
    build(&input).unwrap().catalog
}

fn named(name: &str, labels: &[(&str, u64)], known: &[&Catalog]) -> Vec<&'static str> {
    let mut parts = Parts::ping("1.0.0");
    parts.manifest = String::from_utf8(parts.manifest)
        .unwrap()
        .replace("\"Ping\"", &format!("\"{name}\""))
        .into_bytes();
    let pkg = parts.sign(&key("publisher-a"));
    let base = Files::base("private", None);
    let head = base.clone().bot(&row("1.0.0", &pkg));
    let fetch = serving(&[(upload_url("1.0.0"), pkg)]);
    let (base, head) = (base.load(), head.load());
    let report = validate_pr(&PrInput {
        base: &base.state,
        head: &head,
        event: &event(AUTHOR, labels),
        github: &github(),
        fetch: &fetch,
        official: None,
        known,
    });
    error_codes(&report)
}

#[test]
fn bot_names_are_checked_against_known_catalogs() {
    let known = known_catalog();
    assert_eq!(
        named("Pіng", &[], &[&known]),
        ["E-CONFUSABLE"],
        "Cyrillic і"
    );
    assert_eq!(named("Pіng", &OVER, &[&known]), Vec::<&str>::new());
    assert_eq!(named("Pіng", &[], &[]), Vec::<&str>::new());
    assert_eq!(named("Zaun Ping", &[], &[]), ["E-RESERVED-WORD"]);
}
