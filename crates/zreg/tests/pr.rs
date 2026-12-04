//! `zreg validate --pr` with a fixture GitHub and separate base and head checkouts, and
//! `zreg review` on its report.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::{Path, PathBuf};

use common::support::registry::{ADMIN, AUTHOR, Files, REPO_ID, STRANGER, package, row};
use common::{Run, event_payload, packages_dir, s, tmp, write_tree, zreg};
use zaun_registry::validate::MAINTAINER_OVERRIDE;

const NET: &str = r#","capabilities":{"network":["api.example.org"]}"#;
const UPDATED: &str = "2026-12-04T10:00:00Z";
/// `UPDATED` as Unix seconds.
const UPDATED_SECS: u64 = 1_796_378_400;

struct Pr {
    dir: PathBuf,
    base: PathBuf,
    head: PathBuf,
    packages: PathBuf,
}

/// Base: the ping bot at 1.0.0. Head: adds 1.1.0, which reaches a new internet host.
fn release_pr(name: &str) -> Pr {
    let dir = tmp(name);
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", NET),
    );
    let base_files = Files::base("private", Some(&row("1.0.0", &v1)));
    let head_files = base_files
        .clone()
        .bot(&format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    let (base, head) = (dir.join("base"), dir.join("head"));
    write_tree(&base_files, &base);
    write_tree(&head_files, &head);
    let packages = packages_dir(&dir.join("uploads"), &[("1.0.0", &v1), ("1.1.0", &v2)]);
    Pr {
        dir,
        base,
        head,
        packages,
    }
}

fn fixture(dir: &Path, labels: serde_json::Value, approvals: &[u64]) -> PathBuf {
    let json = serde_json::json!({
        "maintainers": [ADMIN],
        "accounts": [
            {"id": AUTHOR, "login": "example"},
            {"id": STRANGER, "login": "mallory"},
            {"id": ADMIN, "login": "registry-admin"}
        ],
        "repos": [{"name": "example/zaun-ping", "id": REPO_ID}],
        "labels": labels,
        "approvals": approvals
    });
    let path = dir.join("github.json");
    std::fs::write(&path, json.to_string()).unwrap();
    path
}

fn run(pr: &Pr, author: u64, action: &str, labels: serde_json::Value) -> (Run, PathBuf) {
    run_approved(pr, author, action, labels, &[ADMIN])
}

/// [`run`] where `approvals` approved the head commit.
fn run_approved(
    pr: &Pr,
    author: u64,
    action: &str,
    labels: serde_json::Value,
    approvals: &[u64],
) -> (Run, PathBuf) {
    let event = pr.dir.join("event.json");
    std::fs::write(&event, event_payload(author, "someone", action, UPDATED)).unwrap();
    let gh = fixture(&pr.dir, labels, approvals);
    let report = pr.dir.join("report.json");
    let _ = std::fs::remove_file(&report);
    let out = zreg(&[
        "--format",
        "json",
        "validate",
        "--pr",
        "--base",
        s(&pr.base),
        "--head",
        s(&pr.head),
        "--event",
        s(&event),
        "--github",
        s(&gh),
        "--report-out",
        s(&report),
        "--packages-from",
        s(&pr.packages),
    ]);
    (out, report)
}

#[test]
fn a_release_by_the_publisher_passes_and_review_renders_the_report() {
    let pr = release_pr("pr-ok");
    let (out, report) = run(&pr, AUTHOR, "synchronize", serde_json::json!([]));
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.json()["labels"],
        serde_json::json!(["expands-permissions"])
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(saved["passed"], true);
    assert_eq!(saved["pull_request"], 7);
    assert_eq!(saved["author"]["github_id"], AUTHOR);
    assert_eq!(
        saved["summary"]["releases"][0]["new_network_hosts"],
        serde_json::json!(["api.example.org"])
    );

    let text = zreg(&["review", "--report", s(&report)]);
    assert_eq!(text.code, 0, "{text:?}");
    assert!(
        text.stdout.starts_with("## Registry review"),
        "{}",
        text.stdout
    );
    assert!(
        text.stdout
            .contains("**Reaches new internet hosts:** `api.example.org`"),
        "{}",
        text.stdout
    );
    assert!(
        text.stderr.contains("labels: expands-permissions"),
        "{}",
        text.stderr
    );
    let json = zreg(&["--format", "json", "review", "--report", s(&report)]).json();
    assert_eq!(json["labels"], serde_json::json!(["expands-permissions"]));
    assert!(
        json["comment"]
            .as_str()
            .unwrap()
            .contains("### Release `1.1.0`")
    );
}

#[test]
fn a_stranger_is_refused() {
    let pr = release_pr("pr-stranger");
    let (out, report) = run(&pr, STRANGER, "synchronize", serde_json::json!([]));
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.errors().contains(&"E-OWNERSHIP".to_owned()), "{out:?}");
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(saved["passed"], false);
}

