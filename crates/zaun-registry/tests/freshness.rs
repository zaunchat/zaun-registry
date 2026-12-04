//! Catalog freshness: lifetime, clock and serial bounds every client applies.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::spec::{Catalog, Freshness, Seen, Sha3Hex};

const DAY: u64 = 86_400;

fn catalog() -> Catalog {
    let key = "A".repeat(43);
    let text = format!(
        r#"{{"spec":1,"registry":{{"id":"{key}","name":"R","profile":"private",
        "catalog_url":"https://r.example/catalog.json","artifact_hosts":["github.com"],
        "redirect_hosts":["objects.githubusercontent.com"]}},
        "serial":{s},"issued_at":{s},"expires":{e},"bots":[],"publishers":[],
        "advisories":[],"collections":[],"revoked_keys":[]}}"#,
        s = 100 * DAY,
        e = 130 * DAY
    );
    serde_json::from_str(&text).unwrap()
}

#[test]
fn freshness_bounds_clock_lifetime_and_serial() {
    let c = catalog();
    let sha = |b: u8| Sha3Hex::from_bytes(&[b; 32]);
    assert_eq!(
        c.freshness(&sha(1), 100 * DAY, None).unwrap(),
        Freshness::Current
    );
    assert_eq!(
        c.freshness(&sha(1), 130 * DAY, None).unwrap(),
        Freshness::Expired
    );
    let code = |r: Result<Freshness, zaun_registry::Diagnostic>| r.unwrap_err().code.as_str();
    assert_eq!(
        code(c.freshness(&sha(1), 98 * DAY, None)),
        "E-CATALOG-FUTURE"
    );
    let seen = |serial, b| Seen {
        serial,
        sha3: sha(b),
    };
    assert_eq!(
        code(c.freshness(&sha(1), 100 * DAY, Some(&seen(c.serial + 1, 1)))),
        "E-CATALOG-SERIAL"
    );
    assert_eq!(
        code(c.freshness(&sha(1), 100 * DAY, Some(&seen(c.serial, 2)))),
        "E-CATALOG-SERIAL"
    );
    assert!(
        c.freshness(&sha(1), 100 * DAY, Some(&seen(c.serial, 1)))
            .is_ok()
    );
    let mut long = c.clone();
    long.expires = long.issued_at + 46 * DAY;
    assert_eq!(
        code(long.freshness(&sha(1), 100 * DAY, None)),
        "E-CATALOG-LIFETIME"
    );
    long.expires = long.issued_at;
    assert_eq!(
        code(long.freshness(&sha(1), 100 * DAY, None)),
        "E-CATALOG-LIFETIME"
    );
}
