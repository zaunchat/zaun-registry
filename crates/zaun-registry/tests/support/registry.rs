//! A small synthetic registry for validation and build tests: files in memory (or on disk),
//! signed packages served by a `MockFetch`, and scripted GitHub answers. TEST ONLY keys.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zaun_community_protocol::b64;
use zaun_community_protocol::crypto::{SecretKey, content_hash};
use zaun_registry::fetch::{MockFetch, MockReply};
use zaun_registry::package::{PackageLimits, inspect};
use zaun_registry::repo::{Loaded, RepoState};
use zaun_registry::spec::KeyId;
use zaun_registry::validate::{Account, Label, MockGitHub, PrEvent};

use super::zbot::{APP_ID, Parts, key, manifest};

/// The publisher's maintainer (login `example`).
pub const AUTHOR: u64 = 1_000_001;
/// A registry maintainer.
pub const ADMIN: u64 = 9;
/// A second registry maintainer, who reviews changes the first one opens.
pub const REVIEWER: u64 = 8;
/// Someone with no role.
pub const STRANGER: u64 = 2_000_002;
/// The source repository's numeric id.
pub const REPO_ID: u64 = 812_345_678;
/// Now, for builds (2026-12-04).
pub const NOW: u64 = 1_796_400_000;
/// The registry's own release assets.
pub const ASSETS: &str = "https://github.com/zaunchat/community-bots/releases/download";
/// The bot's directory.
pub const BOT: &str = "bots/io.github.example.ping";

/// The registry signing key (TEST ONLY).
pub fn registry_key() -> SecretKey {
    key("registry")
}

/// The test key `name` as a registry key file, for [`zaun_registry::signing::sign_catalog`].
pub fn registry_file(name: &str) -> zaun_registry::keys::SecretKeyFile {
    zaun_registry::keys::SecretKeyFile::new(zaun_registry::keys::KeyKind::Registry, key(name))
}

/// The key id of the test key `name`.
pub fn key_id(name: &str) -> KeyId {
    KeyId::of(&key(name).public_key())
}

pub fn registry_toml(profile: &str) -> String {
    let pk = b64::encode(registry_key().public_key().as_bytes());
    let official = if profile == "community" {
        let ok = b64::encode(key("official").public_key().as_bytes());
        format!(
            "\n[policy.official]\ncatalog_url = \"https://zaunchat.github.io/official-bots/catalog.json\"\nkey = \"{ok}\"\n"
        )
    } else {
        String::new()
    };
    format!(
        "spec = 1\nname = \"Test Bots\"\nprofile = \"{profile}\"\nkey = \"{pk}\"\ncatalog_url = \"https://zaunchat.github.io/community-bots/catalog.json\"\n{official}"
    )
}

/// `publishers/example.toml` with the given `(key name, status)` rows.
pub fn publisher_toml(keys: &[(&str, &str)]) -> String {
    let mut out = "name = \"Example\"\n\n[[maintainers]]\nlogin = \"example\"\ngithub_id = 1000001\n\n[[namespaces]]\nname = \"io.github.example\"\ngithub_id = 1000001\n".to_owned();
    for (name, status) in keys {
        let revoked = if *status == "revoked" {
            "revoked = \"2026-12-03\"\n"
        } else {
            ""
        };
        out.push_str(&format!(
            "\n[[keys]]\nid = \"{}\"\nadded = \"2026-12-01\"\nstatus = \"{status}\"\n{revoked}",
            key_id(name)
        ));
    }
    out
}

pub const LISTING: &str = "publisher = \"example\"\nsummary = \"Answers /ping.\"\ncategories = [\"utility\"]\nlicense = \"MIT OR Apache-2.0\"\n\n[source]\nrepo = \"https://github.com/example/zaun-ping\"\n";

/// Where the publisher uploaded `version`.
pub fn upload_url(version: &str) -> String {
    format!(
        "https://github.com/example/zaun-ping/releases/download/v{version}/{APP_ID}-{version}.zbot"
    )
}

/// The registry's own copy of `version`.
pub fn asset_url(version: &str) -> String {
    format!("{ASSETS}/{APP_ID}%40{version}/{APP_ID}-{version}.zbot")
}

/// The ping bot at `version`, signed by test key `signer`, with `extra` manifest members.
pub fn package(version: &str, signer: &str, extra: &str) -> Vec<u8> {
    let mut parts = Parts::ping(version);
    parts.manifest = manifest(version, extra);
    parts.sign(&key(signer))
}

