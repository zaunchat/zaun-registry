//! Runs every case under `fixtures/adversarial/packages/` and `fixtures/adversarial/media/`
//! and requires exactly the code its `case.toml` names. A directory without `case.toml`
//! fails, so no case is skipped silently. Other kinds of cases live in their own
//! directories and have their own runners.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;

use serde::Deserialize;
use zaun_registry::media::{MediaRole, inspect_image_with};
use zaun_registry::package::{PackageLimits, inspect};
use zaun_registry::{Diagnostic, Severity};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    expect: String,
    why: String,
    file: String,
    max_package_bytes: Option<u64>,
    max_memory_bytes: Option<u64>,
    role: Option<String>,
    max_bytes: Option<usize>,
}

fn package(case: &Case, bytes: &[u8]) -> Result<(), Diagnostic> {
    let mut limits = PackageLimits::default();
    limits.max_bytes = case.max_package_bytes.unwrap_or(limits.max_bytes);
    limits.max_memory_bytes = case.max_memory_bytes;
    inspect(bytes, &limits).map(|_| ())
}

fn media(case: &Case, bytes: &[u8]) -> Result<(), Diagnostic> {
    let role = match case.role.as_deref() {
        Some("icon") => MediaRole::Icon,
        Some("picture") | None => MediaRole::Picture,
        Some(other) => panic!("unknown role {other}"),
    };
    let mut limits = role.limits();
    limits.max_bytes = case.max_bytes.unwrap_or(limits.max_bytes);
    inspect_image_with(&case.file, bytes, &limits).map(|_| ())
}

fn run(kind: &str, check: fn(&Case, &[u8]) -> Result<(), Diagnostic>) -> usize {
    let root = support::fixtures_dir().join("adversarial").join(kind);
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    let mut failures = Vec::new();
    for dir in &dirs {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(dir.join("case.toml")) else {
            failures.push(format!("{name}: no case.toml"));
            continue;
        };
        let case: Case = toml::from_str(&text).unwrap();
        assert!(!case.why.is_empty(), "{name}: why is empty");
        let bytes = std::fs::read(dir.join(Path::new(&case.file))).unwrap();
        match check(&case, &bytes) {
            Ok(()) => failures.push(format!("{name}: accepted, expected {}", case.expect)),
            Err(d) if d.code.as_str() == case.expect && d.severity == Severity::Error => {}
            Err(d) => failures.push(format!("{name}: got {d}, expected {}", case.expect)),
        }
    }
    assert!(failures.is_empty(), "{kind}:\n{}", failures.join("\n"));
    dirs.len()
}

#[test]
fn adversarial_packages_are_refused_with_their_code() {
    assert!(run("packages", package) >= 15);
}

#[test]
fn adversarial_media_are_refused_with_their_code() {
    assert!(run("media", media) >= 15);
}
