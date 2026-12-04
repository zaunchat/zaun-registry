//! Loading a secret key from a file or, in CI, from an environment variable.

use std::ffi::OsString;
use std::path::Path;

use zeroize::Zeroizing;

use super::{KeyKind, SecretKeyFile, key_error};
use crate::error::Diagnostic;

impl SecretKeyFile {
    /// Reads a key of `kind` from its environment variable ([`KeyKind::env_var`]); `None`
    /// when the variable is unset or empty. The value is never printed.
    ///
    /// # Errors
    /// `E-KEY-FILE` when the value is not a whole key file of `kind`.
    pub fn from_env(kind: KeyKind) -> Result<Option<Self>, Diagnostic> {
        Self::from_env_value(kind, std::env::var_os(kind.env_var()))
    }

    /// [`Self::from_env`] with the variable's value already read.
    fn from_env_value(kind: KeyKind, value: Option<OsString>) -> Result<Option<Self>, Diagnostic> {
        let var = kind.env_var();
        let Some(value) = value else {
            return Ok(None);
        };
        let value = Zeroizing::new(
            value
                .into_string()
                .map_err(|_| key_error(format!("{var} is not UTF-8")))?,
        );
        if value.trim().is_empty() {
            return Ok(None);
        }
        // A path where the contents belong is a common CI mistake. The value is never
        // quoted, even when it is only a path.
        if !value.contains(super::SECRET_ARMOR_BEGIN) && !value.trim().contains('\n') {
            return Err(key_error(format!(
                "{var} must hold the key file's contents, not its path or name"
            ))
            .with_hint(format!(
                "Set {var} to the whole text of the secret key file, or pass --key PATH instead."
            )));
        }
        let with_var = |d: Diagnostic| Diagnostic {
            message: format!("{var}: {}", d.message),
            ..d
        };
        Self::from_armor(&value)
            .and_then(|f| f.expect_kind(kind))
            .map(Some)
            .map_err(with_var)
    }

    /// The key from `path` when given, else from the environment variable of `kind`.
    ///
    /// # Errors
    /// As [`Self::read`] or [`Self::from_env`], or `E-KEY-FILE` when there is neither.
    pub fn load(path: Option<&Path>, kind: KeyKind) -> Result<Self, Diagnostic> {
        if let Some(path) = path {
            return Self::read(path, kind);
        }
        Self::from_env(kind)?.ok_or_else(|| {
            key_error(format!("no {kind} key was given")).with_hint(format!(
                "Pass --key PATH (the secret key file), or set {} to the file's contents.",
                kind.env_var()
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn value(text: &str) -> Option<OsString> {
        Some(OsString::from(text))
    }

    #[test]
    fn env_value_is_read_whole_and_of_the_right_kind() {
        let (key, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
        let armor = key.to_armor();
        let read = SecretKeyFile::from_env_value(KeyKind::Publisher, value(&armor));
        assert_eq!(read.unwrap().unwrap().id(), key.id());
        let none = |v| SecretKeyFile::from_env_value(KeyKind::Publisher, v).unwrap();
        assert!(none(None).is_none());
        assert!(none(value(" \n\t")).is_none());
        let wrong = SecretKeyFile::from_env_value(KeyKind::Registry, value(&armor)).unwrap_err();
        assert_eq!(wrong.code.as_str(), "E-KEY-FILE");
        assert!(wrong.message.starts_with("ZREG_SIGNING_KEY: "));
        let path = SecretKeyFile::from_env_value(
            KeyKind::Publisher,
            value("/home/me/.config/zbot/publisher.key"),
        )
        .unwrap_err();
        assert!(path.message.contains("not its path"), "{path:?}");
        assert!(
            !format!("{path:?}").contains("/home/me"),
            "the value is never quoted"
        );
        let body = armor.lines().nth(3).unwrap();
        let cut = armor.replace(body, &body[..40]);
        let err = SecretKeyFile::from_env_value(KeyKind::Publisher, value(&cut)).unwrap_err();
        assert!(err.message.starts_with("ZBOT_SIGNING_KEY: "));
        let shown = format!("{err} {err:?}");
        assert!(!shown.contains(&body[..40]), "the key is never quoted");
    }
}
