//! The download rules (SEC-5, SEC-10, SEC-43), run through the scripted fetcher. The same
//! rule code wraps the network fetcher.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::IpAddr;

use zaun_registry::ErrorCode;
use zaun_registry::fetch::{Fetch, FetchPolicy, MockFetch, MockReply};
use zaun_registry::spec::{DEFAULT_REDIRECT_HOSTS, HostName, Policy};

const ASSET: &str = "https://github.com/alice/ping/releases/download/v1/p.zbot";
const OBJECTS: &str = "https://objects.githubusercontent.com/x/p.zbot";
const ASSETS: &str = "https://release-assets.githubusercontent.com/x/p.zbot";

fn package() -> FetchPolicy {
    FetchPolicy::package(&Policy::default())
}

fn code(f: &MockFetch, url: &str, p: &FetchPolicy) -> ErrorCode {
    f.get(url, p).unwrap_err().code
}

fn body(n: usize) -> MockReply {
    MockReply::Body(vec![7; n])
}

#[test]
fn default_hosts_are_github_and_its_asset_hosts() {
    let p = package();
    let names: Vec<&str> = p.redirect_hosts.iter().map(HostName::as_str).collect();
    assert_eq!(names, DEFAULT_REDIRECT_HOSTS);
    assert!(names.contains(&"objects.githubusercontent.com"));
    assert!(names.contains(&"release-assets.githubusercontent.com"));
    assert_eq!(p.hosts[0].as_str(), "github.com");
    assert_eq!((p.max_redirects, p.max_bytes), (3, 65 << 20));
    assert_eq!(
        (p.connect_timeout.as_secs(), p.timeout.as_secs()),
        (10, 600)
    );
}

#[test]
fn github_release_redirects_are_followed() {
    let f = MockFetch::new()
        .reply(ASSET, MockReply::Redirect(ASSETS.to_owned()))
        .reply(ASSETS, body(10));
    let got = f.get(ASSET, &package()).unwrap();
    assert_eq!((got.url.as_str(), got.bytes.len()), (ASSETS, 10));
    assert_eq!(f.requests(), [ASSET, ASSETS]);
}

#[test]
fn refused_urls_make_no_request() {
    let f = MockFetch::new();
    for url in [
        "http://github.com/a/b/releases/download/v1/p.zbot",
        "https://user:pw@github.com/a/b/releases/download/v1/p.zbot",
        "https://github.com:8443/a/b/releases/download/v1/p.zbot",
        "https://127.0.0.1/p.zbot",
        "https://[::1]/p.zbot",
        "https://evil.example/p.zbot",
        "https://objects.githubusercontent.com/p.zbot",
        "javascript:alert(1)",
        "not a url",
    ] {
        assert_eq!(code(&f, url, &package()), ErrorCode::Fetch, "{url}");
    }
    assert!(f.requests().is_empty());
}

#[test]
fn redirects_go_only_to_redirect_hosts() {
    for to in [
        "https://evil.example/p.zbot",
        "https://github.com/other/repo/p.zbot",
        "http://objects.githubusercontent.com/p.zbot",
        "https://u@objects.githubusercontent.com/p.zbot",
        "https://169.254.169.254/latest/meta-data",
    ] {
        let f = MockFetch::new().reply(ASSET, MockReply::Redirect(to.to_owned()));
        assert_eq!(code(&f, ASSET, &package()), ErrorCode::Redirect, "{to}");
        assert_eq!(f.requests().len(), 1, "{to}");
    }
}

#[test]
fn at_most_three_redirects() {
    let hop = |n: u8| format!("https://objects.githubusercontent.com/{n}");
    let mut f = MockFetch::new().reply(ASSET, MockReply::Redirect(hop(1)));
    for n in 1..=3 {
        f = f.reply(&hop(n), MockReply::Redirect(hop(n + 1)));
    }
    let f = f.reply(&hop(4), body(1));
    assert_eq!(code(&f, ASSET, &package()), ErrorCode::Redirect);
    let ok = MockFetch::new()
        .reply(ASSET, MockReply::Redirect(hop(1)))
        .reply(&hop(1), MockReply::Redirect("/2".to_owned()))
        .reply(&hop(2), MockReply::Redirect(OBJECTS.to_owned()))
        .reply(OBJECTS, body(1));
    assert!(
        ok.get(ASSET, &package()).is_ok(),
        "three redirects, one relative, are fine"
    );
}

