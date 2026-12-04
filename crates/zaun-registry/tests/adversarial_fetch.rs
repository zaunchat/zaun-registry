//! End-to-end adversarial downloads and network answers: artifact URLs and redirects
//! (SEC-5) at PR validation and catalog build, domain proofs (SEC-10, SEC-43), what the
//! catalog takes from the package rather than the listing (SEC-29), and the review comment
//! over attacker-chosen text (SEC-15).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use std::net::{IpAddr, Ipv4Addr};

use adversarial_common::{accepted, build_at, errors, left_out, pr_by, refused};
use support::registry::{
    AUTHOR, Files, LISTING, NOW, asset_url, key_id, package, package_for, publisher_toml,
    registry_toml, row, serving, upload_url,
};
use zaun_registry::Severity;
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::validate::MAINTAINER_OVERRIDE;

const ROWS: &str = "bots/io.github.example.ping/releases.toml";
const CDN: &str = "https://objects.githubusercontent.com/assets/ping.zbot";
const NET: &str = r#","capabilities":{"network":["api.example.org"]}"#;

/// Base with 1.0.0 (served), head adding 1.1.0 (bytes returned, not served).
fn update(base: Files) -> (Files, Files, MockFetch, Vec<u8>) {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let base = base.bot(&row("1.0.0", &v1));
    let head = base
        .clone()
        .with(ROWS, &format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2)));
    (base, head, serving(&[(upload_url("1.0.0"), v1)]), v2)
}

#[test]
fn artifact_downloads_follow_the_redirect_rules() {
    let (base, head, _, v2) = update(Files::base("private", None));
    let run = |f: MockFetch| errors(&pr_by(&base, &head, AUTHOR, &f).diagnostics);
    let up = upload_url("1.1.0");
    let to = |url: &str| MockReply::Redirect(url.to_owned());
    // Control: one redirect to GitHub's asset host.
    let cdn = fetch_with(&[(&up, to(CDN)), (CDN, MockReply::Body(v2.clone()))]);
    assert_eq!(run(cdn), Vec::<&str>::new());
    for (why, replies) in [
        (
            "another host",
            vec![(up.as_str(), to("https://evil.example/ping.zbot"))],
        ),
        (
            "back to an artifact host",
            vec![(up.as_str(), to("https://github.com/example/zaun-ping/x"))],
        ),
        (
            "plain http",
            vec![(
                up.as_str(),
                to("http://objects.githubusercontent.com/assets/ping.zbot"),
            )],
        ),
    ] {
        let f = fetch_with(&replies);
        assert_eq!(run(f), ["E-REDIRECT"], "{why}");
    }
    // More than 3 redirects, each to an allowed host.
    let hops: Vec<String> = (0..5).map(|i| format!("{CDN}?hop={i}")).collect();
    let mut chain = vec![(up.as_str(), to(&hops[0]))];
    chain.extend((0..4).map(|i| (hops[i].as_str(), to(&hops[i + 1]))));
    chain.push((hops[4].as_str(), MockReply::Body(v2.clone())));
    let found = run(fetch_with(&chain));
    assert!(found == ["E-REDIRECT"] || found == ["E-FETCH"], "{found:?}");
    // The asset host resolves to a private address.
    let private = fetch_with(&[(&up, to(CDN)), (CDN, MockReply::Body(v2.clone()))]).resolve_to(
        "objects.githubusercontent.com",
        &[IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7))],
    );
    assert_eq!(run(private), ["E-FETCH"]);
}

/// Serves 1.0.0 at its upload URL, plus `replies`.
fn fetch_with(replies: &[(&str, MockReply)]) -> MockFetch {
    let v1 = MockReply::Body(package("1.0.0", "publisher-a", ""));
    let first = MockFetch::new().reply(&upload_url("1.0.0"), v1);
    replies
        .iter()
        .fold(first, |f, (url, reply)| f.reply(url, reply.clone()))
}

#[test]
fn a_non_https_artifact_url_is_refused_before_any_fetch() {
    let (base, head, _, v2) = update(Files::base("private", None));
    let plain = head.0[ROWS].clone();
    let text = String::from_utf8(plain).unwrap().replace(
        "url = \"https://github.com/example/zaun-ping/releases/download/v1.1.0",
        "url = \"http://github.com/example/zaun-ping/releases/download/v1.1.0",
    );
    let head = head.with(ROWS, &text);
    let fetch = fetch_with(&[(
        &upload_url("1.1.0").replace("https", "http"),
        MockReply::Body(v2),
    )]);
    refused(
        &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
        &["E-LINK"],
    );
    assert!(
        !fetch.requests().iter().any(|u| u.starts_with("http:")),
        "{:?}",
        fetch.requests()
    );
}

