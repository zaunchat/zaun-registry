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

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use zaun_registry::repo::RepoState;
use zaun_registry::spec::HttpsUrl;
use zaun_registry::spec::limits::MARKDOWN_DEPTH_MAX;
use zaun_registry::{Diagnostic, ErrorCode};

/// Bad `https://` links reported one by one, at most.
const LINKS_SHOWN: usize = 10;

/// Whether `c` is a bidirectional control the marketplace removes.
const fn bidi_control(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `dest` as the marketplace's renderer writes it into `href`: `%` and two letters or
/// digits, and the ASCII characters `! # $ & ' ( ) * + , - . / 0-9 : ; = ? @ A-Z _ a-z ~`
/// stay; every other character is percent-encoded as UTF-8.
fn normalize(dest: &str) -> String {
    let bytes = dest.as_bytes();
    let mut out = String::with_capacity(dest.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let escaped = b == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_alphanumeric)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_alphanumeric);
        let kept = matches!(b, b'!' | b'#' | b'$' | b'&'..=b';' | b'=' | b'?'..=b'Z' | b'_' | b'a'..=b'z' | b'~');
        if escaped || kept {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        i += 1;
    }
    out
}

/// The README paths of `state`, with their bytes.
fn readmes(state: &RepoState) -> impl Iterator<Item = (&str, &[u8])> {
    state
        .files
        .iter()
        .filter(|(p, _)| p.starts_with("bots/") && p.ends_with("/README.md"))
        .map(|(p, b)| (p.as_str(), b.as_slice()))
}

/// Every README of `state`.
pub fn check_all(state: &RepoState) -> Vec<Diagnostic> {
    readmes(state).flat_map(|(p, b)| check(p, b)).collect()
}

/// The READMEs `head` adds or changes from `base`.
pub fn check_changed(base: &RepoState, head: &RepoState) -> Vec<Diagnostic> {
    readmes(head)
        .filter(|(p, b)| base.bytes(p) != Some(*b))
        .flat_map(|(p, b)| check(p, b))
        .collect()
}

/// The findings for one README at `path`.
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
    links_and_depth(path, text, &mut out);
    out
}

