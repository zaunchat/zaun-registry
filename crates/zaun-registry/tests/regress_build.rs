//! Regressions from the Phase 1 reviews, at build: rows signed by unlisted keys, published
//! releases that fail to build, revocations after a transfer, copied key ids, collections.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod adversarial_common;
mod support;

use adversarial_common::{build_at, build_clean, errors, left_out, published, verify, whole};
use support::registry::{
    BOT, Files, NOW, asset_url, key_id, package, publisher_toml, row, serving,
};
use zaun_registry::fetch::MockReply;

const ROWS: &str = "bots/io.github.example.ping/releases.toml";

/// `name`'s publisher file: account `login`/`id`, namespace `io.github.<login>`, `keys`.
fn other(login: &str, id: u64, keys: &[(&str, &str)]) -> String {
    publisher_toml(keys)
        .replace("\"Example\"", &format!("\"{login} bots\""))
        .replace(
            "login = \"example\"\ngithub_id = 1000001",
            &format!("login = \"{login}\"\ngithub_id = {id}"),
        )
        .replace(
            "io.github.example\"\ngithub_id = 1000001",
            &format!("io.github.{login}\"\ngithub_id = {id}"),
        )
}

#[test]
fn a_row_signed_by_a_key_the_publisher_never_listed_is_left_out() {
    let v1 = package("1.0.0", "publisher-a", "");
    let rogue = package("1.1.0", "publisher-b", "");
    let v3 = package("1.2.0", "publisher-a", "");
    let rows = format!(
        "{}{}{}",
        row("1.0.0", &v1),
        row("1.1.0", &rogue),
        row("1.2.0", &v3)
    );
    let files = Files::base("private", Some(&rows));
    assert_eq!(errors(&whole(&files, None)), Vec::<&str>::new());
    let fetch = serving(&[
        (asset_url("1.0.0"), v1),
        (asset_url("1.1.0"), rogue),
        (asset_url("1.2.0"), v3),
    ]);
    let out = build_at(&files, &fetch, None, NOW).unwrap();
    assert_eq!(errors(&out.diagnostics), Vec::<&str>::new());
    assert_eq!(left_out(&out.diagnostics), ["E-KEY-UNKNOWN"]);
    let latest = out.catalog.bots[0].latest.stable.as_ref().unwrap();
    assert_eq!(
        (latest.version.as_str(), latest.key),
        ("1.2.0", key_id("publisher-a"))
    );
    // The refused row never counts as the previous key.
    assert!(!latest.key_changed);
    assert_eq!(out.catalog.bots[0].history.releases, 2);
}

#[test]
fn a_bot_whose_publisher_file_is_missing_is_left_out_with_an_error() {
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1))).with(
        &format!("{BOT}/listing.toml"),
        &support::registry::LISTING.replace("\"example\"", "\"nobody\""),
    );
    let out = build_at(&files, &serving(&[(asset_url("1.0.0"), v1)]), None, NOW).unwrap();
    assert_eq!(errors(&out.diagnostics), ["E-PARSE"]);
    assert!(out.catalog.bots.is_empty());
}

#[test]
fn a_published_release_that_fails_to_build_stops_publishing() {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let files = Files::base(
        "private",
        Some(&format!("{}{}", row("1.0.0", &v1), row("1.1.0", &v2))),
    );
    let fetch = serving(&[(asset_url("1.0.0"), v1.clone()), (asset_url("1.1.0"), v2)]);
    let prev = published(&build_clean(&files, &fetch));
    let flaky =
        serving(&[(asset_url("1.0.0"), v1)]).reply(&asset_url("1.1.0"), MockReply::Status(503));
    let found = errors(&build_at(&files, &flaky, Some(&prev), NOW + 60).unwrap_err());
    assert_eq!(found, ["E-FETCH", "E-APPEND-ONLY"]);
    // Without a previous catalog, the same failure only leaves the release out, with a
    // warning, so the rest of the catalog is still signed.
    let first = build_at(&files, &flaky, None, NOW).unwrap();
    assert_eq!(errors(&first.diagnostics), Vec::<&str>::new());
    assert_eq!(left_out(&first.diagnostics), ["E-FETCH"]);
}

