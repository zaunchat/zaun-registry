//! The specification's own examples parse, and its error-code table lists every code.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use zaun_registry::ErrorCode;
use zaun_registry::spec::{Advisory, Collection, Listing, Preview, Publisher, ReleasesFile, read};

fn spec() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/registry-spec.md");
    std::fs::read_to_string(path).unwrap()
}

/// The first fenced block of `lang` after the heading `## {section}.`.
fn example(spec: &str, section: &str, lang: &str) -> String {
    let body = spec.split(&format!("\n## {section}. ")).nth(1).unwrap();
    let block = body.split(&format!("```{lang}\n")).nth(1).unwrap();
    block.split("\n```").next().unwrap().to_owned()
}

#[test]
fn spec_examples_read() {
    let spec = spec();
    let check = |section: &str, lang: &str, ok: &dyn Fn(&[u8]) -> bool| {
        let text = example(&spec, section, lang);
        assert!(ok(text.as_bytes()), "section {section} example:\n{text}");
    };
    check("5", "toml", &|b| read::<Publisher>("5", b).is_ok());
    check("7", "toml", &|b| read::<Listing>("7", b).is_ok());
    check("8", "toml", &|b| read::<ReleasesFile>("8", b).is_ok());
    check("9", "toml", &|b| read::<Advisory>("9", b).is_ok());
    check("10", "toml", &|b| read::<Collection>("10", b).is_ok());
    check("11", "json", &|b| read::<Preview>("11", b).is_ok());
}

#[test]
fn spec_error_table_lists_every_code() {
    let spec = spec();
    let table = spec.split("## 23. Error codes").nth(1).unwrap();
    let table = table.split("\n## ").next().unwrap();
    let listed: Vec<&str> = table
        .lines()
        .filter_map(|l| l.strip_prefix("| `")?.split('`').next())
        .collect();
    let codes: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(listed, codes, "section 23 and ErrorCode::ALL, in order");
}
