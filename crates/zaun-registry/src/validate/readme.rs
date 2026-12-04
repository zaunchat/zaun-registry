//! README rules that match what the marketplace renders. A README is CommonMark; the site
//! removes bidirectional controls, shows a link that is not a valid `https://` link as plain
//! text, and flattens Markdown nested deeper than [`MARKDOWN_DEPTH_MAX`]. Here:
//!
//! - text that is not UTF-8 is an `E-README` error;
//! - a bidirectional embedding, override or isolate control (U+202A to U+202E, U+2066 to
//!   U+2069) is an `E-README` error: it can make a link's host read backwards. Marks such as
//!   U+200E and U+200F, which right-to-left text needs, are allowed;
//! - an `https://` link that breaks the link rules (an IP address, a port, a user name, a
//!   character that is not printable ASCII) is an `E-LINK` error;
//! - any other link (relative, `#anchor`, `http:`, `mailto:`) is one `E-LINK` warning: it
//!   works, but the marketplace shows it as plain text;
//! - nesting deeper than [`MARKDOWN_DEPTH_MAX`] is an `E-README` warning.
//!
//! [`check`] reads one README, so a publishing tool can run the same rules before it opens
//! a pull request. [`check_changed`] is what a pull request check runs; [`check_all`] reads
//! every README of a checkout. [`check_all_since`] is the publish run's check: a README the
//! last published catalog already lists unchanged gets warnings instead of errors, so a
//! newer rule never stops a registry from re-signing what it already published.
//!
//! [`MARKDOWN_DEPTH_MAX`]: crate::spec::limits::MARKDOWN_DEPTH_MAX

mod markdown;

use std::collections::BTreeMap;

use zaun_community_protocol::crypto::content_hash;

use crate::error::{Diagnostic, ErrorCode, Severity};
use crate::repo::RepoState;
use crate::spec::{Catalog, Sha3Hex};

/// Whether `c` is a bidirectional control the marketplace removes.
const fn bidi_control(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The README paths of `state`, with their bytes.
fn readmes(state: &RepoState) -> impl Iterator<Item = (&str, &[u8])> {
    state
        .files
        .iter()
        .filter(|(p, _)| p.starts_with("bots/") && p.ends_with("/README.md"))
        .map(|(p, b)| (p.as_str(), b.as_slice()))
}

/// The findings for every README of `state`.
#[must_use]
pub fn check_all(state: &RepoState) -> Vec<Diagnostic> {
    readmes(state).flat_map(|(p, b)| check(p, b)).collect()
}

/// The findings for every README of `state`, given `published`, the catalog the registry
/// published last (verified by the caller). A README whose bytes that catalog lists for its
/// bot (the same `SHA3-256`) was checked when it merged: its errors are reported as
/// warnings, so a stricter rule cannot block the re-sign of a published listing. A README
/// that is new or changed since is checked in full.
#[must_use]
pub fn check_all_since(state: &RepoState, published: &Catalog) -> Vec<Diagnostic> {
    let listed: BTreeMap<String, &Sha3Hex> = published
        .bots
        .iter()
        .flat_map(|b| {
            b.files
                .iter()
                .filter(|f| f.path.as_str() == "README.md")
                .map(|f| (format!("bots/{}/README.md", b.app_id), &f.sha3))
        })
        .collect();
    let mut out = Vec::new();
    for (path, bytes) in readmes(state) {
        let found = check(path, bytes);
        let same = listed
            .get(path)
            .is_some_and(|sha3| **sha3 == Sha3Hex::from_bytes(&content_hash(bytes)));
        if !same {
            out.extend(found);
            continue;
        }
        out.extend(found.into_iter().map(|d| match d.severity {
            Severity::Error => Diagnostic {
                severity: Severity::Warning,
                message: format!(
                    "{}; this README is published unchanged, so it does not stop publishing, but its next change must fix it",
                    d.message
                ),
                ..d
            },
            Severity::Warning => d,
        }));
    }
    out
}

/// The findings for the READMEs `head` adds or changes from `base`.
#[must_use]
pub fn check_changed(base: &RepoState, head: &RepoState) -> Vec<Diagnostic> {
    readmes(head)
        .filter(|(p, b)| base.bytes(p) != Some(*b))
        .flat_map(|(p, b)| check(p, b))
        .collect()
}

/// The findings for one README, `bytes`, reported in the file `path` (for example
/// `bots/<app_id>/README.md`).
#[must_use]
pub fn check(path: &str, bytes: &[u8]) -> Vec<Diagnostic> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return vec![
            Diagnostic::error(ErrorCode::Readme, "the README is not UTF-8")
                .in_file(path)
                .with_hint("Save README.md as UTF-8."),
        ];
    };
    let mut out = Vec::new();
    if let Some((line, c)) = text
        .lines()
        .enumerate()
        .find_map(|(i, l)| l.chars().find(|c| bidi_control(*c)).map(|c| (i + 1, c)))
    {
        let msg = format!(
            "line {line} holds U+{:04X}, a bidirectional control that can make a link read backwards",
            u32::from(c)
        );
        out.push(
            Diagnostic::error(ErrorCode::Readme, msg)
                .in_file(path)
                .with_hint("Remove every character from U+202A to U+202E and U+2066 to U+2069; the marketplace removes them anyway."),
        );
    }
    markdown::links_and_depth(path, text, &mut out);
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::markdown::normalize;

    #[test]
    fn the_renderer_percent_encodes_as_checked() {
        assert_eq!(
            normalize("https://a.example/ü?q=[1] x"),
            "https://a.example/%C3%BC?q=%5B1%5D%20x"
        );
        // `%` then two letters or digits stays; any other `%` is encoded.
        assert_eq!(
            normalize("https://a.example/%20%zz/%2"),
            "https://a.example/%20%zz/%252"
        );
    }
}
