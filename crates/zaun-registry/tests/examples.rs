//! Every file under `examples/` reads with its format and survives a round trip.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use serde::Serialize;
use zaun_registry::spec::{
    Advisory, Collection, Format, Listing, Preview, Publisher, ReleasesFile, Step, read,
};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn load<T: Format + Serialize + PartialEq + std::fmt::Debug>(path: &Path) -> T {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value: T = read(&path.display().to_string(), &bytes).unwrap();
    let text = match T::SYNTAX {
        zaun_registry::spec::Syntax::Toml => toml::to_string(&value).unwrap(),
        zaun_registry::spec::Syntax::Json => serde_json::to_string(&value).unwrap(),
    };
    assert_eq!(
        read::<T>("again", text.as_bytes()).unwrap(),
        value,
        "{}",
        path.display()
    );
    value
}

#[test]
fn example_publisher_reads() {
    let publisher: Publisher = load(&examples().join("publishers/example.toml"));
    assert_eq!(publisher.namespaces[0].name.as_str(), "io.github.example");
    assert_eq!(publisher.namespaces[0].github_id, Some(1_000_001));
}

#[test]
fn example_bot_reads() {
    let bot = examples().join("bots/io.github.example.ping");
    let listing: Listing = load(&bot.join("listing.toml"));
    assert_eq!(listing.publisher.as_str(), "example");
    let releases: ReleasesFile = load(&bot.join("releases.toml"));
    assert!(releases.releases.is_empty());
    assert!(bot.join("README.md").is_file());
    for path in &listing.previews {
        let preview: Preview = load(&bot.join(path.as_str()));
        assert!(matches!(preview.steps[0], Step::Invoke { .. }));
    }
}

#[test]
fn example_advisory_and_collection_read() {
    let advisory: Advisory = load(&examples().join("advisories/ZBA-2026-0001.toml"));
    assert_eq!(advisory.id.as_str(), "ZBA-2026-0001");
    let version = "1.1.0".parse().unwrap();
    assert!(advisory.affected[0].covers(&advisory.affected[0].app_id, &version));
    let collection: Collection = load(&examples().join("collections/moderation-essentials.toml"));
    assert_eq!(collection.bots.len(), 2);
}
