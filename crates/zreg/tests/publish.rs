//! `zreg stage`, `build`, `sign` and `verify`: the publish pipeline with local packages and
//! the TEST ONLY registry key.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::{Path, PathBuf};

use common::support::registry::{ASSETS, Files, NOW, package, row};
use common::{
    key_file, packages_dir, public_b64, registry_key_file, s, tmp, write_tree, zreg, zreg_env,
};
use zaun_registry::keys::KeyKind;

const NET: &str = r#","capabilities":{"network":["api.example.org"]}"#;

struct Site {
    dir: PathBuf,
    repo: PathBuf,
    packages: PathBuf,
    key: PathBuf,
}

/// A private registry whose ping bot has 1.0.0 (and 1.1.0 when `both`).
fn new_site(name: &str, both: bool) -> Site {
    let dir = tmp(name);
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", NET),
    );
    let rows = if both {
        format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2))
    } else {
        row("1.0.0", &v1)
    };
    let repo = dir.join("repo");
    write_tree(&Files::base("private", Some(&rows)), &repo);
    let packages = packages_dir(&dir.join("packages"), &[("1.0.0", &v1), ("1.1.0", &v2)]);
    let key = registry_key_file(&dir);
    Site {
        dir,
        repo,
        packages,
        key,
    }
}

fn build(site: &Site, out: &Path, now: u64, previous: Option<&Path>) -> common::Run {
    let now = now.to_string();
    let mut args = vec![
        "--format",
        "json",
        "build",
        "--repo",
        s(&site.repo),
        "--packages",
        s(&site.packages),
        "--asset-base",
        ASSETS,
        "--out",
        s(out),
        "--now",
        &now,
    ];
    match previous {
        Some(p) => args.extend(["--previous", s(p)]),
        None => args.extend(["--first-build", "--live-catalog", "no-live-catalog.json"]),
    }
    zreg(&args)
}

fn sign(site: &Site, out: &Path, now: u64) {
    let now = now.to_string();
    let run = zreg(&[
        "sign",
        "--key",
        s(&site.key),
        s(&out.join("catalog.json")),
        "--now",
        &now,
    ]);
    assert_eq!(run.code, 0, "{run:?}");
}

fn verify(catalog: &Path, now: u64, extra: &[&str]) -> common::Run {
    let now = now.to_string();
    let key = public_b64("registry");
    let mut args = vec![
        "--format",
        "json",
        "verify",
        "--key",
        &key,
        s(catalog),
        "--now",
        &now,
    ];
    args.extend(extra);
    zreg(&args)
}

#[test]
fn build_needs_a_previous_catalog_unless_it_is_the_first() {
    let site = new_site("build-previous", false);
    let out = site.dir.join("out");
    let run = zreg(&[
        "--format",
        "json",
        "build",
        "--repo",
        s(&site.repo),
        "--packages",
        s(&site.packages),
        "--asset-base",
        ASSETS,
        "--out",
        s(&out),
    ]);
    assert_eq!(run.code, 2, "a usage error: {run:?}");
    assert!(run.stdout.contains("--first-build"));
    assert!(!out.exists());
    // Regression: --first-build is refused once a catalog is live at the checked location.
    let live = site.dir.join("live-catalog.json");
    std::fs::write(&live, "{}").unwrap();
    let now = NOW.to_string();
    let refused = zreg(&[
        "--format",
        "json",
        "build",
        "--repo",
        s(&site.repo),
        "--packages",
        s(&site.packages),
        "--asset-base",
        ASSETS,
        "--first-build",
        "--live-catalog",
        s(&live),
        "--out",
        s(&out),
        "--now",
        &now,
    ]);
    assert_eq!(refused.code, 1, "{refused:?}");
    assert_eq!(refused.errors(), ["E-APPEND-ONLY"]);
    assert!(!out.exists());
    let first = build(&site, &out, NOW, None);
    assert_eq!(first.code, 0, "{first:?}");
    assert_eq!(first.json()["serial"], NOW);
    for f in [
        "catalog.json",
        "history/io.github.example.ping.json",
        "bots/io.github.example.ping/README.md",
    ] {
        assert!(out.join(f).is_file(), "{f}");
    }
    let again = build(&site, &out, NOW, None);
    assert_eq!(
        again.code, 2,
        "never writes into a used directory: {again:?}"
    );
}

