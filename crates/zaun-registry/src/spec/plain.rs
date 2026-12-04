//! Messages for people: a parse error names the kind of value in plain words, never the
//! Rust type that holds it ("not a valid https link", not "invalid HttpsUrl").

/// The words for a type name, where the split of its name would read badly.
const WORDS: &[(&str, &str)] = &[
    ("HttpsUrl", "https link"),
    ("PublicKey", "public key (base64url, as in a .pub file)"),
    ("AppId", "app id"),
    ("KeyId", "key id"),
    ("Sha3Hex", "SHA3-256 hex digest"),
    ("Sha256Hex", "SHA-256 hex digest"),
    ("GitRev", "Git commit id (40 hex characters)"),
    ("Spdx", "SPDX licence expression"),
    ("HostName", "host name"),
];

/// `CamelCase` as lower-case words.
fn split(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// `message` with every `invalid <TypeName>` replaced by `not a valid <plain words>`.
#[must_use]
pub fn plain_message(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(at) = rest.find("invalid ") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "invalid ".len()..];
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(after.len());
        let name = &after[..end];
        if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            let words = WORDS
                .iter()
                .find(|(n, _)| *n == name)
                .map_or_else(|| split(name), |(_, w)| (*w).to_owned());
            out.push_str("not a valid ");
            out.push_str(&words);
        } else {
            out.push_str("invalid ");
            out.push_str(name);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::plain_message;

    #[test]
    fn type_names_read_as_words() {
        assert_eq!(
            plain_message("invalid HttpsUrl: not https"),
            "not a valid https link: not https"
        );
        assert_eq!(
            plain_message("key: invalid PublicKey"),
            "key: not a valid public key (base64url, as in a .pub file)"
        );
        assert_eq!(
            plain_message("invalid CommandName"),
            "not a valid command name"
        );
        assert_eq!(
            plain_message("invalid type: integer"),
            "invalid type: integer"
        );
    }
}
