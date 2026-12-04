//! Shared code of the end-to-end adversarial suite (`adversarial_*.rs`): one refusal check
//! that requires an actionable error, and the pipeline stages chained as `zreg` chains them:
//! load, PR validation, whole-repository validation, build, sign and client verification.
//! TEST ONLY keys throughout.

#![allow(dead_code)]

use zaun_community_protocol::crypto::content_hash;
use zaun_registry::build::{BuildInput, BuildOutput, FetchSource, Published, build};
use zaun_registry::fetch::MockFetch;
use zaun_registry::signing::{VerifiedCatalog, sign_catalog, verify_catalog};
use zaun_registry::spec::{History, HttpsUrl, RegistryKey, Sha3Hex, read};
use zaun_registry::validate::{
    MockGitHub, PrInput, PrReport, RepoContext, check_repo, validate_pr,
};
use zaun_registry::{Diagnostic, Severity};

use crate::support::registry::{
    ASSETS, Files, NOW, REPO_ID, event, github, key_id, registry_key, upload_url,
};

/// The codes of the errors in `diagnostics`, in order.
pub fn errors(diagnostics: &[Diagnostic]) -> Vec<&'static str> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.as_str())
        .collect()
}

/// The codes of releases a build or stage left out because they were never published
/// (warnings that start "left out"), in order.
pub fn left_out(diagnostics: &[Diagnostic]) -> Vec<&'static str> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning && d.message.starts_with("left out"))
        .map(|d| d.code.as_str())
        .collect()
}

/// Requires that the errors are exactly `expect`, and that each one is actionable: a
/// message saying what is wrong and a hint saying what to do, which differ.
#[track_caller]
pub fn refused(diagnostics: &[Diagnostic], expect: &[&str]) {
    assert_eq!(errors(diagnostics), expect, "{diagnostics:#?}");
    for d in diagnostics.iter().filter(|d| d.severity == Severity::Error) {
        assert!(!d.message.trim().is_empty(), "no message: {d:?}");
        assert!(!d.hint.trim().is_empty(), "no hint: {d:?}");
        assert_ne!(d.message, d.hint, "the hint repeats the message: {d:?}");
    }
}

/// Requires no errors at all.
#[track_caller]
pub fn accepted(diagnostics: &[Diagnostic]) {
    assert_eq!(errors(diagnostics), Vec::<&str>::new(), "{diagnostics:#?}");
}

/// PR validation of `head` against `base` (which must load cleanly) by `author`.
pub fn pr(
    base: &Files,
    head: &Files,
    author: u64,
    labels: &[(&str, u64)],
    gh: &MockGitHub,
    fetch: &MockFetch,
    official: Option<&VerifiedCatalog>,
) -> PrReport {
    let base = base.load();
    accepted(&base.diagnostics);
    let head = head.load();
    validate_pr(&PrInput {
        base: &base.state,
        head: &head,
        event: &event(author, labels),
        github: gh,
        fetch,
        official,
        known: &[],
    })
}

/// [`pr`] with the default GitHub and no labels.
pub fn pr_by(base: &Files, head: &Files, author: u64, fetch: &MockFetch) -> PrReport {
    pr(base, head, author, &[], &github(), fetch, None)
}

/// Load diagnostics plus whole-repository validation, as the publish `verify` job runs it.
pub fn whole(files: &Files, official: Option<&VerifiedCatalog>) -> Vec<Diagnostic> {
    let loaded = files.load();
    let mut out = loaded.diagnostics.clone();
    out.extend(check_repo(&loaded.state, &RepoContext { official }));
    out
}

/// Builds `files` at `now`, fetching the registry's copies from `fetch`.
pub fn build_at(
    files: &Files,
    fetch: &MockFetch,
    previous: Option<&Published>,
    now: u64,
) -> Result<BuildOutput, Vec<Diagnostic>> {
    let loaded = files.load();
    accepted(&loaded.diagnostics);
    let policy = loaded.state.registry.as_ref().unwrap().policy.clone();
    let source = FetchSource::new(fetch, &policy);
    let base: HttpsUrl = ASSETS.parse().unwrap();
    build(&BuildInput {
        repo: &loaded.state,
        packages: &source,
        asset_base: &base,
        now,
        previous,
        fetch: None,
    })
}

/// [`build_at`] now, with no previous catalog, requiring success with no errors.
pub fn build_clean(files: &Files, fetch: &MockFetch) -> BuildOutput {
    let out = build_at(files, fetch, None, NOW).unwrap();
    accepted(&out.diagnostics);
    out
}

/// What `out` published, as the next build reads it.
pub fn published(out: &BuildOutput) -> Published {
    let histories = out.histories.iter().map(|(path, bytes)| {
        let h: History = read(path, bytes).unwrap();
        (h.app_id.to_string(), h)
    });
    Published {
        catalog: out.catalog.clone(),
        histories: histories.collect(),
    }
}

/// The test registry's pinned key.
pub fn pinned() -> RegistryKey {
    RegistryKey(registry_key().public_key())
}

/// Signs `out` with the test registry key.
pub fn sign(out: &BuildOutput) -> String {
    sign_catalog(
        &crate::support::registry::registry_file("registry"),
        &out.catalog_json,
    )
    .unwrap()
}

/// Verifies `out` under the test registry's pinned key at `now`, with nothing stored.
pub fn verify(out: &BuildOutput, now: u64) -> Result<VerifiedCatalog, Diagnostic> {
    verify_catalog(&pinned(), &out.catalog_json, &sign(out), now, None)
}

/// The catalog `json` edited by `edit`, re-encoded canonically and signed again by the
/// registry key: what a registry-key holder (or a bug) could publish.
pub fn resigned(json: &[u8], edit: impl FnOnce(&mut serde_json::Value)) -> (Vec<u8>, String) {
    let mut value: serde_json::Value = serde_json::from_slice(json).unwrap();
    edit(&mut value);
    let bytes = zaun_registry::build::canonical_json(&value).unwrap();
    let sig = sign_catalog(&crate::support::registry::registry_file("registry"), &bytes).unwrap();
    (bytes, sig)
}

/// A `[[release]]` row at `version` naming `bytes` (any bytes, even an invalid package): the
/// size and SHA3 match, so PR validation reaches package inspection.
pub fn raw_row(version: &str, bytes: &[u8]) -> String {
    format!(
        "\n[[release]]\nversion = \"{version}\"\nchannel = \"stable\"\nurl = \"{}\"\nsha3 = \"{}\"\nheader_hash = \"{}\"\nsize = {}\nkey = \"{}\"\nsource_rev = \"{}\"\nrepo_id = {REPO_ID}\ndate = \"2026-12-02\"\n",
        upload_url(version),
        Sha3Hex::from_bytes(&content_hash(bytes)),
        "0".repeat(64),
        bytes.len(),
        key_id("publisher-a"),
        "0".repeat(40),
    )
}
