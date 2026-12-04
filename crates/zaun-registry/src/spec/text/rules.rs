//! Which characters publisher text may hold. The Unicode data comes from ICU, so no table is
//! typed by hand.

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::{BidiControl, DefaultIgnorableCodePoint, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};

/// How strict a text field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// Names and titles: one line, no invisible character at all.
    Name,
    /// Prose on one line: ZWNJ, ZWJ and variation selectors are allowed, because scripts and
    /// emoji need them.
    Line,
    /// Prose on several lines (Markdown): as `Line`, plus line breaks and tabs.
    Lines,
}

/// Invisible characters prose may keep: ZWNJ, ZWJ, text and emoji presentation selectors.
const PROSE_JOINERS: [char; 4] = ['\u{200c}', '\u{200d}', '\u{fe0e}', '\u{fe0f}'];

/// Why `c` is not allowed in `class`, if it is not.
fn refusal(c: char, class: Class) -> Option<&'static str> {
    use GeneralCategory as G;
    if class == Class::Lines && matches!(c, '\n' | '\r' | '\t') {
        return None;
    }
    if CodePointSetData::new::<BidiControl>().contains(c) {
        return Some("a bidirectional control character");
    }
    match CodePointMapData::<GeneralCategory>::new().get(c) {
        G::Control => return Some("a control character or line break"),
        G::LineSeparator | G::ParagraphSeparator => return Some("a line separator"),
        G::PrivateUse | G::Surrogate => return Some("a private-use character"),
        _ => {}
    }
    let invisible = CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(c);
    let allowed = class != Class::Name && PROSE_JOINERS.contains(&c);
    (invisible && !allowed).then_some("an invisible character")
}

/// Checks `text` against `class` and a length of `min..=max` Unicode scalar values.
pub(crate) fn check(text: &str, class: Class, min: usize, max: usize) -> Result<(), String> {
    let len = text.chars().count();
    if !(min..=max).contains(&len) {
        return Err(format!("use {min}-{max} characters (this has {len})"));
    }
    if let Some((i, why)) = text
        .chars()
        .enumerate()
        .find_map(|(i, c)| refusal(c, class).map(|why| (i, why)))
    {
        return Err(format!("character {} is {why}", i + 1));
    }
    if class != Class::Lines && text.trim() != text {
        return Err("remove spaces at the start and end".to_owned());
    }
    if !ComposingNormalizerBorrowed::new_nfc().is_normalized(text) {
        return Err("use Unicode NFC (composed) form".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Class, check};

    #[test]
    fn refuses_hidden_and_direction_characters() {
        for bad in [
            "a\u{202e}b",
            "a\u{200b}b",
            "a\u{2060}b",
            "a\u{ad}b",
            "a\nb",
            "a\u{e000}",
        ] {
            assert!(check(bad, Class::Line, 1, 10).is_err(), "{bad:?}");
        }
        assert!(check("e\u{301}", Class::Line, 1, 10).is_err(), "not NFC");
        assert!(check(" a", Class::Name, 1, 10).is_err());
        assert!(check("❤\u{fe0f}", Class::Line, 1, 10).is_ok());
        assert!(check("❤\u{fe0f}", Class::Name, 1, 10).is_err());
        assert!(check("a\n\nb", Class::Lines, 1, 10).is_ok());
        assert!(check("Zaun Ping", Class::Name, 1, 9).is_ok());
        assert!(check("Zaun Ping", Class::Name, 1, 8).is_err());
    }
}