fn links_and_depth(path: &str, text: &str, out: &mut Vec<Diagnostic>) {
    let (mut depth, mut deepest) = (0_usize, 0_usize);
    let (mut bad, mut plain) = (0_usize, Vec::new());
    for event in Parser::new_ext(text, Options::empty()) {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_)) => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            Event::End(TagEnd::BlockQuote | TagEnd::List(_)) => depth = depth.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => {
                let dest = normalize(&dest_url);
                let dest = dest.as_str();
                let https = dest
                    .get(..8)
                    .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
                if !https {
                    plain.push(dest.to_owned());
                } else if let Err(e) = dest.parse::<HttpsUrl>() {
                    bad += 1;
                    if bad <= LINKS_SHOWN {
                        let msg = format!("link {dest:?} breaks the link rules: {e}");
                        out.push(Diagnostic::error(ErrorCode::Link, msg).in_file(path).with_hint(
                            "Use an https:// link to a host name, with no port, user name or IP address; percent-encode anything that is not printable ASCII.",
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    if bad > LINKS_SHOWN {
        let msg = format!("{} more links break the link rules", bad - LINKS_SHOWN);
        out.push(Diagnostic::error(ErrorCode::Link, msg).in_file(path));
    }
    if !plain.is_empty() {
        let shown: Vec<String> = plain.iter().take(3).map(|d| format!("{d:?}")).collect();
        let more = if plain.len() > 3 { ", …" } else { "" };
        let msg = format!(
            "{} links are not https:// links, so the marketplace shows them as plain text: {}{more}",
            plain.len(),
            shown.join(", ")
        );
        out.push(
            Diagnostic::warning(ErrorCode::Link, msg)
                .in_file(path)
                .with_hint(
                    "Link to full https:// URLs, for example to the file in the source repository.",
                ),
        );
    }
    if deepest > MARKDOWN_DEPTH_MAX {
        let msg = format!(
            "quotes and lists nest {deepest} deep; the marketplace shows what is deeper than {MARKDOWN_DEPTH_MAX} as plain text"
        );
        out.push(Diagnostic::warning(ErrorCode::Readme, msg).in_file(path));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    const P: &str = "bots/io.github.example.ping/README.md";

    fn found(md: &str) -> Vec<(ErrorCode, zaun_registry::Severity)> {
        check(P, md.as_bytes())
            .into_iter()
            .map(|d| (d.code, d.severity))
            .collect()
    }

    #[test]
    fn an_ordinary_readme_passes() {
        let md = "# Ping\n\nAnswers `/ping`. See [the source](https://github.com/example/zaun-ping) or <https://example.org/docs>.\n\n> Quote\n\n- a\n  - b\n";
        assert!(found(md).is_empty(), "{:?}", check(P, md.as_bytes()));
    }

    #[test]
    fn bidi_controls_and_non_utf8_are_errors_but_rtl_marks_are_not() {
        use zaun_registry::Severity::Error;
        assert_eq!(
            found("Visit \u{202e}moc.live\u{202c}"),
            [(ErrorCode::Readme, Error)]
        );
        assert_eq!(found("x \u{2067}y\u{2069}"), [(ErrorCode::Readme, Error)]);
        assert!(found("שלום \u{200f}ping\u{200e}").is_empty());
        assert_eq!(
            check(P, b"\xff\xfe")
                .into_iter()
                .map(|d| d.code)
                .collect::<Vec<_>>(),
            [ErrorCode::Readme]
        );
    }

    #[test]
    fn https_links_follow_the_link_rules_and_others_are_shown_as_text() {
        use zaun_registry::Severity::{Error, Warning};
        for bad in [
            "[x](https://127.0.0.1/a)",
            "[x](https://example.org:8443/)",
            "[x](https://user@example.org/)",
            "<https://LOCALHOST/>",
            "[x](HTTPS://example.org/)",
        ] {
            assert_eq!(found(bad), [(ErrorCode::Link, Error)], "{bad}");
        }
        let md = "[a](#install) [b](docs/x.md) [c](http://example.org) [d](mailto:a@example.org) [e](javascript:alert(1))";
        let d = check(P, md.as_bytes());
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].code, d[0].severity), (ErrorCode::Link, Warning));
        assert!(d[0].message.starts_with("5 links"), "{d:?}");
        // Reference links and bare URLs (not links in CommonMark) are read the same way.
        assert_eq!(
            found("[x][r]\n\n[r]: https://10.0.0.1/\n"),
            [(ErrorCode::Link, Error)]
        );
        assert!(found("see https://127.0.0.1/ as text").is_empty());
        // The renderer percent-encodes a link first, as checked here: a non-ASCII path is
        // fine, a non-ASCII host is not a host name.
        assert!(found("[x](https://example.org/über)").is_empty());
        assert_eq!(
            found("[x](https://exämple.org/)"),
            [(ErrorCode::Link, Error)]
        );
        assert_eq!(
            normalize("https://a.example/ü?q=[1] x"),
            "https://a.example/%C3%BC?q=%5B1%5D%20x"
        );
        // As the site's renderer: `%` then two letters or digits stays; any other `%` is encoded.
        assert_eq!(
            normalize("https://a.example/%20%zz/%2"),
            "https://a.example/%20%zz/%252"
        );
    }

    #[test]
    fn deep_nesting_is_a_warning() {
        let deep = format!("{} x\n", ">".repeat(MARKDOWN_DEPTH_MAX + 1));
        assert_eq!(
            found(&deep),
            [(ErrorCode::Readme, zaun_registry::Severity::Warning)]
        );
        let ok = format!("{} x\n", ">".repeat(MARKDOWN_DEPTH_MAX));
        assert!(found(&ok).is_empty());
    }

    #[test]
    fn only_changed_readmes_are_checked_in_a_change() {
        let files = |md: &str| {
            let mut f = std::collections::BTreeMap::new();
            f.insert(P.to_owned(), md.as_bytes().to_vec());
            RepoState::from_files(f).state
        };
        let old = files("[x](https://127.0.0.1/)");
        assert_eq!(check_all(&old).len(), 1);
        assert!(check_changed(&old, &old).is_empty());
        assert_eq!(check_changed(&old, &files("x \u{202e}y")).len(), 1);
    }
}
