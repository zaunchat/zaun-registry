//! `zreg validate`: the whole tree, a community registry against the official catalog, and
//! the frozen state when that catalog has expired.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::{Path, PathBuf};

use common::support::registry::{ASSETS, BOT, Files, NOW, official_registry_toml, package, row};
use common::{packages_dir, public_b64, s, tmp, write_tree, zreg};
use zaun_registry::keys::KeyKind;

/// Builds and signs the official registry's catalog in `dir` (with the ping bot when
/// `with_bot`), as the official registry's own zreg would. Returns catalog.json.
fn official_catalog(dir: &Path, with_bot: bool) -> PathBuf {
    let v1 = package("1.0.0", "publisher-a", "");
    let rows = with_bot.then(|| row("1.0.0", &v1));
    let files =
        Files::base("official", rows.as_deref()).with("registry.toml", &official_registry_toml());
    let repo = dir.join("official-repo");
    write_tree(&files, &repo);
    let pkgs = packages_dir(&dir.join("official-assets"), &[("1.0.0", &v1)]);
    let out = dir.join("official-site");
    let now = NOW.to_string();
    let b = zreg(&[
        "build",
        "--repo",
        s(&repo),
        "--packages",
        s(&pkgs),
        "--asset-base",
        ASSETS,
        "--first-build",
        "--live-catalog",
        "no-live-catalog.json",
        "--out",
        s(&out),
        "--now",
        &now,
    ]);
    assert_eq!(b.code, 0, "{b:?}");
    let key = common::key_file(dir, "official", KeyKind::Registry);
    let catalog = out.join("catalog.json");
    let signed = zreg(&["sign", "--key", s(&key), s(&catalog), "--now", &now]);
    assert_eq!(signed.code, 0, "{signed:?}");
    catalog
}

#[test]
fn a_valid_tree_passes_and_a_broken_one_is_refused() {
    let dir = tmp("validate-full");
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1)));
    write_tree(&files, &dir.join("ok"));
    let ok = zreg(&["--format", "json", "validate", "--repo", s(&dir.join("ok"))]);
    assert_eq!(ok.code, 0, "{ok:?}");
    assert_eq!(ok.json()["bots"], 1);
    write_tree(
        &files.without(&format!("{BOT}/README.md")),
        &dir.join("broken"),
    );
    let bad = zreg(&["validate", "--repo", s(&dir.join("broken"))]);
    assert_eq!(bad.code, 1, "{bad:?}");
    assert!(
        bad.stderr
            .contains("error[E-README] bots/io.github.example.ping"),
        "{}",
        bad.stderr
    );
    assert_eq!(
        zreg(&["validate", "--repo", s(&dir.join("missing"))]).code,
        2
    );
}

#[test]
fn a_community_registry_checks_app_ids_against_the_official_catalog() {
    let dir = tmp("validate-community");
    let v1 = package("1.0.0", "publisher-a", "");
    write_tree(
        &Files::base("community", Some(&row("1.0.0", &v1))),
        &dir.join("repo"),
    );
    let repo = dir.join("repo");
    let now = (NOW + 60).to_string();
    let empty = official_catalog(&dir.join("empty"), false);
    let ok = zreg(&[
        "validate",
        "--repo",
        s(&repo),
        "--official",
        s(&empty),
        "--now",
        &now,
    ]);
    assert_eq!(ok.code, 0, "{ok:?}");
    // --official-key may only confirm the key registry.toml pins.
    let key = public_b64("official");
    let confirmed = zreg(&[
        "validate",
        "--repo",
        s(&repo),
        "--official",
        s(&empty),
        "--official-key",
        &key,
        "--now",
        &now,
    ]);
    assert_eq!(confirmed.code, 0, "{confirmed:?}");
    let other = public_b64("publisher-b");
    let wrong = zreg(&[
        "--format",
        "json",
        "validate",
        "--repo",
        s(&repo),
        "--official",
        s(&empty),
        "--official-key",
        &other,
        "--now",
        &now,
    ]);
    assert!(
        wrong.errors().contains(&"E-CATALOG-REGISTRY".to_owned()),
        "{wrong:?}"
    );

    let taken = official_catalog(&dir.join("taken"), true);
    let clash = zreg(&[
        "--format",
        "json",
        "validate",
        "--repo",
        s(&repo),
        "--official",
        s(&taken),
        "--now",
        &now,
    ]);
    assert_eq!(clash.code, 1);
    assert_eq!(clash.errors(), ["E-OFFICIAL-CONFLICT"], "{clash:?}");
}