/// The `[[release]]` row of `bytes` (a valid package) at `version`.
pub fn row(version: &str, bytes: &[u8]) -> String {
    let pkg = inspect(bytes, &PackageLimits::default()).unwrap();
    let channel = if version.contains('-') {
        "prerelease"
    } else {
        "stable"
    };
    format!(
        "\n[[release]]\nversion = \"{version}\"\nchannel = \"{channel}\"\nurl = \"{}\"\nsha3 = \"{}\"\nheader_hash = \"{}\"\nsize = {}\nkey = \"{}\"\nsource_rev = \"{}\"\nrepo_id = {REPO_ID}\ndate = \"2026-12-02\"\n",
        upload_url(version),
        pkg.sha3,
        pkg.header_hash,
        pkg.size,
        pkg.key,
        &zaun_registry::spec::to_hex(&content_hash(version.as_bytes()))[..40],
    )
}

/// A registry as a file map.
#[derive(Debug, Clone, Default)]
pub struct Files(pub BTreeMap<String, Vec<u8>>);

impl Files {
    /// registry.toml, the example publisher (key A active) and, when `rows` is `Some`, the
    /// ping bot with those release rows.
    pub fn base(profile: &str, rows: Option<&str>) -> Self {
        let mut f = Self::default()
            .with("registry.toml", &registry_toml(profile))
            .with(
                "publishers/example.toml",
                &publisher_toml(&[("publisher-a", "active")]),
            );
        if let Some(rows) = rows {
            f = f.bot(rows);
        }
        f
    }

    pub fn bot(self, rows: &str) -> Self {
        self.with(&format!("{BOT}/listing.toml"), LISTING)
            .with(&format!("{BOT}/README.md"), "# Ping\n")
            .with(&format!("{BOT}/releases.toml"), rows)
    }

    pub fn with(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.as_bytes().to_vec());
        self
    }

    pub fn without(mut self, path: &str) -> Self {
        self.0.remove(path);
        self
    }

    pub fn load(&self) -> Loaded {
        RepoState::from_files(self.0.clone())
    }

    /// Writes the files under a fresh directory in the test target dir.
    pub fn write(&self, name: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        for (path, bytes) in &self.0 {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        root
    }
}

/// GitHub as the tests know it: `example` (the author), `mallory`, a registry maintainer
/// who approved the change's current commit, and the source repository.
pub fn github() -> MockGitHub {
    MockGitHub::new()
        .maintainer(ADMIN)
        .approval(ADMIN)
        .maintainer(REVIEWER)
        .approval(REVIEWER)
        .account(REVIEWER, "registry-reviewer")
        .account(AUTHOR, "example")
        .account(STRANGER, "mallory")
        .account(ADMIN, "registry-admin")
        .repo("example", "zaun-ping", REPO_ID)
}

/// An event by `author` with `labels` (`(name, actor)`).
pub fn event(author: u64, labels: &[(&str, u64)]) -> PrEvent {
    PrEvent {
        author: Account {
            github_id: author,
            login: "someone".to_owned(),
        },
        labels: labels
            .iter()
            .map(|(n, a)| Label {
                name: (*n).to_owned(),
                actor: Some(*a),
                applied_at: None,
            })
            .collect(),
        changed_files: Vec::new(),
        head_since: None,
    }
}

/// A fetcher that serves each `(url, bytes)`.
pub fn serving(files: &[(String, Vec<u8>)]) -> MockFetch {
    files.iter().fold(MockFetch::new(), |f, (url, bytes)| {
        f.reply(url, MockReply::Body(bytes.clone()))
    })
}

/// Runs PR validation of `head` against `base` (which may have loading problems).
pub fn validate(
    base: &Files,
    head: &Files,
    ev: &PrEvent,
    gh: &MockGitHub,
    fetch: &MockFetch,
    official: Option<&zaun_registry::signing::VerifiedCatalog>,
) -> zaun_registry::validate::PrReport {
    let (base, head) = (base.load(), head.load());
    zaun_registry::validate::validate_pr(&zaun_registry::validate::PrInput {
        base: &base.state,
        head: &head,
        event: ev,
        github: gh,
        fetch,
        official,
        known: &[],
    })
}

/// The codes of the errors in `report`, in order.
pub fn error_codes(report: &zaun_registry::validate::PrReport) -> Vec<&'static str> {
    report
        .diagnostics
        .iter()
        .filter(|d| d.severity == zaun_registry::Severity::Error)
        .map(|d| d.code.as_str())
        .collect()
}

/// A bot `app_id` at `version`, signed by `signer`.
pub fn package_for(app_id: &str, version: &str, signer: &str) -> Vec<u8> {
    let mut parts = Parts::ping(version);
    parts.app_id = app_id.to_owned();
    parts.manifest =
        format!(r#"{{"app_id":"{app_id}","version":"{version}","name":"Ping"}}"#).into_bytes();
    parts.sign(&key(signer))
}

/// `registry.toml` of the official registry, signed by the `official` test key.
pub fn official_registry_toml() -> String {
    let ours = b64::encode(registry_key().public_key().as_bytes());
    let theirs = b64::encode(key("official").public_key().as_bytes());
    registry_toml("official").replace(&ours, &theirs)
}