#[test]
fn sign_and_verify_with_a_file_key_or_the_environment() {
    let site = new_site("sign-verify", true);
    let out = site.dir.join("out");
    assert_eq!(build(&site, &out, NOW, None).code, 0);
    sign(&site, &out, NOW);
    let catalog = out.join("catalog.json");
    let ok = verify(&catalog, NOW + 10, &["--histories"]);
    assert_eq!(ok.code, 0, "{ok:?}");
    assert_eq!(ok.json()["serial"], NOW);
    // The .pub file works as the pinned key too.
    let pub_file = site.dir.join("registry.pub");
    std::fs::write(
        &pub_file,
        zaun_registry::keys::PublicKeyFile::new(
            KeyKind::Registry,
            common::support::zbot::key("registry").public_key(),
        )
        .to_text(),
    )
    .unwrap();
    let now = (NOW + 10).to_string();
    assert_eq!(
        zreg(&["verify", "--key", s(&pub_file), s(&catalog), "--now", &now]).code,
        0
    );

    let armor = std::fs::read_to_string(&site.key).unwrap();
    std::fs::remove_file(out.join("catalog.json.sig")).unwrap();
    let env = zreg_env(
        &["sign", s(&catalog), "--now", &now],
        "ZREG_SIGNING_KEY",
        &armor,
    );
    assert_eq!(env.code, 0, "{env:?}");
    let body = armor.lines().nth(3).unwrap();
    assert!(!env.stdout.contains(body) && !env.stderr.contains(body));
    assert_eq!(verify(&catalog, NOW + 10, &[]).code, 0);

    let publisher = key_file(&site.dir, "publisher-a", KeyKind::Publisher);
    let wrong = zreg(&[
        "--format",
        "json",
        "sign",
        "--key",
        s(&publisher),
        s(&catalog),
        "--now",
        &now,
    ]);
    assert_eq!(wrong.errors(), ["E-KEY-FILE"], "{wrong:?}");
    let other = key_file(&site.dir, "official", KeyKind::Registry);
    let foreign = zreg(&[
        "--format",
        "json",
        "sign",
        "--key",
        s(&other),
        s(&catalog),
        "--now",
        &now,
    ]);
    assert_eq!(foreign.errors(), ["E-CATALOG-REGISTRY"], "{foreign:?}");
    let none = zreg(&["--format", "json", "sign", s(&catalog)]);
    assert_eq!(none.errors(), ["E-KEY-FILE"], "{none:?}");
}

#[test]
fn verify_refuses_tampering_rollback_expiry_and_bad_histories() {
    let site = new_site("verify-refuses", false);
    let (one, two) = (site.dir.join("one"), site.dir.join("two"));
    assert_eq!(build(&site, &one, NOW, None).code, 0);
    sign(&site, &one, NOW);
    let seen = site.dir.join("seen.json");
    let seen_arg = ["--seen", s(&seen)];
    assert_eq!(
        verify(&one.join("catalog.json"), NOW + 10, &seen_arg).code,
        0
    );
    // The next build reads the first as its previous catalog: a higher serial.
    let next = build(&site, &two, NOW + 5, Some(&one));
    assert_eq!(next.code, 0, "{next:?}");
    assert_eq!(next.json()["serial"], NOW + 5);
    sign(&site, &two, NOW + 5);
    assert_eq!(
        verify(&two.join("catalog.json"), NOW + 10, &seen_arg).code,
        0
    );
    let rollback = verify(&one.join("catalog.json"), NOW + 10, &seen_arg);
    assert_eq!(rollback.errors(), ["E-CATALOG-SERIAL"], "{rollback:?}");

    let expired = verify(&two.join("catalog.json"), NOW + 40 * 86_400, &[]);
    assert_eq!(expired.errors(), ["E-CATALOG-EXPIRED"], "{expired:?}");

    let history = two.join("history/io.github.example.ping.json");
    let mut h = std::fs::read(&history).unwrap();
    h.push(b' ');
    std::fs::write(&history, &h).unwrap();
    let bad = verify(&two.join("catalog.json"), NOW + 10, &["--histories"]);
    assert_eq!(bad.errors(), ["E-HISTORY-HASH"], "{bad:?}");

    let catalog = two.join("catalog.json");
    let mut bytes = std::fs::read(&catalog).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x01;
    std::fs::write(&catalog, &bytes).unwrap();
    let tampered = verify(&catalog, NOW + 10, &[]);
    assert_eq!(tampered.code, 1);
    assert_eq!(tampered.errors(), ["E-CATALOG-SIGNATURE"], "{tampered:?}");
}

