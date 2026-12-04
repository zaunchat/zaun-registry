//! Key files shared by `zbot` (publisher keys) and `zreg` (registry keys).
//!
//! A secret key is kept in an armored text file ([`SecretKeyFile`]) that names its kind, its
//! key id and a checksum, so a key pasted into a CI secret is checked whole, and a publisher
//! key is never loaded where a registry key is expected. The matching public `.pub` file
//! ([`PublicKeyFile`]) holds the public key and its id. The formats are in section 27 of
//! `spec/registry-spec.md`.
//!
//! Secret material is zeroized when dropped, never printed by `Debug`, and never quoted in a
//! [`Diagnostic`](crate::Diagnostic).

mod armor;
mod env;
mod fsio;
mod public;
mod secret;

pub use public::{PUBLIC_FILE_BYTES_MAX, PublicKeyFile, public_key_from_b64};
pub use secret::{SECRET_FILE_BYTES_MAX, SecretKeyFile};

/// The first line of a secret key file. Text that contains it is a secret key: it is
/// never quoted, and a registry refuses a file that holds it.
pub const SECRET_ARMOR_BEGIN: &str = armor::BEGIN;

/// Whether `bytes` hold a secret key file's first line anywhere.
#[must_use]
pub fn looks_like_secret(bytes: &[u8]) -> bool {
    let needle = SECRET_ARMOR_BEGIN.as_bytes();
    bytes.windows(needle.len()).any(|w| w == needle)
}

use serde::{Deserialize, Serialize};

use crate::error::{Diagnostic, ErrorCode};

/// The environment variable `zbot` reads a publisher key from in CI.
pub const ZBOT_SIGNING_KEY: &str = "ZBOT_SIGNING_KEY";
/// The environment variable `zreg` reads the registry key from in CI.
pub const ZREG_SIGNING_KEY: &str = "ZREG_SIGNING_KEY";

/// What a key signs. A key of one kind is never loaded as the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyKind {
    /// Signs `.zbot` packages (context `zaun/v1/bot-package`).
    Publisher,
    /// Signs a registry's `catalog.json` (context `zaun/v1/registry-catalog`).
    Registry,
}

impl KeyKind {
    /// The name written in key files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Publisher => "publisher",
            Self::Registry => "registry",
        }
    }

    /// Parses the name written in key files.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "publisher" => Some(Self::Publisher),
            "registry" => Some(Self::Registry),
            _ => None,
        }
    }

    /// The environment variable CI passes this kind of key in.
    #[must_use]
    pub const fn env_var(self) -> &'static str {
        match self {
            Self::Publisher => ZBOT_SIGNING_KEY,
            Self::Registry => ZREG_SIGNING_KEY,
        }
    }

    /// The command that makes this kind of key.
    const fn keygen(self) -> &'static str {
        match self {
            Self::Publisher => "zbot keygen",
            Self::Registry => "zreg keygen",
        }
    }
}

impl std::fmt::Display for KeyKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The error for a public `.pub` file given where the secret key file is expected.
pub(crate) fn public_not_secret() -> Diagnostic {
    key_error("this is a public key file (.pub), not the secret key file")
        .with_hint("Pass the secret key file: the same name without .pub. Keep it private.")
}

/// An `E-KEY-FILE` error.
pub(crate) fn key_error(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(ErrorCode::KeyFile, message)
}

/// `Err` unless `found` is `expected`.
pub(crate) fn expect_kind(found: KeyKind, expected: KeyKind) -> Result<(), Diagnostic> {
    if found == expected {
        return Ok(());
    }
    Err(
        key_error(format!("this is a {found} key, not a {expected} key")).with_hint(format!(
            "A {expected} key is never a {found} key; use the key `{}` made.",
            expected.keygen()
        )),
    )
}
