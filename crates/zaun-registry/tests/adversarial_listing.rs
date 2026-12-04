//! End-to-end adversarial listings: pictures (SEC-32), paths and links on disk (SEC-7),
//! links (SEC-31), text and look-alike names (SEC-30), previews (SEC-34) and size caps
//! (SEC-36). Each case is a change to a released bot, run through PR validation and then,
//! as if merged, through whole-repository validation.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use adversarial_common::{accepted, build_clean, errors, pr_by, refused, whole};
use support::registry::{
    AUTHOR, BOT, Files, LISTING, STRANGER, asset_url, github, package, publisher_toml, row,
    serving, upload_url,
};
use zaun_registry::fetch::MockFetch;
use zaun_registry::repo::RepoState;
use zaun_registry::validate::{PrInput, validate_pr};

const LISTING_PATH: &str = "bots/io.github.example.ping/listing.toml";

fn released() -> (Files, MockFetch) {
    let v1 = package("1.0.0", "publisher-a", "");
    (
        Files::base("private", Some(&row("1.0.0", &v1))),
        serving(&[(upload_url("1.0.0"), v1)]),
    )
}

/// The listing with `top` top-level lines first and `tables` after `[source]`.
fn listing(top: &str, tables: &str) -> String {
    format!("{top}{LISTING}{tables}")
}

/// Runs a change to the listing (plus `files`) by the owner; returns PR and merged errors.
fn change(top: &str, tables: &str, files: &[(&str, &[u8])]) -> (Vec<String>, Vec<String>) {
    let (base, fetch) = released();
    let mut head = base.clone().with(LISTING_PATH, &listing(top, tables));
    for (path, bytes) in files {
        head.0.insert(format!("{BOT}/{path}"), bytes.to_vec());
    }
    let own = |d: &[zaun_registry::Diagnostic]| errors(d).iter().map(|c| (*c).to_owned()).collect();
    (
        own(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics),
        own(&whole(&head, None)),
    )
}

fn valid(name: &str) -> Vec<u8> {
    std::fs::read(support::fixtures_dir().join("valid/media").join(name)).unwrap()
}

#[test]
fn every_media_fixture_is_refused_in_a_listing() {
    let icon = valid("icon.png");
    assert_eq!(
        change("icon = \"icon.png\"\n", "", &[("icon.png", &icon)]),
        (vec![], vec![])
    );
    let exif = valid("exif-location.png");
    let shot = "\n[[screenshots]]\npath = \"screenshots/a.png\"\nalt = \"A screenshot.\"\n";
    let ok = change("", shot, &[("screenshots/a.png", &exif)]);
    assert_eq!(
        ok,
        (vec![], vec![]),
        "EXIF is accepted and stripped by the site"
    );
    let root = support::fixtures_dir().join("adversarial/media");
    let (mut failed, mut ran) = (Vec::new(), 0);
    for dir in std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().path()) {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let case: toml::Table = std::fs::read_to_string(dir.join("case.toml"))
            .unwrap()
            .parse()
            .unwrap();
        if case.contains_key("max_bytes") {
            continue; // a lowered cap; the real cap is tested below
        }
        ran += 1;
        let file = case["file"].as_str().unwrap();
        let bytes = std::fs::read(dir.join(file)).unwrap();
        let (top, tables, path) = if case["role"].as_str() == Some("icon") {
            (
                format!("icon = \"{file}\"\n"),
                String::new(),
                file.to_owned(),
            )
        } else {
            let path = format!("screenshots/{file}");
            (
                String::new(),
                format!("\n[[screenshots]]\npath = \"{path}\"\nalt = \"Shot.\"\n"),
                path,
            )
        };
        let (at_pr, merged) = change(&top, &tables, &[(&path, &bytes)]);
        // An .svg name is refused before the bytes are read: the listing cannot name it
        // (a picture path ends .png or .webp) and the bot directory cannot hold it.
        let expect: Vec<String> = if file.ends_with(".svg") {
            vec!["E-PATH".into(), "E-PARSE".into()]
        } else {
            vec![case["expect"].as_str().unwrap().to_owned()]
        };
        if at_pr != expect || merged != expect {
            failed.push(format!(
                "{name}: pr {at_pr:?}, merged {merged:?}, expected {expect:?}"
            ));
        }
    }
    assert!(ran >= 15, "{ran} media cases");
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
    let big = support::png::gray(64, 64, &[])
        .into_iter()
        .chain(std::iter::repeat_n(0, 1 << 20))
        .collect::<Vec<_>>();
    let (at_pr, _) = change("icon = \"icon.png\"\n", "", &[("icon.png", &big)]);
    assert_eq!(at_pr, ["E-LIMIT"]);
}

