//! Plain values: dates, digests, git revisions, worlds and licence expressions.

use super::checked::{checked_string, string_schema};

fn hex(text: &str, len: usize) -> Result<(), String> {
    let ok = text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    ok.then_some(())
        .ok_or_else(|| format!("use {len} lowercase hex digits"))
}

/// Lowercase hex of `bytes`.
#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    out
}

/// `YYYY-MM-DD` naming a real day of the proleptic Gregorian calendar.
fn date(t: &str) -> Result<(), String> {
    let field = |r: std::ops::Range<usize>| {
        t.get(r)
            .filter(|d| d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse::<u32>().ok())
    };
    let parts = (t.len() == 10 && t.get(4..5) == Some("-") && t.get(7..8) == Some("-"))
        .then(|| Some((field(0..4)?, field(5..7)?, field(8..10)?)))
        .flatten();
    let Some((year, month, day)) = parts else {
        return Err("use YYYY-MM-DD".to_owned());
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err("the month must be 01-12".to_owned()),
    };
    (1..=days)
        .contains(&day)
        .then_some(())
        .ok_or_else(|| format!("{t} is not a day of the calendar"))
}

checked_string!(
    /// A calendar date, `YYYY-MM-DD` (UTC), written as a TOML or JSON string.
    Date,
    date,
    string_schema("Date, YYYY-MM-DD (UTC).", Some(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"), 10, 10)
);

checked_string!(
    /// A WIT world name, `zaun:bot/bot@<version>`, as the package header holds it. Whether a
    /// host supports it is a separate check.
    World,
    |t| zaun_community_protocol::signed::valid_world(t)
        .then_some(())
        .ok_or_else(|| "use zaun:bot/bot@<version>".to_owned()),
    string_schema("WIT world, zaun:bot/bot@<version>.", Some(r"^zaun:bot/bot@[0-9A-Za-z.-]+$"), 18, 64)
);

checked_string!(
    /// `SHA3-256` digest, 64 lowercase hex digits.
    Sha3Hex,
    |t| hex(t, 64),
    string_schema("SHA3-256, lowercase hex.", Some("^[0-9a-f]{64}$"), 64, 64)
);

impl Sha3Hex {
    /// The hex of a 32-byte digest.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        Self(to_hex(bytes))
    }
}

checked_string!(
    /// `SHA-256` digest, 64 lowercase hex digits (build attestations use SHA-256).
    Sha256Hex,
    |t| hex(t, 64),
    string_schema("SHA-256, lowercase hex.", Some("^[0-9a-f]{64}$"), 64, 64)
);

checked_string!(
    /// A full git commit id: 40 (SHA-1) or 64 (SHA-256) lowercase hex digits.
    GitRev,
    |t| hex(t, 40).or_else(|_| hex(t, 64)),
    string_schema("Full git commit id.", Some("^([0-9a-f]{40}|[0-9a-f]{64})$"), 40, 64)
);

checked_string!(
    /// An SPDX licence expression, like `MIT` or `MIT OR Apache-2.0`. Validation checks the
    /// identifiers against the SPDX list; this type only bounds the characters.
    Spdx,
    |t| {
        let ok = (1..=128).contains(&t.len())
            && t.bytes().all(|b| b.is_ascii_alphanumeric() || b" .+-:()".contains(&b));
        ok.then_some(())
            .ok_or_else(|| "use an SPDX licence expression".to_owned())
    },
    string_schema("SPDX licence expression.", Some(r"^[A-Za-z0-9 .+\-:()]+$"), 1, 128)
);
