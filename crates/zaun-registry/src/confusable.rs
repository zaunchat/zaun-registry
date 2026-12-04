//! Names that look alike: the Unicode confusable skeleton (UTS #39) of bot names, publisher
//! names and handles, and the reserved words "Zaun" and "Official".
//!
//! Case never tells two names apart: `PING`, `Ping` and the Cyrillic `Рing` all look like
//! `ping`. This is stricter than the bare UTS #39 skeleton, which is case-sensitive.

use unicode_security::confusable_detection::skeleton as uts39_skeleton;

use crate::error::{Diagnostic, ErrorCode};

/// Words only the Zaun project may use in a name, unless a registry maintainer overrides.
pub const RESERVED_WORDS: [&str; 2] = ["zaun", "official"];

/// The UTS #39 skeleton (NFD, confusable mapping, NFD again) of `name` lower-cased.
#[must_use]
pub fn skeleton(name: &str) -> String {
    uts39_skeleton(&name.to_lowercase()).collect()
}

/// The two forms a name is compared in: [`skeleton`], and the skeleton of the name mapped
/// first, then lower-cased. The second keeps confusions that lower-casing alone would hide
/// (capital `I` and `l`, `0` and `O`); the first ignores case.
#[must_use]
pub fn skeletons(name: &str) -> [String; 2] {
    let mapped: String = uts39_skeleton(name).collect();
    [skeleton(name), skeleton(&mapped)]
}

/// Whether `a` and `b` look alike: some form of one equals some form of the other.
#[must_use]
pub fn look_alike(a: &str, b: &str) -> bool {
    let (x, y) = (skeletons(a), skeletons(b));
    x.iter().any(|s| y.contains(s))
}

/// The first of `existing` that looks like `name`, if any. The caller passes only other
/// publishers' names: a publisher may reuse its own.
#[must_use]
pub fn confusable_with<'a, I>(name: &str, existing: I) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    existing
        .into_iter()
        .find(|other| look_alike(name, other))
        .map(str::to_owned)
}

/// The reserved word `name` contains after confusable mapping, in any case, if any.
#[must_use]
pub fn reserved_word(name: &str) -> Option<&'static str> {
    let forms = skeletons(name);
    RESERVED_WORDS
        .into_iter()
        .find(|word| forms.iter().any(|f| f.contains(&skeleton(word))))
}

/// `E-CONFUSABLE` when `name` looks like one of `existing` (other publishers' names).
///
/// # Errors
/// `E-CONFUSABLE`, naming the look-alike.
pub fn check_confusable<'a, I>(name: &str, existing: I) -> Result<(), Diagnostic>
where
    I: IntoIterator<Item = &'a str>,
{
    match confusable_with(name, existing) {
        None => Ok(()),
        Some(other) => Err(Diagnostic::error(
            ErrorCode::Confusable,
            format!("{name:?} looks like {other:?}, which another publisher already uses"),
        )),
    }
}

/// `E-RESERVED-WORD` when `name` contains "Zaun" or "Official" after confusable mapping.
///
/// # Errors
/// `E-RESERVED-WORD`, naming the word.
pub fn check_reserved_word(name: &str) -> Result<(), Diagnostic> {
    match reserved_word(name) {
        None => Ok(()),
        Some(word) => Err(Diagnostic::error(
            ErrorCode::ReservedWord,
            format!("{name:?} contains the reserved word {word:?}"),
        )),
    }
}
