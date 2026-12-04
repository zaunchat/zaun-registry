//! Reading a checkout (SEC-6, SEC-7) and whole-repository validation.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use support::registry::{BOT, Files, package, row};
use zaun_registry::Severity;
use zaun_registry::repo::{Loaded, RepoState};
use zaun_registry::validate::{RepoContext, check_repo};

fn errors(loaded: &Loaded) -> Vec<(String, String)> {
    let mut all = loaded.diagnostics.clone();
    all.extend(check_repo(&loaded.state, &RepoContext::default()));
    all.iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.code.as_str().to_owned(),
                d.file.clone().unwrap_or_default(),
            )
        })
        .collect()
}

fn valid() -> Files {
    Files::base(
        "private",
        Some(&row("1.0.0", &package("1.0.0", "publisher-a", ""))),
    )
}

#[test]
fn a_valid_checkout_on_disk_loads_cleanly() {
    let root = valid()
        .with(".github/workflows/ci.yml", "on: push\n")
        .write("repo-valid");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let loaded = RepoState::load(&root);
    assert_eq!(errors(&loaded), []);
    assert!(loaded.state.bots.contains_key("io.github.example.ping"));
    assert!(!loaded.state.files.keys().any(|p| p.starts_with(".git/")));
}

#[cfg(unix)]
#[test]
fn links_and_submodules_are_refused_and_never_followed() {
    let root = valid().write("repo-links");
    std::os::unix::fs::symlink("/proc/self/environ", root.join(BOT).join("icon.png")).unwrap();
    std::fs::create_dir_all(root.join("vendor/lib")).unwrap();
    std::fs::write(
        root.join("vendor/lib/.git"),
        "gitdir: ../.git/modules/lib\n",
    )
    .unwrap();
    let loaded = RepoState::load(&root);
    let found = errors(&loaded);
    assert!(
        found.contains(&("E-PATH".into(), format!("{BOT}/icon.png"))),
        "{found:?}"
    );
    assert!(
        found.contains(&("E-PATH".into(), "vendor/lib".into())),
        "{found:?}"
    );
    assert!(!loaded.state.files.contains_key(&format!("{BOT}/icon.png")));
}

#[test]
fn path_shape_case_and_lfs_rules() {
    let lfs = "version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 1\n";
    let files = valid()
        .with(&format!("{BOT}/notes.txt"), "stray")
        .with(&format!("{BOT}/readme.md"), "# collides with README.md")
        .with(&format!("{BOT}/screenshots/a.png"), lfs)
        .with("publishers/nested/x.toml", "name = \"x\"\n")
        .with("bots/Not.An.Id/listing.toml", "x = 1\n");
    let found = errors(&files.load());
    for (code, file) in [
        ("E-PATH", format!("{BOT}/notes.txt")),
        ("E-PATH", format!("{BOT}/readme.md")),
        ("E-PATH", format!("{BOT}/README.md")),
        ("E-PATH", format!("{BOT}/screenshots/a.png")),
        ("E-PATH", "publishers/nested/x.toml".into()),
        ("E-PATH", "bots/Not.An.Id/listing.toml".into()),
    ] {
        assert!(
            found.contains(&(code.into(), file.clone())),
            "{file}: {found:?}"
        );
    }
    let mut map = BTreeMap::new();
    map.insert("bots/../registry.toml".to_owned(), b"x".to_vec());
    assert_eq!(
        RepoState::from_files(map).diagnostics[0].code.as_str(),
        "E-PATH"
    );
}

#[test]
fn media_must_stay_in_the_bot_directory_and_exist() {
    let listing =
        support::registry::LISTING.replace("[source]", "icon = \"../icon.png\"\n\n[source]");
    let found = errors(
        &valid()
            .with(&format!("{BOT}/listing.toml"), &listing)
            .load(),
    );
    assert!(
        found.contains(&("E-PARSE".into(), format!("{BOT}/listing.toml"))),
        "{found:?}"
    );
    let listing = support::registry::LISTING.replace("[source]", "icon = \"icon.png\"\n\n[source]");
    let found = errors(
        &valid()
            .with(&format!("{BOT}/listing.toml"), &listing)
            .load(),
    );
    assert_eq!(found, [("E-MEDIA".into(), format!("{BOT}/listing.toml"))]);
}

#[test]
fn whole_repo_rules() {
    let other = "name = \"Other\"\n\n[[maintainers]]\nlogin = \"o\"\ngithub_id = 5\n\n[[namespaces]]\nname = \"io.github.example\"\ngithub_id = 5\n\n[[keys]]\nid = \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\"\nadded = \"2026-12-01\"\nstatus = \"active\"\n";
    let files = valid()
        .with("publishers/other.toml", other)
        .with(
            &format!("{BOT}/listing.toml"),
            &support::registry::LISTING.replace("MIT OR Apache-2.0", "MIT OR Nonsense-9"),
        )
        .with(
            "collections/picks.toml",
            "title = \"Picks\"\nbots = [\"io.github.example.nope\"]\n",
        );
    let found = errors(&files.load());
    assert!(
        found.contains(&("E-LICENSE".into(), format!("{BOT}/listing.toml"))),
        "{found:?}"
    );
    assert!(
        found.contains(&("E-PARSE".into(), "collections/picks.toml".into())),
        "{found:?}"
    );
    for file in ["publishers/other.toml", "publishers/example.toml"] {
        assert!(
            found.contains(&("E-NAMESPACE-TAKEN".into(), file.into())),
            "{found:?}"
        );
    }
}

#[test]
fn reserved_namespaces_are_official_only() {
    let publisher = support::registry::publisher_toml(&[("publisher-a", "active")])
        .replace("io.github.example\"\ngithub_id = 1000001", "org.zaun\"");
    let found = errors(
        &Files::base("private", None)
            .with("publishers/example.toml", &publisher)
            .load(),
    );
    assert!(found.iter().any(|(c, _)| c == "E-RESERVED"), "{found:?}");
    let official = Files::base("official", None).with("publishers/example.toml", &publisher);
    assert!(
        !errors(&official.load())
            .iter()
            .any(|(c, _)| c == "E-RESERVED")
    );
}

/// The committed examples, under a test registry.toml: only the known gaps remain.
#[test]
fn the_examples_validate_except_their_placeholder_collection() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = RepoState::load(&dir).state.files;
    files.insert(
        "registry.toml".into(),
        support::registry::registry_toml("private").into_bytes(),
    );
    let found = errors(&RepoState::from_files(files));
    let expect: Vec<(String, String)> = vec![
        (
            "E-PARSE".into(),
            "collections/moderation-essentials.toml".into(),
        ),
        (
            "E-PARSE".into(),
            "collections/moderation-essentials.toml".into(),
        ),
    ];
    assert_eq!(found, expect);
}
