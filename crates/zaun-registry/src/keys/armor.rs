//! The armored text of a secret key file:
//!
//! ```text
//! -----BEGIN ZAUN SECRET KEY-----
//! Kind: publisher
//! Key-Id: <key id, 43 base64url characters>
//! <64-byte secret key, 86 base64url characters>
//! Checksum: <16 hex digits>
//! -----END ZAUN SECRET KEY-----
//! ```

use zaun_community_protocol::b64;
use zaun_community_protocol::crypto::{SECRET_KEY_LEN, Sha3Hasher};
use zeroize::Zeroizing;

use super::{KeyKind, key_error};
use crate::error::Diagnostic;
use crate::spec::to_hex;

/// The first line.
pub(super) const BEGIN: &str = "-----BEGIN ZAUN SECRET KEY-----";
/// The last line.
pub(super) const END: &str = "-----END ZAUN SECRET KEY-----";
/// The checksum's domain separator.
const CHECKSUM_DOMAIN: &[u8] = b"zaun/secret-key-file/v1";
/// Bytes of the checksum (written as twice as many hex digits).
const CHECKSUM_LEN: usize = 8;

/// A decoded armor. The key id is checked against the key by the caller.
pub(super) struct Armor {
    pub kind: KeyKind,
    pub key_id: String,
    pub secret: Zeroizing<[u8; SECRET_KEY_LEN]>,
}

/// The first 8 bytes of `SHA3-256(domain ‖ 0x00 ‖ kind ‖ 0x00 ‖ secret)`, as hex. It finds a
/// damaged or cut paste and an edited `Kind`; it is not a secret and not a signature.
fn checksum(kind: KeyKind, secret: &[u8; SECRET_KEY_LEN]) -> String {
    let mut h = Sha3Hasher::new();
    for part in [
        CHECKSUM_DOMAIN,
        &[0],
        kind.as_str().as_bytes(),
        &[0],
        secret,
    ] {
        h.update(part);
    }
    let digest = h.finalize();
    to_hex(&digest[..CHECKSUM_LEN])
}

/// The armored text, ending with a newline.
pub(super) fn encode(
    kind: KeyKind,
    key_id: &str,
    secret: &[u8; SECRET_KEY_LEN],
) -> Zeroizing<String> {
    let body = Zeroizing::new(b64::encode(secret));
    let sum = checksum(kind, secret);
    let mut out = Zeroizing::new(String::with_capacity(256));
    for line in [
        BEGIN,
        &format!("Kind: {kind}"),
        &format!("Key-Id: {key_id}"),
        body.as_str(),
        &format!("Checksum: {sum}"),
        END,
    ] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The value of a `Name: value` line.
fn field<'a>(line: &'a str, name: &str) -> Result<&'a str, Diagnostic> {
    line.strip_prefix(name)
        .and_then(|rest| rest.strip_prefix(": "))
        .ok_or_else(|| key_error(format!("the `{name}:` line is missing or out of place")))
}

/// Parses armored text. Lines may end in CR, spaces or tabs, and blank lines may surround the
/// armor; nothing else is accepted. No part of the input is ever quoted back.
pub(super) fn decode(text: &str) -> Result<Armor, Diagnostic> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.trim_end_matches([' ', '\t', '\r']))
        .collect();
    let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(0);
    let last = lines.iter().rposition(|l| !l.is_empty()).unwrap_or(0);
    let lines = lines.get(first..=last).unwrap_or_default();
    let [begin, kind, id, body, sum, end] = lines else {
        return Err(key_error(format!(
            "this text has {} lines between its blank lines; a secret key file has 6",
            lines.len()
        )));
    };
    if *begin != BEGIN || *end != END {
        return Err(key_error("this is not a Zaun secret key file"));
    }
    let kind = field(kind, "Kind")?;
    let kind = KeyKind::parse(kind)
        .ok_or_else(|| key_error("`Kind:` is neither `publisher` nor `registry`"))?;
    let key_id = field(id, "Key-Id")?.to_owned();
    let secret = Zeroizing::new(
        b64::decode_array::<SECRET_KEY_LEN>(body)
            .map_err(|_| key_error("the key line is not 64 bytes of base64url"))?,
    );
    if field(sum, "Checksum")? != checksum(kind, &secret) {
        return Err(key_error(
            "the checksum does not match: the key is damaged or cut",
        ));
    }
    Ok(Armor {
        kind,
        key_id,
        secret,
    })
}
