//! Preview scripts: wire type numbers, listing-only pictures, and the rules across steps.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::spec::preview::PreviewComponent;
use zaun_registry::spec::{MediaPath, Preview, PreviewModal, json_depth, read};

fn component(json: &str) -> Result<PreviewComponent, serde_json::Error> {
    serde_json::from_str(json)
}

fn preview(steps: &str) -> Result<Preview, String> {
    let text = format!(r#"{{"spec":1,"title":"t","steps":[{steps}]}}"#);
    read::<Preview>("p.json", text.as_bytes()).map_err(|d| d.message)
}

const MESSAGE: &str = r#"{"kind":"bot_message","message":{"components":[{"type":1,"components":[
    {"type":2,"style":1,"label":"Go","custom_id":"go"}]}]}}"#;

#[test]
fn components_use_wire_type_numbers() {
    let button = r#"{"type":2,"style":1,"label":"Go","custom_id":"go"}"#;
    let parsed = component(button).unwrap();
    assert_eq!(parsed.kind(), 2);
    let back: serde_json::Value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(
        back,
        serde_json::from_str::<serde_json::Value>(button).unwrap()
    );
    assert!(component(r#"{"type":13,"file":"x"}"#).is_err());
    assert!(component(r#"{"type":19,"custom_id":"f"}"#).is_err());
    assert!(component(r#"{"type":10,"content":"hi","extra":1}"#).is_err());
    assert!(component(r#"{"content":"hi"}"#).is_err());
    assert!(component(r#"{"type":2,"style":9,"custom_id":"go"}"#).is_err());
    assert!(component(r#"{"type":17,"components":[]}"#).is_err());
    assert!(
        component(&format!(
            r#"{{"type":2,"style":1,"custom_id":"go","emoji":"{}"}}"#,
            "x".repeat(17)
        ))
        .is_err()
    );
}

#[test]
fn pictures_are_listing_paths_never_urls() {
    let thumb = |media: &str| component(&format!(r#"{{"type":11,"media":"{media}"}}"#));
    assert!(thumb("screenshots/a.webp").is_ok());
    for bad in [
        "https://example.org/a.png",
        "../secret.png",
        "/abs.png",
        "pic.svg",
    ] {
        assert!(thumb(bad).is_err(), "{bad}");
    }
    assert!("previews/../x.webp".parse::<MediaPath>().is_err());
}

#[test]
fn steps_refer_to_what_the_bot_showed() {
    assert!(preview(&format!(r#"{MESSAGE},{{"kind":"click","custom_id":"go"}}"#)).is_ok());
    assert!(
        preview(r#"{"kind":"click","custom_id":"go"}"#).is_err(),
        "nothing to click"
    );
    assert!(preview(&format!(r#"{MESSAGE},{{"kind":"click","custom_id":"no"}}"#)).is_err());
    assert!(
        preview(&format!(
            r#"{MESSAGE},{{"kind":"select","custom_id":"go","values":["a"]}}"#
        ))
        .is_err()
    );
    assert!(preview(r#"{"kind":"submit"}"#).is_err(), "no modal");
    assert!(preview(r#"{"kind":"click","custom_id":"a","x":1}"#).is_err());
    assert!(preview(r#"{"kind":"run_bot"}"#).is_err());
    let link = r#"{"kind":"bot_message","message":{"components":[{"type":1,"components":[
        {"type":2,"style":5,"label":"Site","custom_id":"x","url":"https://example.org"}]}]}}"#;
    assert!(preview(link).is_err(), "a link button has no custom_id");
}

#[test]
fn previews_refuse_bad_flags_spec_and_depth() {
    let flags = |n: u32| {
        preview(&format!(
            r#"{{"kind":"bot_message","message":{{"content":"x","flags":{n}}}}}"#
        ))
    };
    assert!(flags(64).is_ok() && flags(32_832).is_ok());
    assert!(flags(4_294_967_295).is_err());
    let text = r#"{"spec":99,"title":"t","steps":[{"kind":"user_message","content":"hi"}]}"#;
    assert!(read::<Preview>("p.json", text.as_bytes()).is_err());
    assert!(preview(r#"{"kind":"user_message","content":"hi"}"#).is_ok());
    let deep = format!("{}{}", "[".repeat(33), "]".repeat(33));
    assert_eq!(json_depth(deep.as_bytes()), 33);
    assert_eq!(json_depth(br#"{"a":"[[[[","b":[1]}"#), 2);
    let nested = format!(
        r#"{{"spec":1,"title":"t","steps":{}{}}}"#,
        "[".repeat(40),
        "]".repeat(40)
    );
    let err = read::<Preview>("p.json", nested.as_bytes()).unwrap_err();
    assert_eq!(err.code.as_str(), "E-LIMIT");
    let modal = r#"{"custom_id":"m","title":"T","components":[{"type":18,"label":"Name",
        "component":{"type":4,"custom_id":"name","style":1}}]}"#;
    assert!(serde_json::from_str::<PreviewModal>(modal).is_ok());
}
