//! README rules (`validate::readme`): what the marketplace renders, checked before merge.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use zaun_registry::repo::RepoState;
use zaun_registry::spec::limits::MARKDOWN_DEPTH_MAX;
use zaun_registry::validate::readme::{check, check_all, check_changed};
use zaun_registry::{ErrorCode, Severity};

const P: &str = "bots/io.github.example.ping/README.md";

fn found(md: &str) -> Vec<(ErrorCode, Severity)> {
    check(P, md.as_bytes())
        .into_iter()
        .map(|d| (d.code, d.severity))
        .collect()
}

fn tree(md: &[u8]) -> RepoState {
    let mut f = BTreeMap::new();
    f.insert(P.to_owned(), md.to_vec());
    RepoState::from_files(f).state
}

#[test]
fn an_ordinary_readme_passes() {
    let md = "# Ping\n\nAnswers `/ping`. See [the source](https://github.com/example/zaun-ping) or <https://example.org/docs>.\n\n> Quote\n\n- a\n  - b\n";
    assert!(found(md).is_empty(), "{:?}", check(P, md.as_bytes()));
}

#[test]
fn bidi_controls_and_non_utf8_are_errors_but_rtl_marks_are_not() {
    use Severity::Error;
    assert_eq!(
        found("Visit \u{202e}moc.live\u{202c}"),
        [(ErrorCode::Readme, Error)]
    );
    assert_eq!(found("x \u{2067}y\u{2069}"), [(ErrorCode::Readme, Error)]);
    assert!(found("שלום \u{200f}ping\u{200e}").is_empty());
    let d = check(P, b"\xff\xfe");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code, ErrorCode::Readme);
    assert_eq!(d[0].file.as_deref(), Some(P));
}

#[test]
fn https_links_follow_the_link_rules_and_others_are_shown_as_text() {
    use Severity::{Error, Warning};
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
}

#[test]
fn many_bad_links_are_counted_after_the_first_ten() {
    let md: String = (0..12)
        .map(|i| format!("[x](https://10.0.0.{i}/) "))
        .collect();
    let d = check(P, md.as_bytes());
    assert_eq!(d.len(), 11, "{d:?}");
    assert!(d[10].message.starts_with("2 more links"), "{d:?}");
}

#[test]
fn deep_nesting_is_a_warning() {
    let deep = format!("{} x\n", ">".repeat(MARKDOWN_DEPTH_MAX + 1));
    assert_eq!(found(&deep), [(ErrorCode::Readme, Severity::Warning)]);
    let ok = format!("{} x\n", ">".repeat(MARKDOWN_DEPTH_MAX));
    assert!(found(&ok).is_empty());
}

#[test]
fn only_changed_readmes_are_checked_in_a_change() {
    let old = tree(b"[x](https://127.0.0.1/)");
    assert_eq!(check_all(&old).len(), 1);
    assert!(check_changed(&old, &old).is_empty());
    assert_eq!(
        check_changed(&old, &tree("x \u{202e}y".as_bytes())).len(),
        1
    );
}

#[test]
fn only_bot_readmes_are_read() {
    let mut f = BTreeMap::new();
    f.insert("README.md".to_owned(), b"x \xe2\x80\xae y".to_vec());
    assert!(check_all(&RepoState::from_files(f).state).is_empty());
}

#[test]
fn one_link_reads_as_one() {
    let d = check(P, b"[a](#install)");
    assert!(
        d[0].message.starts_with("1 link is not an https:// link"),
        "{d:?}"
    );
    let md: String = (0..11)
        .map(|i| format!("[x](https://10.0.0.{i}/) "))
        .collect();
    let d = check(P, md.as_bytes());
    assert!(d[10].message.starts_with("1 more link breaks"), "{d:?}");
}