#[test]
fn an_expired_official_catalog_freezes_validation_and_publishing_loudly() {
    let dir = tmp("validate-frozen");
    let v1 = package("1.0.0", "publisher-a", "");
    let repo = dir.join("repo");
    write_tree(&Files::base("community", Some(&row("1.0.0", &v1))), &repo);
    let official = official_catalog(&dir.join("o"), false);
    let later = (NOW + 31 * 86_400).to_string();
    let run = zreg(&[
        "validate",
        "--repo",
        s(&repo),
        "--official",
        s(&official),
        "--now",
        &later,
    ]);
    assert_eq!(run.code, 1, "{run:?}");
    assert!(
        run.stderr
            .contains("error[E-CATALOG-EXPIRED] registry.toml"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr
            .contains("frozen until the official registry re-signs its catalog"),
        "{}",
        run.stderr
    );
    // Publishing stops the same way, before any package is fetched.
    let pkgs = packages_dir(&dir.join("assets"), &[("1.0.0", &v1)]);
    for cmd in [
        vec![
            "build",
            "--repo",
            s(&repo),
            "--packages",
            s(&pkgs),
            "--asset-base",
            ASSETS,
            "--first-build",
        ],
        vec!["stage", "--repo", s(&repo), "--packages-from", s(&pkgs)],
    ] {
        let out = dir.join(format!("out-{}", cmd[0]));
        let mut args = cmd.clone();
        args.extend([
            "--out",
            s(&out),
            "--official",
            s(&official),
            "--now",
            &later,
        ]);
        let run = zreg(&args);
        assert_eq!(run.code, 1, "{run:?}");
        assert!(
            run.stderr
                .contains("frozen until the official registry re-signs"),
            "{}",
            run.stderr
        );
        assert!(!out.exists(), "nothing is written");
    }
}

/// A README a stricter rule now refuses, published by an older zreg, does not stop the next
/// publish run (`--previous`): its errors become warnings until the README next changes.
#[test]
fn a_published_readme_does_not_block_publishing() {
    let dir = tmp("validate-previous");
    let v1 = package("1.0.0", "publisher-a", "");
    let readme = format!("{BOT}/README.md");
    let old = Files::base("private", Some(&row("1.0.0", &v1))).with(&readme, "# Ping \u{202e}x\n");
    let repo = dir.join("repo");
    write_tree(&old, &repo);
    let pkgs = packages_dir(&dir.join("assets"), &[("1.0.0", &v1)]);
    let site = dir.join("site");
    let now = NOW.to_string();
    let b = zreg(&[
        "build",
        "--repo",
        s(&repo),
        "--packages",
        s(&pkgs),
        "--asset-base",
        ASSETS,
        "--first-build",
        "--live-catalog",
        "no-live-catalog.json",
        "--out",
        s(&site),
        "--now",
        &now,
    ]);
    assert_eq!(b.code, 0, "{b:?}");
    let key = common::key_file(&dir, "registry", KeyKind::Registry);
    let signed = zreg(&[
        "sign",
        "--key",
        s(&key),
        s(&site.join("catalog.json")),
        "--now",
        &now,
    ]);
    assert_eq!(signed.code, 0, "{signed:?}");
    let validate = |repo: &Path, previous: bool| {
        let mut args = vec![
            "--format",
            "json",
            "validate",
            "--repo",
            s(repo),
            "--now",
            &now,
        ];
        if previous {
            args.extend(["--previous", s(&site)]);
        }
        zreg(&args)
    };
    // Without the published catalog, the README is an error.
    assert_eq!(validate(&repo, false).code, 1);
    // With it, the unchanged README is a warning that says why.
    let run = validate(&repo, true);
    assert_eq!(run.code, 0, "{run:?}");
    let d = &run.json()["diagnostics"];
    assert!(
        d.as_array().unwrap().iter().any(|d| d["code"] == "E-README"
            && d["severity"] == "warning"
            && d["message"]
                .as_str()
                .unwrap()
                .contains("published unchanged")),
        "{d}"
    );
    // A changed README is checked in full again.
    let changed = dir.join("changed");
    write_tree(&old.with(&readme, "# Ping \u{202e}y\n"), &changed);
    assert_eq!(validate(&changed, true).code, 1);
    // A catalog that does not verify with registry.toml's key is refused.
    std::fs::write(site.join("catalog.json.sig"), "zaun-sig-v1 x\n").unwrap();
    let bad = validate(&repo, true);
    assert_eq!(bad.code, 1, "{bad:?}");
    assert!(
        bad.json()["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["message"]
                .as_str()
                .unwrap()
                .starts_with("previous catalog")),
        "{bad:?}"
    );
}
