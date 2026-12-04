//! Look-alike names and reserved words (SEC-11, SEC-30).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use zaun_registry::ErrorCode;
use zaun_registry::confusable::{
    check_confusable, check_reserved_word, confusable_with, reserved_word, skeleton,
};

#[test]
fn look_alikes_share_a_skeleton() {
    let existing = ["Ping", "Weather Bot", "alice"];
    for name in [
        "\u{420}ing",
        "PING",
        "ping",
        "P\u{456}ng",
        "Weather B\u{43e}t",
        "a1ice",
        "AIice",
    ] {
        assert!(
            confusable_with(name, existing).is_some(),
            "{name} should look like an existing name"
        );
    }
    for name in ["Pong", "Weather", "bob"] {
        assert_eq!(confusable_with(name, existing), None, "{name}");
    }
    assert_eq!(skeleton("\u{420}ing"), skeleton("ping"));
}

#[test]
fn confusable_reports_the_other_name() {
    let e = check_confusable("\u{420}ing", ["Ping"]).unwrap_err();
    assert_eq!(e.code, ErrorCode::Confusable);
    assert!(e.message.contains("Ping"));
}

#[test]
fn reserved_words_in_any_case_and_disguise() {
    for name in [
        "Zaun Helper",
        "ZAUN",
        "zaunbot",
        "Z\u{430}un",
        "Official Ping",
        "0fficial",
        "OFFICIAL",
    ] {
        assert!(reserved_word(name).is_some(), "{name}");
    }
    for name in ["Ping", "Zen", "Offical-ish"] {
        assert_eq!(reserved_word(name), None, "{name}");
    }
    assert_eq!(
        check_reserved_word("ZAUN").unwrap_err().code,
        ErrorCode::ReservedWord
    );
}