#[test]
fn a_revocation_survives_a_transfer_and_a_copied_key_never_revokes() {
    let v1 = package("1.0.0", "publisher-a", "");
    let fetch = serving(&[(asset_url("1.0.0"), v1.clone())]);
    let before = Files::base("private", Some(&row("1.0.0", &v1))).with(
        "publishers/newco.toml",
        &other("newco", 77, &[("publisher-c", "active")]),
    );
    let prev = published(&build_clean(&before, &fetch));
    // The bot moved to `newco`, keeping its published release; its old publisher then
    // revoked the key that signed it.
    let moved = before
        .clone()
        .with(
            "publishers/example.toml",
            &publisher_toml(&[("publisher-a", "revoked")]),
        )
        .with(
            "publishers/newco.toml",
            &other("newco", 77, &[("publisher-c", "active")]),
        )
        .with(
            &format!("{BOT}/listing.toml"),
            &support::registry::LISTING.replace("\"example\"", "\"newco\""),
        );
    let state = moved.load().state;
    assert!(
        state
            .proven_keys("example")
            .contains(&key_id("publisher-a"))
    );
    assert!(!state.proven_keys("newco").contains(&key_id("publisher-a")));
    let out = build_at(&moved, &fetch, Some(&prev), NOW + 60).unwrap();
    let revoked: Vec<_> = out.catalog.revoked_keys.iter().map(|k| k.id).collect();
    assert_eq!(revoked, [key_id("publisher-a")]);
    assert!(
        out.catalog.bots[0].latest.stable.is_none(),
        "a revoked key's release is never latest"
    );
    // Someone who copied the key id before it was proven marks it revoked: nothing happens.
    let copied = Files::base("private", Some(&row("1.0.0", &v1))).with(
        "publishers/mallory.toml",
        &other("mallory", 2_000_002, &[("publisher-a", "revoked")]),
    );
    let out = build_at(&copied, &fetch, None, NOW).unwrap();
    assert!(out.catalog.revoked_keys.is_empty());
    assert!(out.catalog.bots[0].latest.stable.is_some());
}

#[test]
fn collections_name_only_listed_bots() {
    let v1 = package("1.0.0", "publisher-a", "");
    let collection =
        "title = \"Picks\"\nbots = [\"io.github.example.ping\", \"io.github.example.gone\"]\n";
    let files = Files::base("private", Some(&row("1.0.0", &v1)))
        .with("collections/picks.toml", collection)
        .with(
            "collections/empty.toml",
            "title = \"Empty\"\nbots = [\"io.github.example.gone\"]\n",
        );
    let fetch = serving(&[(asset_url("1.0.0"), v1)]);
    let out = build_at(&files, &fetch, None, NOW).unwrap();
    assert_eq!(errors(&out.diagnostics), Vec::<&str>::new());
    assert_eq!(out.catalog.collections.len(), 1);
    assert_eq!(out.catalog.collections[0].collection.bots.len(), 1);
}

#[test]
fn a_history_file_is_trusted_only_through_the_verified_catalog() {
    use zaun_registry::signing::verify_history;
    let v1 = package("1.0.0", "publisher-a", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1)));
    let out = build_clean(&files, &serving(&[(asset_url("1.0.0"), v1)]));
    let verified = verify(&out, NOW).unwrap();
    let app = "io.github.example.ping";
    let bytes = &out.histories[&format!("history/{app}.json")];
    assert_eq!(
        verify_history(&verified, app, bytes)
            .unwrap()
            .releases
            .len(),
        1
    );
    let mut changed = bytes.clone();
    changed.push(b' ');
    let code = |r: Result<_, zaun_registry::Diagnostic>| r.unwrap_err().code.as_str();
    assert_eq!(
        code(verify_history(&verified, app, &changed)),
        "E-HISTORY-HASH"
    );
    assert_eq!(
        code(verify_history(&verified, "io.github.example.nope", bytes)),
        "E-CATALOG-INVALID"
    );
    let _ = ROWS;
}
