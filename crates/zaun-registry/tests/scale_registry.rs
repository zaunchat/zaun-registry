//! The whole pipeline at 4,000 bots: load, whole-repository validation, build, sign and
//! client verification, timed per phase. Packages are synthetic: one real verified package
//! given each row's identity, since signing 4,000 packages would take minutes in a debug
//! build. Run with `--ignored --nocapture` to see the measurements.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use support::registry::{ASSETS, NOW, package, registry_key, registry_toml};
use zaun_community_protocol::crypto::content_hash;
use zaun_registry::build::{BuildInput, PackageSource, build};
use zaun_registry::package::{PackageLimits, VerifiedPackage, inspect};
use zaun_registry::repo::RepoState;
use zaun_registry::signing::{sign_catalog, verify_catalog};
use zaun_registry::spec::limits::{CATALOG_BYTES_MAX, CATALOG_WARN_BYTES};
use zaun_registry::spec::{AppId, HttpsUrl, ReleaseManifest, ReleaseRow};
use zaun_registry::validate::{RepoContext, check_repo};
use zaun_registry::{Diagnostic, Severity};

const BOTS: usize = 4_000;
const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Synthetic(VerifiedPackage);

impl PackageSource for Synthetic {
    fn package(
        &self,
        app_id: &AppId,
        row: &ReleaseRow,
        _: &HttpsUrl,
    ) -> Result<VerifiedPackage, Diagnostic> {
        let mut p = self.0.clone();
        p.header.app_id = app_id.to_string();
        p.header.version = row.version.to_string();
        (p.sha3, p.size, p.header_hash, p.key) =
            (row.sha3.clone(), row.size, row.header_hash.clone(), row.key);
        p.manifest = ReleaseManifest::from_json(serde_json::json!({
            "app_id": app_id.as_str(), "version": row.version.as_str(), "name": format!("Bot {app_id}"),
            "description": "Keeps a channel tidy: removes spam, welcomes newcomers and answers questions about the rules.",
            "permissions": "65536",
            "capabilities": {"message_content": true, "timers": true, "network": ["api.example.org"]},
            "events": ["messages", "reactions"],
        }))
        .unwrap();
        Ok(p)
    }
}

/// 2,000 publishers with two bots each; each bot has an icon, a README, six commands and
/// two releases.
fn files() -> BTreeMap<String, Vec<u8>> {
    // A distinct key id per publisher (one key belongs to one publisher).
    let key_of = |i: usize| {
        zaun_community_protocol::b64::encode(&content_hash(format!("scale/{i}").as_bytes()))
    };
    let icon = std::fs::read(support::fixtures_dir().join("valid/media/icon.png")).unwrap();
    let mut f = BTreeMap::from([(
        "registry.toml".to_owned(),
        registry_toml("private").into_bytes(),
    )]);
    for i in 0..BOTS / 2 {
        let key = key_of(i);
        let p = format!(
            "name = \"Publisher {i}\"\n\n[[maintainers]]\nlogin = \"p{i}\"\ngithub_id = {}\n\n[[namespaces]]\nname = \"io.github.p{i}\"\ngithub_id = {}\n\n[[keys]]\nid = \"{key}\"\nadded = \"2026-12-01\"\nstatus = \"active\"\n",
            i + 10,
            i + 10
        );
        f.insert(format!("publishers/p{i}.toml"), p.into_bytes());
    }
    for b in 0..BOTS {
        let (o, dir) = (b / 2, format!("bots/io.github.p{}.bot{b}", b / 2));
        let key = key_of(o);
        let mut listing = format!(
            "publisher = \"p{o}\"\nsummary = \"Keeps the channel tidy and welcomes people who join.\"\ncategories = [\"utility\", \"moderation\"]\ntags = [\"spam\", \"welcome\", \"rules\"]\nlicense = \"MIT\"\nicon = \"icon.png\"\n\n[source]\nrepo = \"https://github.com/p{o}/bot{b}\"\n\n[links]\nsupport = \"https://github.com/p{o}/bot{b}/issues\"\n"
        );
        for c in 0..6 {
            listing.push_str(&format!("\n[[commands]]\nname = \"cmd{c}\"\ndescription = \"Does thing {c} for whoever asks.\"\n"));
        }
        f.insert(format!("{dir}/listing.toml"), listing.into_bytes());
        f.insert(
            format!("{dir}/README.md"),
            format!("# Bot {b}\n\nKeeps things tidy.\n").into_bytes(),
        );
        f.insert(format!("{dir}/icon.png"), icon.clone());
        let mut rows = String::new();
        for v in ["1.0.0", "1.1.0"] {
            rows.push_str(&format!("[[release]]\nversion = \"{v}\"\nchannel = \"stable\"\nurl = \"https://github.com/p{o}/bot{b}/releases/download/v{v}/x.zbot\"\nsha3 = \"{HEX}\"\nheader_hash = \"{HEX}\"\nsize = 4096\nkey = \"{key}\"\nsource_rev = \"{}\"\nrepo_id = {b}\ndate = \"2026-12-02\"\nchangelog = \"Fixes and small improvements.\"\n\n", &HEX[..40]));
        }
        f.insert(format!("{dir}/releases.toml"), rows.into_bytes());
    }
    f
}

