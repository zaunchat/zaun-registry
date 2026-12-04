//! A registry of 4,000 bots: the build stays deterministic, reads back as a client would,
//! and warns once `catalog.json` is over 8 MiB (the trigger for sharding).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use support::registry::{ASSETS, NOW, key_id, package, registry_toml};
use zaun_registry::build::{BuildInput, BuildOutput, PackageSource, build};
use zaun_registry::package::{PackageLimits, VerifiedPackage, inspect};
use zaun_registry::repo::RepoState;
use zaun_registry::spec::limits::{CATALOG_BYTES_MAX, CATALOG_WARN_BYTES};
use zaun_registry::spec::{AppId, HttpsUrl, ReleaseManifest, ReleaseRow};
use zaun_registry::{Diagnostic, ErrorCode, Severity};

const BOTS: usize = 4_000;
const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Gives every row a package made from one real verified package, with the row's identity:
/// signing 4,000 packages would take minutes in a debug build.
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
        let manifest = serde_json::json!({
            "app_id": app_id.as_str(), "version": row.version.as_str(), "name": format!("Bot {app_id}"),
            "description": "Keeps a channel tidy: removes spam, welcomes newcomers and answers questions about the rules. ".repeat(3).trim_end(),
            "permissions": "65536",
            "capabilities": {"message_content": true, "timers": true, "network": ["api.example.org", "cdn.example.org"]},
            "events": ["messages", "reactions"],
        });
        p.manifest = ReleaseManifest::from_json(manifest).unwrap();
        Ok(p)
    }
}

fn files() -> BTreeMap<String, Vec<u8>> {
    let key = key_id("publisher-a");
    let mut files = BTreeMap::new();
    files.insert(
        "registry.toml".to_owned(),
        registry_toml("private").into_bytes(),
    );
    for i in 0..BOTS / 2 {
        let p = format!(
            "name = \"Publisher {i}\"\ndescription = \"Bots for communities of every size.\"\n\n[[maintainers]]\nlogin = \"p{i}\"\ngithub_id = {}\n\n[[namespaces]]\nname = \"io.github.p{i}\"\ngithub_id = {}\n\n[[keys]]\nid = \"{key}\"\nadded = \"2026-12-01\"\nstatus = \"active\"\n",
            i + 10,
            i + 10
        );
        files.insert(format!("publishers/p{i}.toml"), p.into_bytes());
    }
    for b in 0..BOTS {
        let (owner, dir) = (b / 2, format!("bots/io.github.p{}.bot{b}", b / 2));
        let mut listing = format!(
            "publisher = \"p{owner}\"\nsummary = \"{}\"\ncategories = [\"utility\", \"moderation\", \"community\"]\ntags = [\"spam\", \"welcome\", \"rules\", \"tidy\", \"faq\", \"roles\", \"logs\", \"mod\"]\nlicense = \"MIT OR Apache-2.0\"\n\n[source]\nrepo = \"https://github.com/p{owner}/bot{b}\"\n\n[links]\nhomepage = \"https://p{owner}.github.io/bot{b}\"\ndocs = \"https://github.com/p{owner}/bot{b}#readme\"\nsupport = \"https://github.com/p{owner}/bot{b}/issues\"\n\n[why]\nSEND_MESSAGES = \"To answer in the channel where you ask.\"\nnetwork = \"Fetches spam lists from api.example.org.\"\n",
            "Keeps the channel tidy and welcomes people. "
                .repeat(3)
                .trim_end()
        );
        for c in 0..6 {
            let _ = write!(
                listing,
                "\n[[commands]]\nname = \"cmd{c}\"\ndescription = \"Does the thing number {c} for the people who ask.\"\n"
            );
        }
        files.insert(format!("{dir}/listing.toml"), listing.into_bytes());
        files.insert(format!("{dir}/README.md"), b"# Bot\n".to_vec());
        let rows = format!(
            "[[release]]\nversion = \"1.0.0\"\nchannel = \"stable\"\nurl = \"https://github.com/p{owner}/bot{b}/releases/download/v1.0.0/x.zbot\"\nsha3 = \"{HEX}\"\nheader_hash = \"{HEX}\"\nsize = 4096\nkey = \"{key}\"\nsource_rev = \"{}\"\nrepo_id = {b}\ndate = \"2026-12-02\"\nchangelog = \"First release.\"\n",
            &HEX[..40]
        );
        files.insert(format!("{dir}/releases.toml"), rows.into_bytes());
    }
    files
}

fn run(repo: &RepoState, source: &Synthetic) -> BuildOutput {
    let base: HttpsUrl = ASSETS.parse().unwrap();
    build(&BuildInput {
        repo,
        packages: source,
        asset_base: &base,
        now: NOW,
        previous: None,
        fetch: None,
    })
    .unwrap()
}

#[test]
fn four_thousand_bots_build_deterministically_and_warn_over_8_mib() {
    let loaded = RepoState::from_files(files());
    assert!(
        loaded.diagnostics.is_empty(),
        "{:?}",
        &loaded.diagnostics[..1]
    );
    let source = Synthetic(
        inspect(
            &package("1.0.0", "publisher-a", ""),
            &PackageLimits::default(),
        )
        .unwrap(),
    );
    let out = run(&loaded.state, &source);
    let size = out.catalog_json.len();
    assert_eq!(out.catalog.bots.len(), BOTS);
    assert_eq!(out.histories.len(), BOTS);
    assert!(
        size > CATALOG_WARN_BYTES && size <= CATALOG_BYTES_MAX,
        "catalog.json is {size} bytes"
    );
    let warned = out
        .diagnostics
        .iter()
        .filter(|d| d.code == ErrorCode::Limit && d.severity == Severity::Warning);
    assert_eq!(warned.count(), 1, "{:?}", out.diagnostics);
    assert_eq!(run(&loaded.state, &source).catalog_json, out.catalog_json);
}
