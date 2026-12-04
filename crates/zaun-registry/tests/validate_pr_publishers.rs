//! PR mode: changes to publisher files (spec section 24, "Publishers"), names, transfers.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    ADMIN, AUTHOR, BOT, Files, LISTING, STRANGER, error_codes, event, github, package,
    publisher_toml, row, serving, upload_url, validate,
};
use zaun_registry::fetch::MockFetch;
use zaun_registry::validate::MAINTAINER_OVERRIDE;

const FILE: &str = "publishers/example.toml";

fn base() -> Files {
    Files::base("private", None)
}

fn codes_for(head: &Files, author: u64, labels: &[(&str, u64)]) -> Vec<&'static str> {
    let gh = github();
    error_codes(&validate(
        &base(),
        head,
        &event(author, labels),
        &gh,
        &MockFetch::new(),
        None,
    ))
}

fn edited(from: &str, to: &str) -> Files {
    let text = publisher_toml(&[("publisher-a", "active")]);
    assert!(text.contains(from), "{from}");
    base().with(FILE, &text.replacen(from, to, 1))
}

#[test]
fn only_maintainers_on_base_edit_a_publisher_file() {
    let head = edited("name = \"Example\"", "name = \"Example Bots\"");
    assert_eq!(codes_for(&head, AUTHOR, &[]), Vec::<&str>::new());
    assert_eq!(codes_for(&head, STRANGER, &[]), ["E-OWNERSHIP"]);
    assert_eq!(
        codes_for(&head, STRANGER, &[(MAINTAINER_OVERRIDE, ADMIN)]),
        Vec::<&str>::new()
    );
}

#[test]
fn a_new_publisher_file_lists_its_author() {
    let text = publisher_toml(&[("publisher-b", "active")]).replace(
        "io.github.example\"\ngithub_id = 1000001",
        "io.github.mallory\"\ngithub_id = 1000001",
    );
    let head = base().with("publishers/mallory.toml", &text);
    let found = codes_for(&head, STRANGER, &[]);
    assert!(found.contains(&"E-OWNERSHIP"), "{found:?}");
    assert!(
        found.contains(&"E-NAMESPACE"),
        "io.github.mallory is not the author's: {found:?}"
    );
}

#[test]
fn key_rows_are_never_removed_and_only_move_forward() {
    let swapped = base().with(FILE, &publisher_toml(&[("publisher-b", "active")]));
    assert_eq!(codes_for(&swapped, AUTHOR, &[]), ["E-APPEND-ONLY"]);
    let revoked =
        Files::base("private", None).with(FILE, &publisher_toml(&[("publisher-a", "revoked")]));
    let back = base();
    let report = validate(
        &revoked,
        &back,
        &event(AUTHOR, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert_eq!(error_codes(&report), ["E-APPEND-ONLY"]);
    let retired = edited("status = \"active\"", "status = \"retired\"");
    assert_eq!(codes_for(&retired, AUTHOR, &[]), Vec::<&str>::new());
}

#[test]
fn an_added_maintainer_must_approve_and_use_their_login() {
    let add = |login: &str| {
        edited(
            "github_id = 1000001\n\n[[namespaces]]",
            &format!(
                "github_id = 1000001\n\n[[maintainers]]\nlogin = \"{login}\"\ngithub_id = 2000002\n\n[[namespaces]]"
            ),
        )
    };
    assert_eq!(codes_for(&add("mallory"), AUTHOR, &[]), ["E-MAINTAINER"]);
    let consenting = github().approval(STRANGER);
    let ok = validate(
        &base(),
        &add("mallory"),
        &event(AUTHOR, &[]),
        &consenting,
        &MockFetch::new(),
        None,
    );
    assert!(ok.passed(), "{:?}", ok.diagnostics);
    let renamed = validate(
        &base(),
        &add("not-mallory"),
        &event(AUTHOR, &[]),
        &consenting,
        &MockFetch::new(),
        None,
    );
    assert_eq!(error_codes(&renamed), ["E-MAINTAINER"]);
}

#[test]
fn reserved_words_and_look_alikes_need_an_override() {
    let mallory = |handle: &str, name: &str| {
        let text = publisher_toml(&[("publisher-b", "active")])
            .replace("name = \"Example\"", &format!("name = \"{name}\""))
            .replace(
                "login = \"example\"\ngithub_id = 1000001",
                "login = \"mallory\"\ngithub_id = 2000002",
            )
            .replace(
                "\n[[namespaces]]\nname = \"io.github.example\"\ngithub_id = 1000001\n",
                "",
            );
        base().with(&format!("publishers/{handle}.toml"), &text)
    };
    assert_eq!(
        codes_for(&mallory("mallory", "Zaun Helpers"), STRANGER, &[]),
        ["E-RESERVED-WORD"]
    );
    assert_eq!(
        codes_for(&mallory("exarnple", "Mallory"), STRANGER, &[]),
        ["E-CONFUSABLE"]
    );
    let over = [(MAINTAINER_OVERRIDE, ADMIN)];
    assert_eq!(
        codes_for(&mallory("mallory", "Zaun Helpers"), STRANGER, &over),
        Vec::<&str>::new()
    );
    assert_eq!(
        codes_for(&mallory("mallory", "Mallory"), STRANGER, &[]),
        Vec::<&str>::new()
    );
}

#[test]
fn a_base_file_that_does_not_parse_is_never_treated_as_new() {
    let broken = base().with(FILE, "name = [not toml");
    let head = base();
    let report = validate(
        &broken,
        &head,
        &event(STRANGER, &[]),
        &github(),
        &MockFetch::new(),
        None,
    );
    assert_eq!(
        error_codes(&report),
        ["E-PARSE"],
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn a_transfer_keeps_old_rows_valid() {
    let v1 = package("1.0.0", "publisher-a", "");
    let base = Files::base("private", Some(&row("1.0.0", &v1))).with(
        "publishers/other.toml",
        &publisher_toml(&[("publisher-b", "active")]).replace(
            "\n[[namespaces]]\nname = \"io.github.example\"\ngithub_id = 1000001\n",
            "",
        ),
    );
    let head = base
        .clone()
        .with(
            &format!("{BOT}/listing.toml"),
            &LISTING.replace("\"example\"", "\"other\""),
        )
        .with(
            FILE,
            &publisher_toml(&[("publisher-a", "active")]).replace(
                "\n[[namespaces]]\nname = \"io.github.example\"\ngithub_id = 1000001\n",
                "",
            ),
        )
        .with(
            "publishers/other.toml",
            &publisher_toml(&[("publisher-b", "active")]),
        );
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    let by_author = validate(&base, &head, &event(AUTHOR, &[]), &github(), &fetch, None);
    assert!(
        error_codes(&by_author).contains(&"E-OWNERSHIP"),
        "{:?}",
        by_author.diagnostics
    );
    let approved = validate(
        &base,
        &head,
        &event(ADMIN, &[(MAINTAINER_OVERRIDE, support::registry::REVIEWER)]),
        &github(),
        &fetch,
        None,
    );
    assert!(approved.passed(), "{:?}", approved.diagnostics);
}
