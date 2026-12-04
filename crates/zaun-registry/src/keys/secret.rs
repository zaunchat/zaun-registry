//! [`SecretKeyFile`]: a secret key with its kind, read from and written to armored text.

use std::fmt;
use std::path::Path;

use zaun_community_protocol::crypto::SecretKey;
use zeroize::Zeroizing;

use super::fsio::{self, Access};
use super::{KeyKind, PublicKeyFile, armor, expect_kind, key_error};
use crate::error::Diagnostic;
use crate::spec::KeyId;

/// The largest secret key file read, bytes.
pub const SECRET_FILE_BYTES_MAX: usize = 4096;

/// A secret key and what it signs. `Debug` shows only the kind and key id; the key is
/// zeroized on drop.
pub struct SecretKeyFile {
    kind: KeyKind,
    key: SecretKey,
    id: KeyId,
}

impl fmt::Debug for SecretKeyFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SecretKeyFile({} key {}, <redacted>)",
            self.kind, self.id
        )
    }
}

impl SecretKeyFile {
    /// A fresh key of `kind` from the system's random generator, with its public file.
    ///
    /// # Errors
    /// `E-KEY-FILE` when the random generator fails.
    pub fn generate(kind: KeyKind) -> Result<(Self, PublicKeyFile), Diagnostic> {
        let key = SecretKey::generate()
            .map_err(|e| key_error(format!("the system random generator failed: {e}")))?;
        let file = Self::new(kind, key);
        let public = file.public();
        Ok((file, public))
    }

    /// Wraps a key the caller already holds.
    #[must_use]
    pub fn new(kind: KeyKind, key: SecretKey) -> Self {
        let id = KeyId::of(&key.public_key());
        Self { kind, key, id }
    }

    /// What it signs.
    #[must_use]
    pub const fn kind(&self) -> KeyKind {
        self.kind
    }

    /// The key id (a publisher id or a registry id).
    #[must_use]
    pub const fn id(&self) -> KeyId {
        self.id
    }

    /// The secret key, for signing.
    #[must_use]
    pub const fn secret(&self) -> &SecretKey {
        &self.key
    }

    /// The public file to share.
    #[must_use]
    pub fn public(&self) -> PublicKeyFile {
        PublicKeyFile::new(self.kind, self.key.public_key())
    }

    /// `Err` unless this is a key of `kind`. A registry key never signs as a publisher.
    ///
    /// # Errors
    /// `E-KEY-FILE` for the other kind.
    pub fn expect_kind(self, kind: KeyKind) -> Result<Self, Diagnostic> {
        expect_kind(self.kind, kind)?;
        Ok(self)
    }

    /// The armored text, ending with a newline. Zeroized when dropped.
    #[must_use]
    pub fn to_armor(&self) -> Zeroizing<String> {
        armor::encode(self.kind, &self.id.to_string(), self.key.expose_secret())
    }

    /// Reads armored text and checks its checksum and key id.
    ///
    /// # Errors
    /// `E-KEY-FILE` naming what is wrong, never quoting the text.
    pub fn from_armor(text: &str) -> Result<Self, Diagnostic> {
        if text.len() > SECRET_FILE_BYTES_MAX {
            return Err(key_error(format!(
                "a secret key is at most {SECRET_FILE_BYTES_MAX} bytes"
            )));
        }
        let armor = armor::decode(text)?;
        let file = Self::new(armor.kind, SecretKey::from_bytes(&armor.secret));
        if file.id.to_string() != armor.key_id {
            return Err(key_error("the `Key-Id:` line does not match the key"));
        }
        Ok(file)
    }

    /// Writes the armored text to a new file with mode 0600. Never overwrites a file.
    ///
    /// # Errors
    /// `E-KEY-FILE` when the file exists or cannot be written.
    pub fn write(&self, path: &Path) -> Result<(), Diagnostic> {
        fsio::write_new(path, self.to_armor().as_bytes(), Access::Owner)
    }

    /// Reads a key of `kind` from a file that only its owner may access (on Unix).
    ///
    /// # Errors
    /// `E-KEY-FILE` when the file is missing, readable by group or others, too large,
    /// malformed, damaged or of the other kind.
    pub fn read(path: &Path, kind: KeyKind) -> Result<Self, Diagnostic> {
        let in_file = |d: Diagnostic| d.in_file(path.display().to_string());
        // A `.pub` file is not secret, so its mode says nothing; name the mistake first.
        if path.extension().is_some_and(|e| e == "pub") && PublicKeyFile::read(path).is_ok() {
            return Err(in_file(super::public_not_secret()));
        }
        let bytes = fsio::read(path, SECRET_FILE_BYTES_MAX, Access::Owner)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| in_file(key_error("the secret key file is not UTF-8")))?;
        Self::from_armor(text)
            .map_err(|d| {
                if PublicKeyFile::from_text(text).is_ok() {
                    super::public_not_secret()
                } else {
                    d
                }
            })
            .and_then(|f| f.expect_kind(kind))
            .map_err(in_file)
    }
}
