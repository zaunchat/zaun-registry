//! Links and host names: only https with a DNS host, nothing a parser could read two ways.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::spec::{HostName, HttpsUrl};

#[test]
fn links_accept_plain_https() {
    for ok in [
        "https://example.org",
        "https://example.org/x?y=1#z",
        "https://github.com/r/b/releases/download/a%401.1.0/a-1.1.0.zbot",
        "https://xn--exmple-cua.com/",
    ] {
        assert!(ok.parse::<HttpsUrl>().is_ok(), "{ok}");
    }
    let url: HttpsUrl = "https://github.com/a/b".parse().unwrap();
    assert_eq!((url.host(), url.path()), ("github.com", "/a/b"));
}

#[test]
fn links_refuse_what_the_review_probes_found() {
    for bad in [
        "http://example.org",
        "javascript:alert(1)",
        "https://good.org@evil.org/",
        "https://127.0.0.1/",
        "https://169.254.169.254/latest",
        "https://[::1]/",
        "https://localhost/",
        "https://a.localhost/",
        "https://0x7f000001/",
        "https://127.1/",
        "https://:443/",
        "https://%65vil.com/",
        "https://ex\u{430}mple.com/",
        "https://a.com:99999/",
        "https://a.com:443/",
        "https://Example.org/",
        "https://example.org/\u{2060}x",
        "https://example.org/\u{ad}x",
        "https://example.org/\u{202e}gnp.exe",
        "https://example.org/a b",
        "https://example.org\\@evil.org/",
    ] {
        assert!(bad.parse::<HttpsUrl>().is_err(), "{bad:?}");
    }
}

#[test]
fn host_names_are_dns_names() {
    assert!("objects.githubusercontent.com".parse::<HostName>().is_ok());
    for bad in [
        "*",
        "",
        "127.0.0.1",
        "github",
        "localhost",
        "-a.com",
        "a.com.",
        "A.com",
    ] {
        assert!(bad.parse::<HostName>().is_err(), "{bad:?}");
    }
}
