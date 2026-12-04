//! Shared test code: deterministic keys, packages and pictures, and the fixture list.

#![allow(dead_code)]

pub mod cases;
pub mod media;
pub mod packages;
pub mod png;
pub mod registry;
pub mod zbot;

use std::path::PathBuf;

/// The repository's `fixtures/` directory.
pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The committed valid WebP inputs.
pub fn webp_inputs() -> media::WebpInputs {
    let read = |name: &str| std::fs::read(fixtures_dir().join("valid/media").join(name)).unwrap();
    media::WebpInputs {
        icon: read("icon.webp"),
        screenshot: read("screenshot.webp"),
    }
}