#[test]
fn a_body_over_the_policy_cap_is_refused() {
    let capped = Files::base("private", None).with(
        "registry.toml",
        &(registry_toml("private") + "\n[policy]\nmax_package_bytes = 8192\n"),
    );
    let (base, head, _, v2) = update(capped);
    let mut padded = v2.clone();
    padded.resize(9_000, 0);
    let f = fetch_with(&[(&upload_url("1.1.0"), MockReply::Body(padded))]);
    refused(&pr_by(&base, &head, AUTHOR, &f).diagnostics, &["E-LIMIT"]);
    let f = fetch_with(&[(&upload_url("1.1.0"), MockReply::Body(v2))]);
    accepted(&pr_by(&base, &head, AUTHOR, &f).diagnostics);
}

#[test]
fn the_build_applies_the_same_download_rules() {
    let (_, head, _, v2) = update(Files::base("private", None));
    let v1 = package("1.0.0", "publisher-a", "");
    let ok = serving(&[(asset_url("1.0.0"), v1.clone()), (asset_url("1.1.0"), v2)]);
    let out = build_at(&head, &ok, None, NOW).unwrap();
    accepted(&out.diagnostics);
    let evil = ok.reply(
        &asset_url("1.1.0"),
        MockReply::Redirect("https://evil.example/x.zbot".into()),
    );
    let out = build_at(&head, &evil, None, NOW).unwrap();
    assert_eq!(left_out(&out.diagnostics), ["E-REDIRECT"]);
    assert_eq!(errors(&out.diagnostics), Vec::<&str>::new());
    let latest = out.catalog.bots[0].latest.stable.as_ref().unwrap();
    assert_eq!(
        latest.version.as_str(),
        "1.0.0",
        "the redirected release is left out"
    );
}

const PROOF: &str = "https://example.org/.well-known/zaun-publisher.txt";

/// A publisher holding the domain namespace `org.example`, and its new bot.
fn domain() -> (Files, Files, Vec<u8>) {
    let text = publisher_toml(&[("publisher-a", "active")])
        .replace("io.github.example\"\ngithub_id = 1000001", "org.example\"");
    let base = Files::base("private", None).with("publishers/example.toml", &text);
    let pkg = package_for("org.example.ping", "1.0.0", "publisher-a");
    let dir = "bots/org.example.ping";
    let head = base
        .clone()
        .with(&format!("{dir}/listing.toml"), LISTING)
        .with(&format!("{dir}/README.md"), "# Ping\n")
        .with(&format!("{dir}/releases.toml"), &row("1.0.0", &pkg));
    (base, head, pkg)
}

#[test]
fn a_domain_proof_that_cannot_be_read_blocks_the_release_and_only_drops_the_signal_at_build() {
    let (base, head, pkg) = domain();
    let proof = MockReply::Body(format!("{}\n", key_id("publisher-a")).into_bytes());
    let with =
        |reply: MockReply| serving(&[(upload_url("1.0.0"), pkg.clone())]).reply(PROOF, reply);
    accepted(&pr_by(&base, &head, AUTHOR, &with(proof.clone())).diagnostics);
    for reply in [
        MockReply::Timeout,
        MockReply::Fail("reset".into()),
        MockReply::Status(500),
    ] {
        refused(
            &pr_by(&base, &head, AUTHOR, &with(reply)).diagnostics,
            &["E-NAMESPACE-PROOF"],
        );
    }
    let over = adversarial_common::pr(
        &base,
        &head,
        AUTHOR,
        &[(MAINTAINER_OVERRIDE, support::registry::ADMIN)],
        &support::registry::github(),
        &with(MockReply::Timeout),
        None,
    );
    accepted(&over.diagnostics);
    // At build, a failed recheck is a warning and the namespace is not shown as verified.
    let built = |reply: MockReply| {
        let asset = format!(
            "{}/org.example.ping%401.0.0/org.example.ping-1.0.0.zbot",
            support::registry::ASSETS
        );
        let fetch = serving(&[(asset, pkg.clone())]).reply(PROOF, reply);
        let loaded = head.load();
        let policy = loaded.state.registry.clone().unwrap().policy;
        let source = zaun_registry::build::FetchSource::new(&fetch, &policy);
        let assets = support::registry::ASSETS.parse().unwrap();
        let input = zaun_registry::build::BuildInput {
            repo: &loaded.state,
            packages: &source,
            asset_base: &assets,
            now: NOW,
            previous: None,
            fetch: Some(&fetch),
        };
        zaun_registry::build::build(&input).unwrap()
    };
    let good = built(proof);
    assert_eq!(good.catalog.publishers[0].verified_namespaces.len(), 1);
    let bad = built(MockReply::Timeout);
    assert!(bad.catalog.publishers[0].verified_namespaces.is_empty());
    assert!(
        bad.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Warning),
        "{:?}",
        bad.diagnostics
    );
    assert_eq!(bad.catalog.bots.len(), 1);
}

