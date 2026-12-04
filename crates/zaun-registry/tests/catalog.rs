//! Catalog and history JSON: what clients accept and refuse.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::spec::{Catalog, History, read};

const KEY_ID: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const HEX: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const DAY: u64 = 86_400;

fn release(version: &str, manifest_extra: &str) -> String {
    format!(
        r#"{{"version":"{version}","channel":"stable","date":"2026-12-01",
        "url":"https://github.com/r/b/releases/download/a%40{version}/a-{version}.zbot",
        "sha3":"{HEX}","size":10,"header_hash":"{HEX}","manifest_sha3":"{HEX}","key":"{KEY_ID}",
        "world":"zaun:bot/bot@0.2.0","created_at":1,
        "manifest":{{"app_id":"io.github.a.ping","version":"{version}","name":"Ping",{manifest_extra}
            "permissions":"65536","capabilities":{{"network":["api.example.org"]}}}},
        "delta":{{"from":"1.0.0","network_added":["api.example.org"]}},
        "source":{{"repo":"https://github.com/a/ping","repo_id":7,"rev":"{}"}}}}"#,
        "a".repeat(40)
    )
}

fn catalog_with(top: &str, listing: &str, stable: &str) -> String {
    format!(
        r#"{{"spec":1,{top}
        "registry":{{"id":"{KEY_ID}","name":"R","profile":"community",
            "catalog_url":"https://r.example/catalog.json",
            "artifact_hosts":["github.com"],"redirect_hosts":["objects.githubusercontent.com"]}},
        "serial":{s},"issued_at":{s},"expires":{e},
        "bots":[{{"app_id":"io.github.a.ping",
            "listing":{{"publisher":"a","summary":"s","categories":["fun"],"license":"MIT",
                {listing}"source":{{"repo":"https://github.com/a/ping"}}}},
            "files":[{{"path":"README.md","sha3":"{HEX}","size":1}}],
            "latest":{{"stable":{stable}}},
            "history":{{"sha3":"{HEX}","releases":1}}}}],
        "publishers":[{{"handle":"a","publisher":{{"name":"A",
            "maintainers":[{{"login":"a","github_id":1}}],
            "keys":[{{"id":"{KEY_ID}","added":"2026-12-01","status":"active"}}]}},
            "verified_namespaces":[]}}],
        "advisories":[],"collections":[],"revoked_keys":[]}}"#,
        s = 100 * DAY,
        e = 130 * DAY,
    )
}

fn catalog(top: &str, listing: &str) -> String {
    catalog_with(top, listing, &release("1.1.0", ""))
}

fn parse(text: &str) -> Result<Catalog, String> {
    read::<Catalog>("catalog.json", text.as_bytes()).map_err(|d| d.code.as_str().to_owned())
}

#[test]
fn catalog_reads_and_ignores_unknown_fields_of_its_own_objects() {
    let parsed = parse(&catalog("", "")).unwrap();
    let stable = parsed.bots[0].latest.stable.as_ref().unwrap();
    assert_eq!(stable.manifest.manifest().name, "Ping");
    assert!(stable.delta.as_ref().unwrap().widens());
    let json = serde_json::to_string(&parsed).unwrap();
    assert_eq!(parse(&json).unwrap(), parsed);
    assert!(parse(&catalog(r#""mirror":"x","#, "")).is_ok());
    assert_eq!(
        parse(&catalog("", r#""verified":true,"#)).unwrap_err(),
        "E-PARSE"
    );
    assert_eq!(
        parse(&catalog("", "").replacen(r#""spec":1"#, r#""spec":2"#, 1)).unwrap_err(),
        "E-CATALOG-SPEC"
    );
}

#[test]
fn catalog_keeps_manifest_members_it_does_not_know() {
    let text = catalog_with("", "", &release("1.1.0", r#""future_capability":true,"#));
    let parsed = parse(&text).unwrap();
    let manifest = &parsed.bots[0].latest.stable.as_ref().unwrap().manifest;
    assert_eq!(manifest.unknown_members(), ["future_capability"]);
    let again = serde_json::to_string(&parsed).unwrap();
    assert!(
        again.contains("future_capability"),
        "never silently dropped"
    );
}

#[test]
fn catalog_consistency_is_checked() {
    let wrong_version = release("1.1.0", "").replacen(
        r#""version":"1.1.0","channel""#,
        r#""version":"1.2.0","channel""#,
        1,
    );
    assert_eq!(
        parse(&catalog_with("", "", &wrong_version)).unwrap_err(),
        "E-CATALOG-INVALID"
    );
    let off_host =
        release("1.1.0", "").replace("https://github.com/r/b", "https://evil.example/r/b");
    assert_eq!(
        parse(&catalog_with("", "", &off_host)).unwrap_err(),
        "E-CATALOG-INVALID"
    );
    let bidi = release("1.1.0", "").replace(r#""name":"Ping""#, r#""name":"Pi\u202eng""#);
    assert_eq!(
        parse(&catalog_with("", "", &bidi)).unwrap_err(),
        "E-CATALOG-INVALID"
    );
    let absolute = catalog("", "").replace(
        r#""path":"README.md""#,
        r#""path":"https://evil.example/x""#,
    );
    assert_eq!(parse(&absolute).unwrap_err(), "E-PARSE");
}

#[test]
fn history_matches_its_catalog_entry() {
    let c = parse(&catalog("", "")).unwrap();
    let text = |r: &str| format!(r#"{{"spec":1,"app_id":"io.github.a.ping","releases":[{r}]}}"#);
    let history: History = read("h.json", text(&release("1.1.0", "")).as_bytes()).unwrap();
    assert!(history.check(&c.bots[0]).is_ok());
    let other: History = read(
        "h.json",
        text(&release("1.1.0", "").replace(KEY_ID, &format!("{}E", "A".repeat(42)))).as_bytes(),
    )
    .unwrap();
    assert_eq!(
        other.check(&c.bots[0]).unwrap_err().code.as_str(),
        "E-CATALOG-INVALID"
    );
}
