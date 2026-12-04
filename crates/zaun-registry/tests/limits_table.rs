//! The limits table of `spec/registry-spec.md` says what `spec::limits` holds.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::path::PathBuf;

use zaun_registry::spec::limits::*;

fn table() -> HashMap<String, String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/registry-spec.md");
    let spec = std::fs::read_to_string(path).unwrap();
    let section = spec.split("## 22. Limits").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    section
        .lines()
        .filter_map(|l| l.strip_prefix("| ")?.strip_suffix(" |")?.split_once(" | "))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn size(bytes: usize) -> String {
    match bytes {
        b if b >= 1 << 20 && b % (1 << 20) == 0 => format!("{} MiB", b >> 20),
        b if b >= 1 << 10 && b % (1 << 10) == 0 => format!("{} KiB", b >> 10),
        b => format!("{b} bytes"),
    }
}

fn range((min, max): (usize, usize)) -> String {
    format!("{min}–{max}")
}

#[test]
fn spec_limits_table_matches_limits_rs() {
    let rows = table();
    let expect = [
        (
            "`.zbot` file",
            size(usize::try_from(PACKAGE_BYTES_MAX).unwrap()),
        ),
        ("registry name, publisher name", range(PUBLISHER_NAME)),
        (
            "publisher description",
            PUBLISHER_DESCRIPTION_MAX.to_string(),
        ),
        ("maintainers per publisher", range(MAINTAINERS)),
        ("namespaces per publisher", range(NAMESPACES)),
        ("keys per publisher", range(KEYS)),
        ("summary", range(SUMMARY)),
        ("categories", range(CATEGORIES)),
        ("tags", TAGS_MAX.to_string()),
        ("screenshots", SCREENSHOTS_MAX.to_string()),
        ("screenshot alt text", range(ALT_TEXT)),
        ("declared commands", COMMANDS_MAX.to_string()),
        (
            "options per declared command",
            COMMAND_OPTIONS_MAX.to_string(),
        ),
        ("declared command description", range(COMMAND_DESCRIPTION)),
        ("`why` entries", WHY_MAX.to_string()),
        ("`why` text", range(WHY_TEXT)),
        ("previews per listing", PREVIEWS_MAX.to_string()),
        ("icon", size(ICON_BYTES_MAX)),
        ("screenshot or preview picture", size(PICTURE_BYTES_MAX)),
        ("picture path", size(MEDIA_PATH_BYTES_MAX)),
        ("changelog", CHANGELOG_MAX.to_string()),
        ("yank reason", range(YANK_REASON)),
        ("releases per bot", RELEASES_MAX.to_string()),
        ("advisory summary", range(ADVISORY_SUMMARY)),
        ("advisory details", ADVISORY_DETAILS_MAX.to_string()),
        (
            "advisory affected entries",
            ADVISORY_AFFECTED_MAX.to_string(),
        ),
        ("advisory references", ADVISORY_REFERENCES_MAX.to_string()),
        (
            "keys one advisory revokes",
            ADVISORY_REVOKED_KEYS_MAX.to_string(),
        ),
        ("collection title", range(COLLECTION_TITLE)),
        (
            "collection description",
            COLLECTION_DESCRIPTION_MAX.to_string(),
        ),
        ("bots per collection", range(COLLECTION_BOTS)),
        ("preview title", range(PREVIEW_TITLE)),
        ("preview steps", range(PREVIEW_STEPS)),
        ("preview input text", PREVIEW_INPUT_MAX.to_string()),
        ("link", format!("{LINK_BYTES_MAX} bytes")),
        ("hosts in a policy list", POLICY_HOSTS_MAX.to_string()),
        ("TOML file", size(TOML_BYTES_MAX)),
        ("preview file", size(PREVIEW_BYTES_MAX)),
        ("README", size(README_BYTES_MAX)),
        ("`catalog.json` a client reads", size(CATALOG_BYTES_MAX)),
        (
            "`catalog.json` size at which the builder warns",
            size(CATALOG_WARN_BYTES),
        ),
        ("history file a client reads", size(HISTORY_BYTES_MAX)),
        (
            "catalog passed to a host as a badge source",
            size(BADGE_CATALOG_BYTES_MAX),
        ),
        ("JSON nesting depth", JSON_DEPTH_MAX.to_string()),
        (
            "Markdown nesting depth rendered",
            MARKDOWN_DEPTH_MAX.to_string(),
        ),
        ("namespace proof file read", size(NAMESPACE_PROOF_BYTES_MAX)),
        ("redirects per download", REDIRECTS_MAX.to_string()),
        (
            "catalog lifetime",
            format!("{CATALOG_LIFETIME_DAYS} days by default, at most {CATALOG_LIFETIME_DAYS_MAX}"),
        ),
        (
            "clock skew a client allows",
            format!("{} day", CLOCK_SKEW_SECS / DAY_SECS),
        ),
    ];
    for (row, value) in expect {
        assert_eq!(rows.get(row), Some(&value), "limits table row `{row}`");
    }
    assert_eq!(REGISTRY_NAME, PUBLISHER_NAME, "one row covers both");
}

/// The marketplace has its own copy of the Markdown depth; it must be this one.
#[test]
fn the_site_renders_markdown_to_the_same_depth() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site/src/lib/markdown.ts");
    let Ok(ts) = std::fs::read_to_string(path) else {
        return; // a checkout without the site
    };
    let line = ts
        .lines()
        .find(|l| l.starts_with("export const MARKDOWN_DEPTH_MAX = "))
        .unwrap();
    assert_eq!(
        line,
        format!("export const MARKDOWN_DEPTH_MAX = {MARKDOWN_DEPTH_MAX};")
    );
}