#[test]
fn gating_labels_count_only_from_maintainers_and_after_the_last_push() {
    let pr = release_pr("pr-labels");
    let label = |actor: u64, at: u64| serde_json::json!([{"name": MAINTAINER_OVERRIDE, "actor": actor, "applied_at": at}]);
    let (by_author, _) = run(&pr, AUTHOR, "synchronize", label(AUTHOR, UPDATED_SECS + 5));
    assert_eq!(by_author.errors(), ["E-LABEL-ACTOR"], "{by_author:?}");
    let (stale, _) = run(&pr, AUTHOR, "synchronize", label(ADMIN, UPDATED_SECS - 5));
    assert_eq!(stale.errors(), ["E-LABEL-ACTOR"], "{stale:?}");
    assert!(stale.stdout.contains("before the last push"));
    let (fresh, _) = run(&pr, AUTHOR, "synchronize", label(ADMIN, UPDATED_SECS + 5));
    assert_eq!(fresh.code, 0, "{fresh:?}");
    // Closing, pushing and reopening moves the head too.
    let (reopened, _) = run(&pr, AUTHOR, "reopened", label(ADMIN, UPDATED_SECS - 5));
    assert_eq!(reopened.errors(), ["E-LABEL-ACTOR"], "{reopened:?}");
    // A labeled event does not say when the head was pushed, so the time is not compared;
    // the label counts while its actor's approval is of the current head commit.
    let (labeled, _) = run(&pr, AUTHOR, "labeled", label(ADMIN, UPDATED_SECS - 5));
    assert_eq!(labeled.code, 0, "{labeled:?}");
    // Regression (stale label on a labeled event): after a push, the maintainer's approval
    // is of an older commit, so the old label no longer counts on any event.
    let stale = label(ADMIN, UPDATED_SECS - 5);
    let (labeled, _) = run_approved(&pr, AUTHOR, "labeled", stale, &[]);
    assert_eq!(labeled.errors(), ["E-LABEL-ACTOR"], "{labeled:?}");
    assert!(labeled.stdout.contains("has not approved"), "{labeled:?}");
}

#[test]
fn github_being_down_fails_closed() {
    let pr = release_pr("pr-offline");
    let event = pr.dir.join("event.json");
    std::fs::write(&event, event_payload(AUTHOR, "example", "opened", UPDATED)).unwrap();
    let gh = pr.dir.join("down.json");
    std::fs::write(&gh, r#"{"offline": true}"#).unwrap();
    let out = zreg(&[
        "--format",
        "json",
        "validate",
        "--pr",
        "--base",
        s(&pr.base),
        "--head",
        s(&pr.head),
        "--event",
        s(&event),
        "--github",
        s(&gh),
        "--packages-from",
        s(&pr.packages),
    ]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.errors()
            .iter()
            .all(|c| c == "E-FETCH" || c == "E-SOURCE-REPO"),
        "{out:?}"
    );
}

#[test]
fn usage_errors_exit_2() {
    let pr = release_pr("pr-usage");
    let missing = zreg(&[
        "validate",
        "--pr",
        "--base",
        s(&pr.base),
        "--head",
        s(&pr.head),
    ]);
    assert_eq!(missing.code, 2, "{missing:?}");
    let event = pr.dir.join("bad-event.json");
    std::fs::write(&event, "{}").unwrap();
    let bad = zreg(&[
        "validate",
        "--pr",
        "--base",
        s(&pr.base),
        "--head",
        s(&pr.head),
        "--event",
        s(&event),
        "--github",
        "x.json",
    ]);
    assert_eq!(bad.code, 2, "{bad:?}");
    let no_token = {
        std::fs::write(&event, event_payload(AUTHOR, "example", "opened", UPDATED)).unwrap();
        zreg(&[
            "validate",
            "--pr",
            "--base",
            s(&pr.base),
            "--head",
            s(&pr.head),
            "--event",
            s(&event),
        ])
    };
    assert_eq!(no_token.code, 2);
    assert!(no_token.stderr.contains("GITHUB_TOKEN"), "{no_token:?}");
}

#[test]
fn review_never_trusts_the_report_for_markdown_or_labels() {
    let pr = release_pr("pr-review-forged");
    let (_, report) = run(&pr, AUTHOR, "synchronize", serde_json::json!([]));
    let mut forged: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    forged["labels"] = serde_json::json!(["approved", "merge-me"]);
    forged["summary"]["releases"][0]["compare"] =
        serde_json::json!("https://github.com/a/b/compare/x)[click](javascript:alert(1)");
    forged["summary"]["releases"][0]["world"] = serde_json::json!("@team <img src=x>`\n# Hi");
    forged["summary"]["new_publisher"] = serde_json::json!(false);
    std::fs::write(&report, forged.to_string()).unwrap();
    let out = zreg(&["--format", "json", "review", "--report", s(&report)]).json();
    assert_eq!(out["labels"], serde_json::json!(["expands-permissions"]));
    let comment = out["comment"].as_str().unwrap();
    assert!(!comment.contains("javascript:"), "{comment}");
    assert!(
        !comment.contains("@team") && !comment.contains("\n# Hi"),
        "{comment}"
    );
    std::fs::write(&report, r#"{"report": 1, "extra": true}"#).unwrap();
    assert_eq!(zreg(&["review", "--report", s(&report)]).code, 2);
}