#[allow(clippy::disallowed_methods)] // wall-clock timing of the phases, for the report only
fn timed<T>(label: &str, log: &mut Vec<(String, Duration)>, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    log.push((label.to_owned(), start.elapsed()));
    out
}

#[test]
#[ignore = "about 32 s in a debug build (over the 30 s budget); run with --ignored --nocapture"]
fn four_thousand_bots_through_the_whole_pipeline() {
    let mut log = Vec::new();
    let input = timed("generate", &mut log, files);
    let input_bytes: usize = input.values().map(Vec::len).sum();
    let loaded = timed("load", &mut log, || RepoState::from_files(input));
    assert!(
        loaded.diagnostics.is_empty(),
        "{:?}",
        &loaded.diagnostics[..1]
    );
    let checked = timed("check_repo", &mut log, || {
        check_repo(&loaded.state, &RepoContext::default())
    });
    assert!(
        checked.iter().all(|d| d.severity != Severity::Error),
        "{:?}",
        checked.iter().find(|d| d.severity == Severity::Error)
    );
    let source = Synthetic(
        inspect(
            &package("1.0.0", "publisher-a", ""),
            &PackageLimits::default(),
        )
        .unwrap(),
    );
    let base: HttpsUrl = ASSETS.parse().unwrap();
    let out = timed("build", &mut log, || {
        build(&BuildInput {
            repo: &loaded.state,
            packages: &source,
            asset_base: &base,
            now: NOW,
            previous: None,
            fetch: None,
        })
        .unwrap()
    });
    let sig = timed("sign", &mut log, || {
        sign_catalog(
            &support::registry::registry_file("registry"),
            &out.catalog_json,
        )
        .unwrap()
    });
    let pinned = zaun_registry::spec::RegistryKey(registry_key().public_key());
    let verified = timed("verify", &mut log, || {
        verify_catalog(&pinned, &out.catalog_json, &sig, NOW, None).unwrap()
    });
    let size = out.catalog_json.len();
    let histories: usize = out.histories.values().map(Vec::len).sum();
    let files: usize = out.files.values().map(Vec::len).sum();
    println!(
        "bots {BOTS}; repository input {input_bytes} bytes in {} files",
        loaded.state.files.len()
    );
    println!(
        "catalog.json {size} bytes ({:.2} MiB, {} bytes per bot)",
        size as f64 / 1_048_576.0,
        size / BOTS
    );
    println!(
        "history files {histories} bytes; published bot files {files} bytes; signature {} chars",
        sig.len()
    );
    for (label, d) in &log {
        println!("  {label:<10} {:>8.2} s", d.as_secs_f64());
    }
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("scale-catalog.json"),
        &out.catalog_json,
    )
    .unwrap();
    assert_eq!(verified.catalog.bots.len(), BOTS);
    assert!(size <= CATALOG_BYTES_MAX, "catalog.json is {size} bytes");
    let warned = out
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning && d.code.as_str() == "E-LIMIT")
        .count();
    assert_eq!(
        warned,
        usize::from(size > CATALOG_WARN_BYTES),
        "{:?}",
        out.diagnostics
    );
    assert!(
        out.diagnostics
            .iter()
            .all(|d| d.severity != Severity::Error)
    );
}