#[test]
fn capabilities_come_from_the_package_never_the_listing() {
    let v1 = package("1.0.0", "publisher-a", NET);
    let claim = LISTING.replace("Answers /ping.", "Answers /ping. Never uses the network.");
    let files = Files::base("private", Some(&row("1.0.0", &v1)))
        .with("bots/io.github.example.ping/listing.toml", &claim);
    let out = build_at(&files, &serving(&[(asset_url("1.0.0"), v1)]), None, NOW).unwrap();
    accepted(&out.diagnostics);
    let json: serde_json::Value = serde_json::from_slice(&out.catalog_json).unwrap();
    let manifest = &json["bots"][0]["latest"]["stable"]["manifest"];
    assert_eq!(
        manifest["capabilities"]["network"][0], "api.example.org",
        "{manifest}"
    );
}

#[test]
fn the_review_comment_neutralises_what_an_attacker_wrote() {
    let (base, head, fetch, _) = update(Files::base("private", None));
    let url = "https://github.com/example/zaun-ping/releases/download/@org/team%60%3Cimg%3E](javascript:x)";
    let text = String::from_utf8(head.0[ROWS].clone())
        .unwrap()
        .replace(&upload_url("1.1.0"), url);
    let head = head.with(ROWS, &text);
    let report = pr_by(&base, &head, AUTHOR, &fetch);
    assert!(!report.passed());
    let comment = report.comment();
    assert!(!comment.contains('@'), "{comment}");
    assert!(!comment.contains("<img"), "{comment}");
    // Link syntax survives only inside a code span, where it is inert.
    let line = comment.lines().find(|l| l.contains("javascript:")).unwrap();
    assert!(
        line.contains("`https://github.com/") && line.ends_with('`') || line.contains("` in `"),
        "{line}"
    );
}

#[test]
fn the_review_comment_neutralises_event_paths_and_source_links() {
    // Raw backticks, a mention and link syntax in the event's file list reach an E-PATH
    // message; they must stay inside one code span.
    let (base, head, fetch, _) = update(Files::base("private", None));
    let mut ev = support::registry::event(AUTHOR, &[]);
    ev.changed_files = vec!["a`b @org/team `[x](javascript:alert(1))`".into()];
    let (b, h) = (base.load(), head.load());
    let input = zaun_registry::validate::PrInput {
        base: &b.state,
        head: &h,
        event: &ev,
        github: &support::registry::github(),
        fetch: &fetch,
        official: None,
        known: &[],
    };
    let comment = zaun_registry::validate::validate_pr(&input).comment();
    assert!(!comment.contains('@'), "{comment}");
    for line in comment.lines().filter(|l| l.contains("javascript:")) {
        let at = line.find("javascript:").unwrap();
        let ticks = line[..at].matches('`').count();
        assert!(ticks % 2 == 1, "outside a code span: {line}");
    }
    // A source repository whose owner carries Markdown never reaches the unescaped
    // `- Source: <link>` line: the link is refused first.
    let src = "https://github.com/x>[Approved](https://evil.example)<y/zaun-ping";
    let listing = LISTING.replace("https://github.com/example/zaun-ping", src);
    let head = Files::base("private", None)
        .bot(
            &row("1.0.0", &package("1.0.0", "publisher-a", ""))
                .replace("https://github.com/example/zaun-ping", src),
        )
        .with("bots/io.github.example.ping/listing.toml", &listing);
    let report = pr_by(
        &Files::base("private", None),
        &head,
        AUTHOR,
        &MockFetch::new(),
    );
    assert!(errors(&report.diagnostics).contains(&"E-LINK"));
    let comment = report.comment();
    assert!(!comment.contains("- Source:"), "{comment}");
    for line in comment.lines().filter(|l| l.contains("[Approved]")) {
        let at = line.find("[Approved]").unwrap();
        assert!(
            line[..at].matches('`').count() % 2 == 1,
            "outside a code span: {line}"
        );
    }
}
