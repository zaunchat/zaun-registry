//! Staging: which publisher files a publish run re-hosts, and that each is fetched from the
//! row's url and verified against the merged row first.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;

use support::registry::{Files, asset_url, package, row, serving, upload_url};
use zaun_registry::build::{BuildInput, FetchSource, Published, build, stage};
use zaun_registry::fetch::MockFetch;
use zaun_registry::spec::{History, HttpsUrl, read};

fn rows(v1: &[u8], v2: &[u8]) -> String {
    format!("{}{}", row("1.0.0", v1), row("1.1.0", v2))
}

#[test]
fn every_row_not_yet_published_is_fetched_from_its_url_and_verified() {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let files = Files::base("private", Some(&rows(&v1, &v2)));
    let loaded = files.load();
    let fetch = serving(&[
        (upload_url("1.0.0"), v1.clone()),
        (upload_url("1.1.0"), v2.clone()),
    ]);
    let done = stage(&loaded.state, None, &fetch);
    let (staged, errors) = (done.staged, done.diagnostics);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(done.left_out.is_empty());
    let names: Vec<_> = staged.iter().map(|s| (s.tag(), s.asset())).collect();
    assert_eq!(
        names,
        [
            (
                "io.github.example.ping@1.0.0".to_owned(),
                "io.github.example.ping-1.0.0.zbot".to_owned()
            ),
            (
                "io.github.example.ping@1.1.0".to_owned(),
                "io.github.example.ping-1.1.0.zbot".to_owned()
            ),
        ]
    );
    assert_eq!(staged[0].bytes, v1);

    // Once 1.0.0 is published, only 1.1.0 is staged.
    let first = Files::base("private", Some(&row("1.0.0", &v1))).load();
    let policy = first.state.registry.as_ref().unwrap().policy.clone();
    let hosted = serving(&[(asset_url("1.0.0"), v1.clone())]);
    let base: HttpsUrl = support::registry::ASSETS.parse().unwrap();
    let out = build(&BuildInput {
        repo: &first.state,
        packages: &FetchSource::new(&hosted, &policy),
        asset_base: &base,
        now: support::registry::NOW,
        previous: None,
        fetch: None,
    })
    .unwrap();
    let histories: BTreeMap<String, History> = out
        .histories
        .iter()
        .map(|(p, b)| {
            let h: History = read(p, b).unwrap();
            (h.app_id.to_string(), h)
        })
        .collect();
    let previous = Published {
        catalog: out.catalog,
        histories,
    };
    let done = stage(&loaded.state, Some(&previous), &fetch);
    let (staged, errors) = (done.staged, done.diagnostics);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(staged.len(), 1);
    assert_eq!(staged[0].row.version.as_str(), "1.1.0");
}

#[test]
fn a_file_that_changed_after_review_or_cannot_be_fetched_is_not_staged() {
    let (v1, v2) = (
        package("1.0.0", "publisher-a", ""),
        package("1.1.0", "publisher-a", ""),
    );
    let files = Files::base("private", Some(&rows(&v1, &v2)));
    let loaded = files.load();
    // 1.0.0's url now serves 1.1.0's bytes; 1.1.0 is not served at all.
    let fetch = serving(&[(upload_url("1.0.0"), v2)]);
    let done = stage(&loaded.state, None, &fetch);
    let (staged, errors) = (done.staged, done.diagnostics);
    assert!(staged.is_empty());
    // Both rows are named as left out, so no caller has to read the messages.
    let tags: Vec<_> = done.left_out.iter().map(|l| l.tag()).collect();
    assert_eq!(
        tags,
        [
            "io.github.example.ping@1.0.0",
            "io.github.example.ping@1.1.0"
        ]
    );
    let codes: Vec<_> = errors.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, ["E-DIGEST", "E-FETCH"]);
    assert!(
        errors
            .iter()
            .all(|d| d.file.as_deref() == Some("bots/io.github.example.ping/releases.toml"))
    );
    let none = stage(&loaded.state, None, &MockFetch::new());
    assert_eq!(none.diagnostics.len(), 2);
    assert_eq!(none.left_out.len(), 2);
}

#[test]
fn a_row_signed_by_a_key_the_publisher_does_not_list_is_not_staged() {
    let v1 = package("1.0.0", "publisher-b", "");
    let files = Files::base("private", Some(&row("1.0.0", &v1)));
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    let done = stage(&files.load().state, None, &fetch);
    assert!(done.staged.is_empty());
    assert_eq!(done.diagnostics[0].code.as_str(), "E-KEY-UNKNOWN");
    assert_eq!(done.left_out[0].tag(), "io.github.example.ping@1.0.0");
}
