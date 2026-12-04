//! The Markdown side of the README rules: links as the marketplace's renderer writes them,
//! and how deep quotes and lists nest.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::HttpsUrl;
use crate::spec::limits::MARKDOWN_DEPTH_MAX;

/// Bad `https://` links reported one by one, at most.
const LINKS_SHOWN: usize = 10;

/// `dest` as the marketplace's renderer writes it into `href`: `%` and two letters or
/// digits, and the ASCII characters `! # $ & ' ( ) * + , - . / 0-9 : ; = ? @ A-Z _ a-z ~`
/// stay; every other character is percent-encoded as UTF-8.
pub(super) fn normalize(dest: &str) -> String {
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

/// The link and nesting findings for the README at `path`.
pub(super) fn links_and_depth(path: &str, text: &str, out: &mut Vec<Diagnostic>) {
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
        let msg = match bad - LINKS_SHOWN {
            1 => "1 more link breaks the link rules".to_owned(),
            n => format!("{n} more links break the link rules"),
        };
        out.push(Diagnostic::error(ErrorCode::Link, msg).in_file(path));
    }
    if !plain.is_empty() {
        let shown: Vec<String> = plain.iter().take(3).map(|d| format!("{d:?}")).collect();
        let more = if plain.len() > 3 { ", …" } else { "" };
        let msg = match plain.len() {
            1 => format!(
                "1 link is not an https:// link, so the marketplace shows it as plain text: {}",
                shown.join(", ")
            ),
            n => format!(
                "{n} links are not https:// links, so the marketplace shows them as plain text: {}{more}",
                shown.join(", ")
            ),
        };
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
