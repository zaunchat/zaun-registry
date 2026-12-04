//! A pinned registry key on the command line: a `.pub` file of kind `registry`, or the
//! key's base64url text (as in `registry.toml`).

use std::path::Path;

use zaun_registry::keys::{
    KeyKind, PUBLIC_FILE_BYTES_MAX, PublicKeyFile, looks_like_secret, public_key_from_b64,
};
use zaun_registry::spec::RegistryKey;
use zaun_registry::{Diagnostic, ErrorCode};

fn key_error(message: &str, hint: &str) -> Diagnostic {
    Diagnostic::error(ErrorCode::KeyFile, message).with_hint(hint)
}

/// Whether `text` reads as a file name rather than key text (base64url has no `/` or `.`).
fn path_like(text: &str) -> bool {
    text.contains(['/', '\\', '.'])
}

/// The registry key `text` names: an existing `.pub` file, else base64url key text.
pub fn registry_key(text: &str) -> Result<RegistryKey, Diagnostic> {
    let path = Path::new(text);
    if path.is_file() {
        // A secret key file in the place of the public one: say so, and never quote it.
        // Only the first bytes are read, and they are wiped after the check.
        let mut head = Vec::new();
        let cap = u64::try_from(PUBLIC_FILE_BYTES_MAX).unwrap_or(u64::MAX);
        let _ = std::fs::File::open(path).and_then(|f| {
            use std::io::Read as _;
            f.take(cap).read_to_end(&mut head)
        });
        let secret = looks_like_secret(&head);
        head.fill(0);
        if secret {
            return Err(key_error(
                "this is a secret key file, not the public key",
                "Pass the .pub file next to it (the same name with .pub added); keep the secret key private.",
            )
            .in_file(text));
        }
        let file = PublicKeyFile::read(path)
            .map_err(|d| {
                let msg = format!("not a public key file: {}", d.message);
                Diagnostic::error(ErrorCode::KeyFile, msg)
                    .in_file(text)
                    .with_hint("Pass the registry's .pub file, as `zreg keygen` wrote it.")
            })?
            .expect_kind(KeyKind::Registry)?;
        return Ok(RegistryKey(file.key));
    }
    if path_like(text) {
        return Err(key_error(
            "no such key file",
            "Check the path of the registry's .pub file, or pass the `key` value of its registry.toml.",
        )
        .in_file(text));
    }
    public_key_from_b64(text).map(RegistryKey).map_err(|d| {
        d.with_hint("Pass the registry's .pub file, or the `key` value of its registry.toml.")
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn a_missing_file_is_reported_as_missing() {
        let err = registry_key("no/such/registry.key.pub").unwrap_err();
        assert_eq!(err.message, "no such key file");
        let err = registry_key("AAAA").unwrap_err();
        assert!(err.message.contains("base64url"), "{err:?}");
    }
}