#[test]
fn private_addresses_are_refused_unless_private() {
    for ip in [
        "127.0.0.1",
        "10.0.0.5",
        "169.254.169.254",
        "fd00::1",
        "::ffff:192.168.0.1",
    ] {
        let addr: IpAddr = ip.parse().unwrap();
        let f = MockFetch::new()
            .reply(ASSET, MockReply::Redirect(OBJECTS.to_owned()))
            .resolve_to("objects.githubusercontent.com", &[addr])
            .reply(OBJECTS, body(1));
        assert_eq!(code(&f, ASSET, &package()), ErrorCode::Fetch, "{ip}");
        assert_eq!(
            f.requests(),
            [ASSET],
            "{ip}: never connected to the redirect"
        );
        assert!(f.get(ASSET, &package().allowing_private()).is_ok(), "{ip}");
    }
    let mixed: [IpAddr; 2] = ["140.82.112.3".parse().unwrap(), "10.0.0.1".parse().unwrap()];
    let f = MockFetch::new()
        .resolve_to("github.com", &mixed)
        .reply(ASSET, body(1));
    assert_eq!(
        code(&f, ASSET, &package()),
        ErrorCode::Fetch,
        "one private address is enough"
    );
}

#[test]
fn every_failure_fails() {
    let mut small = package();
    small.max_bytes = 100;
    let cases = [
        (MockReply::Status(404), ErrorCode::Fetch),
        (MockReply::Status(500), ErrorCode::Fetch),
        (
            MockReply::Fail("connection reset".to_owned()),
            ErrorCode::Fetch,
        ),
        (MockReply::Timeout, ErrorCode::Fetch),
        (body(101), ErrorCode::Limit),
    ];
    for (reply, want) in cases {
        let f = MockFetch::new().reply(ASSET, reply.clone());
        assert_eq!(code(&f, ASSET, &small), want, "{reply:?}");
    }
    assert_eq!(
        code(&MockFetch::new(), ASSET, &small),
        ErrorCode::Fetch,
        "unknown URL"
    );
    assert!(
        MockFetch::new()
            .reply(ASSET, body(100))
            .get(ASSET, &small)
            .is_ok()
    );
}

#[test]
fn proofs_stay_on_their_domain_and_read_4_kib() {
    let proof = "https://example.org/.well-known/zaun-publisher.txt";
    let policy = FetchPolicy::proof("example.org".parse().unwrap());
    assert_eq!(policy.max_bytes, 4096);
    let moved = MockFetch::new().reply(
        proof,
        MockReply::Redirect("https://evil.example/x".to_owned()),
    );
    assert_eq!(code(&moved, proof, &policy), ErrorCode::Redirect);
    let same = MockFetch::new()
        .reply(proof, MockReply::Redirect("/zaun.txt".to_owned()))
        .reply("https://example.org/zaun.txt", body(10));
    assert!(same.get(proof, &policy).is_ok());
    let big = MockFetch::new().reply(proof, body(4097));
    assert_eq!(code(&big, proof, &policy), ErrorCode::Limit);
}

#[test]
fn through_a_proxy_no_name_is_resolved_and_the_host_lists_still_apply() {
    // The scripted DNS would give a private address; through a proxy it is never asked
    // (the mock fails any lookup), and the proxy decides where to connect.
    let private: IpAddr = "10.0.0.5".parse().unwrap();
    let f = MockFetch::new()
        .through_proxy()
        .resolve_to("objects.githubusercontent.com", &[private])
        .reply(ASSET, MockReply::Redirect(OBJECTS.to_owned()))
        .reply(OBJECTS, body(1));
    assert!(f.get(ASSET, &package()).is_ok());
    let off_list = MockFetch::new().through_proxy().reply(
        ASSET,
        MockReply::Redirect("https://evil.example/p.zbot".to_owned()),
    );
    assert_eq!(code(&off_list, ASSET, &package()), ErrorCode::Redirect);
}

#[test]
fn find_tells_not_found_from_a_failure_by_status_not_text() {
    let missing = MockFetch::new().reply(ASSET, MockReply::Status(404));
    assert!(missing.find(ASSET, &package()).unwrap().is_none());
    assert_eq!(code(&missing, ASSET, &package()), ErrorCode::Fetch);
    // A failure whose text merely ends like a 404 is still a failure.
    let lying = MockFetch::new().reply(ASSET, MockReply::Fail("answered HTTP 404".to_owned()));
    assert_eq!(
        lying.find(ASSET, &package()).unwrap_err().code,
        ErrorCode::Fetch
    );
    let gone = MockFetch::new().reply(ASSET, MockReply::Status(410));
    assert!(gone.find(ASSET, &package()).is_err());
    let served = MockFetch::new().reply(ASSET, body(3));
    assert_eq!(
        served.find(ASSET, &package()).unwrap().unwrap().bytes.len(),
        3
    );
}
