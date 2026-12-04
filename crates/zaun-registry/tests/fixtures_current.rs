//! The generated files under `fixtures/` must equal what `tests/support` builds, so every
//! fixture is reproducible. `ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test
//! fixtures_current` rewrites them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use support::{cases, fixtures_dir, webp_inputs};

#[test]
fn fixtures_are_current() {
    let bless = std::env::var_os("ZAUN_REGISTRY_BLESS").is_some();
    let mut stale = Vec::new();
    for (path, bytes) in cases::all(&webp_inputs()) {
        let full = fixtures_dir().join(&path);
        if bless {
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(&full, &bytes).unwrap();
        } else if std::fs::read(&full).ok().as_deref() != Some(bytes.as_slice()) {
            stale.push(path);
        }
    }
    assert!(
        stale.is_empty(),
        "stale fixtures {stale:?}: run ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test fixtures_current"
    );
}

#[test]
fn signing_is_deterministic() {
    let a = cases::all(&webp_inputs());
    let b = cases::all(&webp_inputs());
    assert_eq!(a, b);
}