#[test]
fn pictures_never_leave_the_bot_directory() {
    for path in [
        "../../registry.toml",
        "/etc/passwd.png",
        "screenshots/../../../x.png",
        "https://evil.example/x.png",
    ] {
        let (at_pr, _) = change(&format!("icon = \"{path}\"\n"), "", &[]);
        assert_eq!(at_pr, ["E-PARSE"], "{path}");
    }
}

#[cfg(unix)]
#[test]
fn a_linked_icon_on_disk_is_refused_and_never_read() {
    let (base, fetch) = released();
    let head = base
        .clone()
        .with(LISTING_PATH, &listing("icon = \"icon.png\"\n", ""));
    let root = head.write("adversarial-link");
    std::os::unix::fs::symlink("/proc/self/environ", root.join(BOT).join("icon.png")).unwrap();
    let loaded = RepoState::load(&root);
    assert!(!loaded.state.files.contains_key(&format!("{BOT}/icon.png")));
    let base = base.load();
    let input = PrInput {
        base: &base.state,
        head: &loaded,
        event: &support::registry::event(AUTHOR, &[]),
        github: &github(),
        fetch: &fetch,
        official: None,
        known: &[],
    };
    let report = validate_pr(&input);
    assert!(!report.passed());
    assert_eq!(
        errors(&report.diagnostics)[0],
        "E-PATH",
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn links_are_https_host_names_only() {
    let (ok, _) = change(
        "",
        "\n[links]\nhomepage = \"https://example.org/ping\"\n",
        &[],
    );
    assert!(ok.is_empty(), "{ok:?}");
    for link in [
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "http://example.org/",
        "https://user@example.org/",
        "https://user:pw@example.org/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://localhost/",
        "https://example.org:8443/",
        "https://exa mple.org/",
        "https://example.org\\@evil.example/",
    ] {
        let (at_pr, merged) = change("", &format!("\n[links]\nhomepage = \"{link}\"\n"), &[]);
        // Refused while parsing the listing, with the reason in the message. A backslash
        // is already an invalid escape in a TOML string.
        let code = if link.contains('\\') {
            "E-PARSE"
        } else {
            "E-LINK"
        };
        assert_eq!(
            (at_pr, merged),
            (vec![code.to_owned()], vec![code.to_owned()]),
            "{link}"
        );
    }
}

#[test]
fn a_refused_link_uses_its_own_code() {
    let (at_pr, _) = change("", "\n[links]\nhomepage = \"javascript:alert(1)\"\n", &[]);
    assert_eq!(at_pr, ["E-LINK"]);
}

#[test]
fn text_with_hidden_characters_is_refused() {
    for summary in [
        "Pings \u{202e}gnp.exe",
        "Pi\u{200b}ngs",
        "Pings\u{0007}",
        "Pings\u{2028}more",
        " Pings",
    ] {
        let text = LISTING.replace("Answers /ping.", summary);
        let (base, fetch) = released();
        let head = base.clone().with(LISTING_PATH, &text);
        let found = errors(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics);
        assert_eq!(found, ["E-PARSE"], "{summary:?}");
    }
    // ZWJ is allowed in text, never in a name.
    let (base, fetch) = released();
    let named =
        publisher_toml(&[("publisher-a", "active")]).replace("\"Example\"", "\"Exa\u{200d}mple\"");
    let head = base.clone().with("publishers/example.toml", &named);
    assert_eq!(
        errors(&pr_by(&base, &head, AUTHOR, &fetch).diagnostics),
        ["E-PARSE"]
    );
}

#[test]
fn a_look_alike_of_a_published_bot_name_is_refused() {
    // Base: example's Ping (built and published), and mallory with her own key and namespace.
    let mallory = publisher_toml(&[("publisher-b", "active")])
        .replace("\"Example\"", "\"Mallory\"")
        .replace(
            "example\"\ngithub_id = 1000001",
            "mallory\"\ngithub_id = 2000002",
        );
    let v1 = package("1.0.0", "publisher-a", "");
    let base =
        Files::base("private", Some(&row("1.0.0", &v1))).with("publishers/mallory.toml", &mallory);
    let published = build_clean(&base, &serving(&[(asset_url("1.0.0"), v1)])).catalog;
    let attempt = |name: &str| {
        let mut parts = support::zbot::Parts::ping("1.0.0");
        parts.app_id = "io.github.mallory.ping".into();
        parts.manifest =
            format!(r#"{{"app_id":"io.github.mallory.ping","version":"1.0.0","name":"{name}"}}"#)
                .into_bytes();
        let pkg = parts.sign(&support::zbot::key("publisher-b"));
        let dir = "bots/io.github.mallory.ping";
        let head = base
            .clone()
            .with(
                &format!("{dir}/listing.toml"),
                &LISTING
                    .replace("\"example\"", "\"mallory\"")
                    .replace("example/zaun-ping", "mallory/zaun-ping"),
            )
            .with(&format!("{dir}/README.md"), "# Ping\n")
            .with(
                &format!("{dir}/releases.toml"),
                &row("1.0.0", &pkg).replace("example/zaun-ping", "mallory/zaun-ping"),
            );
        let fetch = serving(&[(upload_url("1.0.0").replace("example/", "mallory/"), pkg)]);
        let gh = github().repo("mallory", "zaun-ping", support::registry::REPO_ID);
        let (b, h) = (base.load(), head.load());
        let input = PrInput {
            base: &b.state,
            head: &h,
            event: &support::registry::event(STRANGER, &[]),
            github: &gh,
            fetch: &fetch,
            official: None,
            known: &[&published],
        };
        validate_pr(&input).diagnostics
    };
    accepted(&attempt("Pong"));
    for look_alike in ["P\u{0456}ng", "PING", "\u{0420}ing"] {
        refused(&attempt(look_alike), &["E-CONFUSABLE"]);
    }
}

const PREVIEW: &str = "previews/demo.json";

fn preview(json: &str) -> Vec<String> {
    let top = format!("previews = [\"{PREVIEW}\"]\n");
    change(&top, "", &[(PREVIEW, json.as_bytes())]).0
}

#[test]
fn previews_hold_data_never_remote_content() {
    let step = |message: &str| {
        format!(
            r#"{{"spec":1,"title":"Demo","steps":[{{"kind":"bot_message","message":{message}}}]}}"#
        )
    };
    // Markup is data: it is rendered as escaped text.
    assert_eq!(
        preview(&step(r#"{"content":"<script>alert(1)</script>"}"#)),
        Vec::<String>::new()
    );
    let remote = r#"{"components":[{"type":11,"media":"https://evil.example/x.png"}]}"#;
    assert_eq!(preview(&step(remote)), ["E-PREVIEW"]);
    let unlisted = r#"{"components":[{"type":11,"media":"screenshots/missing.png"}]}"#;
    assert_eq!(preview(&step(unlisted)), ["E-MEDIA"]);
    let deep = format!("{}1{}", "[".repeat(40), "]".repeat(40));
    assert_eq!(
        preview(&step(&format!(r#"{{"content":"x","extra":{deep}}}"#))),
        ["E-LIMIT"]
    );
    let huge = step(&format!(r#"{{"content":"{}"}}"#, "x".repeat(70_000)));
    assert_eq!(preview(&huge), ["E-LIMIT"]);
}

#[test]
fn oversized_files_are_refused_before_parsing() {
    let (base, fetch) = released();
    let big_listing = format!("{}# {}\n", LISTING, "x".repeat(70_000));
    let head = base.clone().with(LISTING_PATH, &big_listing);
    refused(
        &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
        &["E-LIMIT"],
    );
    let head = base
        .clone()
        .with(&format!("{BOT}/README.md"), &"# x\n".repeat(70_000));
    refused(
        &pr_by(&base, &head, AUTHOR, &fetch).diagnostics,
        &["E-README"],
    );
}
