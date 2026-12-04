//! [`PublicKeyFile`]: the `.pub` file a key's owner shares, in TOML:
//!
//! ```toml
//! # Zaun publisher key. Share this file; keep the secret key private.
//! kind = "publisher"
//! id = "<key id>"
//! key = "<public key, base64url>"
//! ```

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zaun_community_protocol::b64;
use zaun_community_protocol::keys::{PUBLIC_KEY_LEN, PublicKey};

use super::fsio::{self, Access};
use super::{KeyKind, expect_kind, key_error};
use crate::error::Diagnostic;
use crate::spec::{KeyId, from_toml};

/// The largest `.pub` file read, bytes.
pub const PUBLIC_FILE_BYTES_MAX: usize = 8192;

/// A public key, its kind and its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicKeyFile {
    /// What the key signs.
    pub kind: KeyKind,
    /// The key id: for a publisher key its publisher id, for a registry key the registry id.
    pub id: KeyId,
    /// The composite public key.
    pub key: PublicKey,
}

/// Decodes a base64url public key, like the `key` of `registry.toml`.
///
/// # Errors
/// `E-KEY-FILE` when it is not a 1985-byte composite key.
pub fn public_key_from_b64(text: &str) -> Result<PublicKey, Diagnostic> {
    let text = text.trim();
    let bad = || {
        key_error(format!(
            "not a public key: expected {PUBLIC_KEY_LEN} bytes of base64url"
        ))
    };
    if text.len() != b64::encoded_len(PUBLIC_KEY_LEN) {
        return Err(bad());
    }
    let bytes = b64::decode(text).map_err(|_| bad())?;
    PublicKey::from_bytes(&bytes).map_err(|_| bad())
}

impl PublicKeyFile {
    /// The file for `key`.
    #[must_use]
    pub fn new(kind: KeyKind, key: PublicKey) -> Self {
        let id = KeyId::of(&key);
        Self { kind, id, key }
    }

    /// Where the `.pub` file of the secret key file at `secret` goes: the same path with
    /// `.pub` appended.
    #[must_use]
    pub fn path_for(secret: &Path) -> PathBuf {
        let mut path = secret.as_os_str().to_owned();
        path.push(".pub");
        PathBuf::from(path)
    }

    /// The file's text.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!(
            "# Zaun {kind} key. Share this file; keep the secret key private.\n\
             kind = \"{kind}\"\nid = \"{id}\"\nkey = \"{key}\"\n",
            kind = self.kind,
            id = self.id,
            key = b64::encode(self.key.as_bytes()),
        )
    }

    /// Parses the file's text and checks that `id` is the key's id.
    ///
    /// # Errors
    /// `E-PARSE` when it is not the format, `E-KEY-FILE` when the id does not match.
    pub fn from_text(text: &str) -> Result<Self, Diagnostic> {
        if text.len() > PUBLIC_FILE_BYTES_MAX {
            return Err(key_error(format!(
                "a public key file is at most {PUBLIC_FILE_BYTES_MAX} bytes"
            )));
        }
        let file: Self = from_toml("key.pub", text)?;
        if file.id != KeyId::of(&file.key) {
            return Err(key_error("`id` is not the id of `key`"));
        }
        Ok(file)
    }

    /// `Err` unless this is a key of `kind`.
    ///
    /// # Errors
    /// `E-KEY-FILE` for the other kind.
    pub fn expect_kind(self, kind: KeyKind) -> Result<Self, Diagnostic> {
        expect_kind(self.kind, kind)?;
        Ok(self)
    }

    /// Writes a new file. Never overwrites one.
    ///
    /// # Errors
    /// `E-KEY-FILE` when the file exists or cannot be written.
    pub fn write(&self, path: &Path) -> Result<(), Diagnostic> {
        fsio::write_new(path, self.to_text().as_bytes(), Access::Default)
    }

    /// Reads and checks a `.pub` file.
    ///
    /// # Errors
    /// As [`Self::from_text`], or `E-KEY-FILE` when it cannot be read.
    pub fn read(path: &Path) -> Result<Self, Diagnostic> {
        let bytes = fsio::read(path, PUBLIC_FILE_BYTES_MAX, Access::Default)?;
        let in_file = |d: Diagnostic| d.in_file(path.display().to_string());
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| in_file(key_error("the public key file is not UTF-8")))?;
        Self::from_text(text).map_err(in_file)
    }
}
