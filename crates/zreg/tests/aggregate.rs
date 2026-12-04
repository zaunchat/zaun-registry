//! `zreg aggregate`: verified catalogs in, the marketplace's data out. One private registry
//! is built once per test; each source is that build with its catalog's registry id and
//! profile rewritten and re-signed with another TEST ONLY key, so history hashes stay valid.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use std::path::{Path, PathBuf};

use common::support::registry::{ASSETS, Files, NOW, key_id, package, registry_file, row};
use common::{packages_dir, public_b64, s, tmp, write_tree, zreg};
use serde_json::Value;
use zaun_registry::signing::sign_catalog;

const APP: &str = "io.github.example.ping";
const LATER: u64 = NOW + 60;

/// A built, signed private registry in `dir/built` (catalog.json, history/, bots/).
fn built(dir: &Path) -> PathBuf {
    let v1 = package("1.0.0", "publisher-a", "");
    let repo = dir.join("repo");
    write_tree(&Files::base("private", Some(&row("1.0.0", &v1))), &repo);
    let packages = packages_dir(&dir.join("packages"), &[("1.0.0", &v1)]);
    let out = dir.join("built");
    let now = NOW.to_string();
    let run = zreg(&[
        "--format",
        "json",
        "build",
        "--repo",
        s(&repo),
        "--packages",
        s(&packages),
        "--asset-base",
        ASSETS,
        "--out",
        s(&out),
        "--now",
        &now,
        "--first-build",
        "--live-catalog",
        "no-live-catalog.json",
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    out
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of `built` as registry `key` (a TEST ONLY key name) with `profile`, after `edit`.
/// Returns its catalog path.
fn source(
    built: &Path,
    dir: &Path,
    key: &str,
    profile: &str,
    edit: impl Fn(&mut Value),
) -> PathBuf {
    let root = dir.join(key);
    copy_dir(built, &root);
    let path = root.join("catalog.json");
    let mut catalog: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    catalog["registry"]["id"] = Value::String(key_id(key).to_string());
    catalog["registry"]["profile"] = Value::String(profile.to_owned());
    edit(&mut catalog);
    let bytes = serde_json::to_vec(&catalog).unwrap();
    let sig = sign_catalog(&registry_file(key), &bytes).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    std::fs::write(root.join("catalog.json.sig"), sig).unwrap();
    path
}

fn arg(name: &str, catalog: &Path, key: &str) -> String {
    format!("{name}={}#{}", s(catalog), public_b64(key))
}

fn aggregate(sources: &[String], extra: &[&str], out: &Path, now: u64) -> common::Run {
    let now = now.to_string();
    let mut args = vec![
        "--format",
        "json",
        "aggregate",
        "--out",
        s(out),
        "--now",
        &now,
    ];
    for src in sources {
        args.extend(["--source", src]);
    }
    args.extend(extra);
    zreg(&args)
}

fn read(out: &Path, rel: &str) -> Value {
    serde_json::from_slice(&std::fs::read(out.join(rel)).unwrap()).unwrap()
}

fn warnings(run: &common::Run) -> Vec<String> {
    run.json()["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "warning")
        .map(|d| d["code"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn good_sources_are_verified_and_written() {
    let dir = tmp("aggregate-good");
    let b = built(&dir);
    let official = source(&b, &dir, "official", "official", |_| {});
    let out = dir.join("out");
    let run = aggregate(
        &[arg("official", &official, "official")],
        &["--kind", "official=official"],
        &out,
        LATER,
    );
    assert_eq!(run.code, 0, "{run:?}");
    assert!(warnings(&run).is_empty(), "{run:?}");
    let bots = read(&out, "bots.json");
    assert_eq!(bots[0]["appId"], APP);
    assert_eq!(bots[0]["origin"], "official");
    assert_eq!(bots[0]["trust"]["origin"], "official");
    assert_eq!(
        bots[0]["trust"]["namespace"]["namespace"],
        "io.github.example"
    );
    assert!(bots[0]["trust"].get("integrity").is_none());
    let detail = read(&out, &format!("bots/{APP}.json"));
    assert_eq!(detail["readme"], "# Ping\n");
    assert_eq!(detail["releases"][0]["release"]["version"], "1.0.0");
    let id = key_id("official").to_string();
    let readme = out.join(format!("media/{id}/{APP}/README.md"));
    assert_eq!(std::fs::read_to_string(readme).unwrap(), "# Ping\n");
    let manifest = read(&out, "manifest.json");
    assert!(
        manifest["generatedBy"]
            .as_str()
            .unwrap()
            .starts_with("zreg aggregate")
    );
    assert_eq!(manifest["sources"][0]["registryId"], id.as_str());
    assert_eq!(read(&out, "registries.json")[0]["bots"], 1);
    // The pinned key, so the site can print a host's `[[bots.registry]] key`.
    assert_eq!(
        read(&out, "registries.json")[0]["key"],
        public_b64("official").as_str()
    );
    // The earliest listed release date, for "newest bots" without reading every detail.
    assert_eq!(
        bots[0]["firstReleased"],
        detail["releases"][0]["release"]["date"]
    );
    assert_eq!(detail["summary"]["firstReleased"], bots[0]["firstReleased"]);
    // A second run replaces its own output.
    let again = aggregate(&[arg("official", &official, "official")], &[], &out, LATER);
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(read(&out, "bots.json")[0]["origin"], "third_party");
}

#[test]
fn a_tampered_file_refuses_the_run_and_writes_nothing() {
    let dir = tmp("aggregate-tampered");
    let b = built(&dir);
    let community = source(&b, &dir, "community", "community", |_| {});
    let readme = dir.join(format!("community/bots/{APP}/README.md"));
    let out = dir.join("out");
    // Same size, other bytes; then longer than the catalog says.
    for (text, code) in [("# Pong\n", "E-DIGEST"), ("# Pinged\n", "E-LIMIT")] {
        std::fs::write(&readme, text).unwrap();
        let run = aggregate(
            &[arg("community", &community, "community")],
            &[],
            &out,
            LATER,
        );
        assert_eq!(run.code, 1, "{run:?}");
        assert_eq!(run.errors(), [code]);
        assert!(!out.exists());
    }
    // A tampered history file too.
    std::fs::copy(
        b.join(format!("bots/{APP}/README.md")),
        dir.join(format!("community/bots/{APP}/README.md")),
    )
    .unwrap();
    std::fs::write(dir.join(format!("community/history/{APP}.json")), "{}").unwrap();
    let run = aggregate(
        &[arg("community", &community, "community")],
        &[],
        &out,
        LATER,
    );
    assert_eq!(run.errors(), ["E-HISTORY-HASH"]);
    assert!(!out.exists());
}

#[test]
fn a_wrong_key_is_refused() {
    let dir = tmp("aggregate-wrong-key");
    let b = built(&dir);
    let official = source(&b, &dir, "official", "official", |_| {});
    let out = dir.join("out");
    let run = aggregate(&[arg("official", &official, "community")], &[], &out, LATER);
    assert_eq!(run.code, 1, "{run:?}");
    assert_eq!(run.errors(), ["E-CATALOG-SIGNATURE"]);
    assert!(!out.exists());
}

#[test]
fn an_expired_catalog_is_refused_unless_allowed() {
    let dir = tmp("aggregate-expired");
    let b = built(&dir);
    let community = source(&b, &dir, "community", "community", |_| {});
    let expires = read(&dir.join("community"), "catalog.json")["expires"]
        .as_u64()
        .unwrap();
    let out = dir.join("out");
    let src = [arg("community", &community, "community")];
    let run = aggregate(&src, &[], &out, expires);
    assert_eq!(run.code, 1, "{run:?}");
    assert_eq!(run.errors(), ["E-CATALOG-EXPIRED"]);
    assert!(run.stdout.contains("demo-registry.sh"), "{run:?}");
    assert!(!out.exists());
    let run = aggregate(&src, &["--allow-expired"], &out, expires);
    assert_eq!(run.code, 0, "{run:?}");
    assert!(warnings(&run).contains(&"E-CATALOG-EXPIRED".to_owned()));
    assert_eq!(read(&out, "registries.json")[0]["expired"], true);
}

#[test]
fn a_profile_the_operator_did_not_label_is_third_party() {
    let dir = tmp("aggregate-profile");
    let b = built(&dir);
    let claims = source(&b, &dir, "official", "official", |_| {});
    let community = source(&b, &dir, "community", "community", |_| {});
    let out = dir.join("out");
    // Labelled community, but the catalog says official; and unlabelled community.
    let run = aggregate(
        &[
            arg("acme", &claims, "official"),
            arg("other", &community, "community"),
        ],
        &["--kind", "acme=community"],
        &out,
        LATER,
    );
    assert_eq!(run.code, 0, "{run:?}");
    let w = warnings(&run);
    assert_eq!(
        w.iter().filter(|c| *c == "E-CATALOG-REGISTRY").count(),
        2,
        "{run:?}"
    );
    let regs = read(&out, "registries.json");
    assert_eq!(regs[0]["origin"], "third_party");
    assert_eq!(regs[0]["label"], "community");
    assert_eq!(regs[0]["profile"], "official");
    assert_eq!(regs[1]["origin"], "third_party");
    assert_eq!(read(&out, "bots.json")[0]["registry"]["source"], "acme");
}

#[test]
fn a_community_bot_also_in_the_official_catalog_is_dropped() {
    let dir = tmp("aggregate-duplicate");
    let b = built(&dir);
    let official = source(&b, &dir, "official", "official", |_| {});
    let community = source(&b, &dir, "community", "community", |_| {});
    let out = dir.join("out");
    // Community first on the command line: official still wins.
    let run = aggregate(
        &[
            arg("community", &community, "community"),
            arg("official", &official, "official"),
        ],
        &[
            "--kind",
            "official=official",
            "--kind",
            "community=community",
        ],
        &out,
        LATER,
    );
    assert_eq!(run.code, 0, "{run:?}");
    assert_eq!(warnings(&run), ["E-OFFICIAL-CONFLICT"], "{run:?}");
    let bots = read(&out, "bots.json");
    assert_eq!(bots.as_array().unwrap().len(), 1);
    assert_eq!(bots[0]["origin"], "official");
    let regs = read(&out, "registries.json");
    assert_eq!(regs[0]["source"], "community");
    assert_eq!(regs[0]["bots"], 0);
    let community_media = out.join(format!("media/{}", key_id("community")));
    assert!(!community_media.exists());
}

#[test]
fn path_traversal_in_a_signed_catalog_is_refused() {
    let dir = tmp("aggregate-traversal");
    let b = built(&dir);
    let out = dir.join("out");
    for (i, path) in ["../../escape.md", "/etc/passwd.png", "a/../../x.png"]
        .iter()
        .enumerate()
    {
        let key = if i % 2 == 0 { "official" } else { "community" };
        let evil = source(&b, &dir.join(i.to_string()), key, "private", |c| {
            c["bots"][0]["files"][0]["path"] = Value::String((*path).to_owned());
        });
        let run = aggregate(&[arg("evil", &evil, key)], &[], &out, LATER);
        assert_eq!(run.code, 1, "{path}: {run:?}");
        assert_eq!(run.errors(), ["E-PARSE"], "{path}: {run:?}");
        assert!(!out.exists());
    }
    assert!(!dir.join("escape.md").exists());
}

#[test]
fn arguments_are_checked() {
    let dir = tmp("aggregate-args");
    let out = dir.join("out");
    let key = public_b64("official");
    for (args, says) in [
        (vec!["--source", "x=c.json"], "add the pinned key"),
        (vec!["--source", "X=c.json#k"], "the name must be"),
        (vec!["--kind", "x=official"], "names no --source"),
        (
            vec![
                "--source",
                &format!("a=a.json#{key}"),
                "--source",
                &format!("b=b.json#{key}"),
            ],
            "same key",
        ),
    ] {
        let mut all = vec!["aggregate", "--out", s(&out)];
        all.extend(args);
        let run = zreg(&all);
        assert_eq!(run.code, 2, "{run:?}");
        assert!(run.stderr.contains(says), "{says}: {run:?}");
    }
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("keep.txt"), "mine").unwrap();
    let run = zreg(&["aggregate", "--out", s(&out)]);
    assert_eq!(run.code, 2, "{run:?}");
    assert!(out.join("keep.txt").exists());
}

#[test]
fn no_sources_write_an_empty_dataset() {
    let dir = tmp("aggregate-empty");
    let out = dir.join("out");
    let run = aggregate(&[], &[], &out, LATER);
    assert_eq!(run.code, 0, "{run:?}");
    assert_eq!(read(&out, "bots.json"), serde_json::json!([]));
    assert_eq!(read(&out, "registries.json"), serde_json::json!([]));
}

#[test]
fn an_official_bot_with_nothing_to_install_still_keeps_its_app_id() {
    let dir = tmp("aggregate-official-yanked");
    let b = built(&dir);
    let official = source(&b, &dir, "official", "official", |c| {
        c["bots"][0]["latest"] = serde_json::json!({});
    });
    let community = source(&b, &dir, "community", "community", |_| {});
    let out = dir.join("out");
    let run = aggregate(
        &[
            arg("official", &official, "official"),
            arg("community", &community, "community"),
        ],
        &[
            "--kind",
            "official=official",
            "--kind",
            "community=community",
        ],
        &out,
        LATER,
    );
    assert_eq!(run.code, 0, "{run:?}");
    let mut w = warnings(&run);
    w.sort();
    assert_eq!(w, ["E-OFFICIAL-CONFLICT", "E-YANKED"], "{run:?}");
    assert_eq!(read(&out, "bots.json"), serde_json::json!([]));
}
