//! `schemas/*.schema.json` must equal the schemas generated from the Rust types.
//! `ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas` rewrites them.

use std::path::PathBuf;

use zaun_registry::spec::schemas;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas")
}

#[test]
fn schemas_are_current() {
    let bless = std::env::var_os("ZAUN_REGISTRY_BLESS").is_some();
    let mut stale = Vec::new();
    for (name, schema) in schemas() {
        let text = serde_json::to_string_pretty(&schema).unwrap() + "\n";
        let path = dir().join(name);
        if bless {
            std::fs::write(&path, &text).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            stale.push(name);
        }
    }
    assert!(
        stale.is_empty(),
        "stale schemas {stale:?}: run ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas"
    );
}