#[test]
fn stage_fetches_only_what_the_last_catalog_does_not_hold() {
    let site = new_site("stage", true);
    let now = NOW.to_string();
    let all = site.dir.join("stage-all");
    let run = zreg(&[
        "--format",
        "json",
        "stage",
        "--repo",
        s(&site.repo),
        "--out",
        s(&all),
        "--packages-from",
        s(&site.packages),
        "--now",
        &now,
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    let plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(all.join("plan.json")).unwrap()).unwrap();
    let tags: Vec<_> = plan["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["tag"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        tags,
        [
            "io.github.example.ping@1.0.0",
            "io.github.example.ping@1.1.0"
        ]
    );
    assert_eq!(
        plan["releases"][1]["asset"],
        "io.github.example.ping-1.1.0.zbot"
    );
    assert_eq!(plan["releases"][1]["channel"], "stable");
    assert_eq!(
        std::fs::read(all.join("io.github.example.ping-1.1.0.zbot")).unwrap(),
        std::fs::read(site.packages.join("io.github.example.ping-1.1.0.zbot")).unwrap()
    );

    // Publish 1.0.0 only, then stage against that catalog: only 1.1.0 is left.
    let first = new_site("stage-first", false);
    let published = first.dir.join("site");
    assert_eq!(build(&first, &published, NOW, None).code, 0);
    sign(&first, &published, NOW);
    let rest = site.dir.join("stage-rest");
    let run = zreg(&[
        "--format",
        "json",
        "stage",
        "--repo",
        s(&site.repo),
        "--previous",
        s(&published),
        "--out",
        s(&rest),
        "--packages-from",
        s(&site.packages),
        "--now",
        &now,
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    let tags: Vec<_> = run.json()["plan"]["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["version"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(tags, ["1.1.0"]);

    // A publisher file that changed after review is left out; the others are still staged.
    std::fs::copy(
        site.packages.join("io.github.example.ping-1.0.0.zbot"),
        site.packages.join("io.github.example.ping-1.1.0.zbot"),
    )
    .unwrap();
    let changed = site.dir.join("stage-changed");
    let run = zreg(&[
        "--format",
        "json",
        "stage",
        "--repo",
        s(&site.repo),
        "--previous",
        s(&published),
        "--out",
        s(&changed),
        "--packages-from",
        s(&site.packages),
        "--now",
        &now,
    ]);
    // Regression (registry freeze): a never-published release that fails is left out with
    // a warning, and the run still succeeds so the rest is published and re-signed.
    assert_eq!(run.code, 0, "{run:?}");
    assert!(run.errors().is_empty(), "{run:?}");
    assert!(run.stdout.contains("left out, never published"), "{run:?}");
    assert!(run.stdout.contains("E-DIGEST"), "{run:?}");
    assert_eq!(run.json()["plan"]["releases"], serde_json::json!([]));
    // The typed list a workflow reads, instead of matching the message text.
    assert_eq!(
        run.json()["left_out"],
        serde_json::json!(["io.github.example.ping@1.1.0"])
    );
    assert!(changed.join("plan.json").is_file());
    assert!(!changed.join("io.github.example.ping-1.1.0.zbot").exists());
}
