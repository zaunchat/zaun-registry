//! Bounded text and lists: the probes from review must all be refused while parsing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::spec::{Date, Listing, Namespace, Publisher, ReleasesFile, read};

const LISTING: &str = r#"
publisher = "a"
summary = "SUMMARY"
categories = ["fun"]
license = "MIT"
[source]
repo = "https://github.com/a/b"
"#;

fn listing(summary: &str, extra: &str) -> Result<Listing, String> {
    let text = format!("{extra}\n{}", LISTING.replace("SUMMARY", summary));
    read::<Listing>("listing.toml", text.as_bytes()).map_err(|d| d.message)
}

#[test]
fn listing_text_is_bounded_and_visible() {
    assert!(listing("Pings.", "").is_ok());
    assert!(listing(&"x".repeat(141), "").is_err());
    assert!(listing("Line\\nbreak", "").is_err());
    assert!(listing("Victim\u{202e}", "").is_err());
    assert!(listing("Pings.", r#"tags = ["fun", "fun"]"#).is_err());
    let five = r#"categories = ["fun", "fun", "fun", "fun", "fun"]"#;
    let text = LISTING
        .replace(r#"categories = ["fun"]"#, five)
        .replace("SUMMARY", "s");
    assert!(read::<Listing>("l", text.as_bytes()).is_err());
}

const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn publisher(body: &str) -> Result<Publisher, String> {
    read::<Publisher>("p.toml", body.as_bytes()).map_err(|d| d.message)
}

#[test]
fn publisher_files_refuse_duplicates_and_empty_names() {
    let maint = "[[maintainers]]\nlogin = \"a\"\ngithub_id = 1\n";
    let key = format!("[[keys]]\nid = \"{KEY}\"\nadded = \"2026-12-01\"\nstatus = \"active\"\n");
    assert!(publisher(&format!("name = \"A\"\n{maint}{key}")).is_ok());
    assert!(publisher(&format!("name = \"\"\n{maint}{key}")).is_err());
    assert!(publisher(&format!("name = \"Victim Inc\u{202e}\"\n{maint}{key}")).is_err());
    assert!(publisher(&format!("name = \"A\"\n{maint}{maint}{key}")).is_err());
    let revoked = key.replace("active", "revoked") + "revoked = \"2026-12-02\"\n";
    assert!(
        publisher(&format!("name = \"A\"\n{maint}{key}{revoked}")).is_err(),
        "same key twice"
    );
    assert!(
        publisher(&format!("name = \"A\"\n{maint}")).is_err(),
        "no key"
    );
    let claim = |name: &str, id: &str| format!("[[namespaces]]\nname = \"{name}\"\n{id}");
    let ok = claim("io.github.a", "github_id = 1\n");
    assert!(publisher(&format!("name = \"A\"\n{maint}{ok}{key}")).is_ok());
    let stranger = claim("io.github.a", "github_id = 2\n");
    assert!(publisher(&format!("name = \"A\"\n{maint}{stranger}{key}")).is_err());
    let unproved = claim("io.github.a", "");
    assert!(publisher(&format!("name = \"A\"\n{maint}{unproved}{key}")).is_err());
}

#[test]
fn namespaces_are_never_public_suffixes() {
    assert!("io.github".parse::<Namespace>().is_err());
    assert!("io.github.alice".parse::<Namespace>().is_ok());
    assert!("io.github.alice.bots".parse::<Namespace>().is_err());
    let a: Namespace = "org.example".parse().unwrap();
    let b: Namespace = "org.example.bots".parse().unwrap();
    assert!(a.overlaps(&b) && !a.overlaps(&"org.examples".parse().unwrap()));
    assert_eq!(b.domain().as_deref(), Some("bots.example.org"));
}

#[test]
fn dates_are_calendar_days() {
    assert!("2028-02-29".parse::<Date>().is_ok());
    for bad in [
        "2026-02-29",
        "2026-02-31",
        "2026-04-31",
        "2026-13-01",
        "2026-1-01",
    ] {
        assert!(bad.parse::<Date>().is_err(), "{bad}");
    }
}

#[test]
fn release_rows_follow_version_rules() {
    let row = |v: &str, ch: &str| {
        format!(
            "[[release]]\nversion = \"{v}\"\nchannel = \"{ch}\"\nurl = \"https://github.com/a/b/x.zbot\"\n\
             sha3 = \"{h}\"\nheader_hash = \"{h}\"\nsize = 1\nkey = \"{KEY}\"\nsource_rev = \"{r}\"\n\
             date = \"2026-12-01\"\n",
            h = "0".repeat(64),
            r = "a".repeat(40)
        )
    };
    let file = |rows: &[String]| read::<ReleasesFile>("r.toml", rows.concat().as_bytes());
    assert!(file(&[row("1.0.0", "stable"), row("1.1.0-beta.1", "prerelease")]).is_ok());
    assert!(file(&[row("1.1.0-beta.1", "prerelease"), row("1.0.1", "stable")]).is_ok());
    assert!(file(&[row("1.0.0", "prerelease")]).is_err(), "channel");
    assert!(
        file(&[row("1.0.0", "stable"), row("1.0.0", "stable")]).is_err(),
        "twice"
    );
    assert!(
        file(&[row("1.1.0", "stable"), row("1.0.1", "stable")]).is_err(),
        "lower"
    );
    assert!(file(&[row("1.1.0", "stable"), row("1.1.0-rc.1", "prerelease")]).is_err());
    let yanked = row("1.0.0", "stable") + "yanked = \"\"\n";
    assert!(file(&[yanked]).is_err(), "empty yank reason");
}

#[test]
fn versions_and_namespaces_follow_host_rules() {
    use zaun_registry::spec::{AppId, Channel, Version};
    let v = |s: &str| s.parse::<Version>().unwrap();
    assert_eq!(v("1.2.3").channel(), Channel::Stable);
    assert_eq!(v("1.2.3-beta.1").channel(), Channel::Prerelease);
    assert!("1.2.3+build".parse::<Version>().is_err());
    assert!("01.2.3".parse::<Version>().is_err());
    assert!(v("1.10.0").precedence(&v("1.9.0")).is_gt());
    let ns: Namespace = "io.github.alice".parse().unwrap();
    let id = |s: &str| s.parse::<AppId>().unwrap();
    assert!(ns.contains(&id("io.github.alice.ping")) && ns.contains(&id("io.github.alice")));
    assert!(!ns.contains(&id("io.github.alicebot.ping")));
    assert!(toml::from_str::<ReleasesFile>("").is_ok());
    assert!(toml::from_str::<ReleasesFile>("[[releases]]").is_err());
}
