//! The JSON form of findings and review summaries: what `zreg validate --pr --report-out`
//! writes and `zreg review` reads back.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::registry::{
    AUTHOR, Files, event, github, package, row, serving, upload_url, validate,
};
use zaun_registry::validate::ReviewSummary;
use zaun_registry::{Diagnostic, ErrorCode};

#[test]
fn findings_and_summaries_round_trip() {
    let v1 = package(
        "1.0.0",
        "publisher-a",
        r#","capabilities":{"network":["api.example.org"]}"#,
    );
    let base = Files::base("private", None);
    let head = base.clone().bot(&row("1.0.0", &v1));
    let fetch = serving(&[(upload_url("1.0.0"), v1)]);
    let report = validate(&base, &head, &event(AUTHOR, &[]), &github(), &fetch, None);
    assert!(report.passed(), "{:?}", report.diagnostics);
    let json = serde_json::to_string(&report.summary).unwrap();
    let back: ReviewSummary = serde_json::from_str(&json).unwrap();
    assert_eq!(back, report.summary);
    assert_eq!(back.to_markdown(&[]), report.summary.to_markdown(&[]));

    let d = Diagnostic::warning(ErrorCode::Confusable, "looks like `Ping`").in_file("x.toml");
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["code"], "E-CONFUSABLE");
    assert_eq!(json["severity"], "warning");
    assert_eq!(serde_json::from_value::<Diagnostic>(json).unwrap(), d);
    let unknown = r#"{"code":"E-NOPE","severity":"error","message":"m","hint":"h"}"#;
    assert!(serde_json::from_str::<Diagnostic>(unknown).is_err());
    assert_eq!(ErrorCode::parse("E-FETCH"), Some(ErrorCode::Fetch));
}
