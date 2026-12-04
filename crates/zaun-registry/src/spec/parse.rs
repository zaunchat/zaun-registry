//! Reading registry files: one entry point, [`read`], that caps the size, checks the JSON
//! depth, parses into the file's type and runs the file's own checks. CI and every client
//! verifier read files through it.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{Diagnostic, ErrorCode};

use super::limits::{JSON_DEPTH_MAX, SPEC_VERSION};

/// How a file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// TOML (UTF-8).
    Toml,
    /// JSON (UTF-8, no byte order mark).
    Json,
}

/// A registry file format.
pub trait Format: DeserializeOwned {
    /// How the file is written.
    const SYNTAX: Syntax;
    /// The largest file accepted, bytes; checked before parsing.
    const MAX_BYTES: usize;
    /// The code for a `spec` this version does not support.
    const SPEC_CODE: ErrorCode = ErrorCode::Parse;

    /// Rules that span several fields, run after parsing.
    ///
    /// # Errors
    /// The first broken rule.
    fn check(&self) -> Result<(), Diagnostic> {
        Ok(())
    }
}

/// Reads `bytes` as a `T` (`file` names it in diagnostics).
///
/// # Errors
/// `E-LIMIT` when the file is too large or too deep, `T::SPEC_CODE` for an unsupported
/// `spec`, `E-PARSE` when it does not parse, or what [`Format::check`] reports.
pub fn read<T: Format>(file: &str, bytes: &[u8]) -> Result<T, Diagnostic> {
    let fail = |code, message: String| Diagnostic::error(code, message).in_file(file);
    if bytes.len() > T::MAX_BYTES {
        let max = T::MAX_BYTES;
        return Err(fail(
            ErrorCode::Limit,
            format!("the file is over {max} bytes"),
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| fail(ErrorCode::Parse, "the file is not UTF-8".to_owned()))?;
    let value: T = match T::SYNTAX {
        Syntax::Toml => from_toml(file, text)?,
        Syntax::Json => {
            if text.starts_with('\u{feff}') {
                return Err(fail(
                    ErrorCode::Parse,
                    "remove the byte order mark".to_owned(),
                ));
            }
            if json_depth(bytes) > JSON_DEPTH_MAX {
                let msg = format!("JSON is nested deeper than {JSON_DEPTH_MAX} levels");
                return Err(fail(ErrorCode::Limit, msg));
            }
            check_spec(text, T::SPEC_CODE).map_err(|d| d.in_file(file))?;
            from_json(file, text)?
        }
    };
    value.check().map_err(|d| d.in_file(file))?;
    Ok(value)
}

/// Refuses a JSON object whose `spec` is not this version's, with `code`.
fn check_spec(text: &str, code: ErrorCode) -> Result<(), Diagnostic> {
    #[derive(Deserialize)]
    struct Peek {
        spec: Option<u64>,
    }
    match serde_json::from_str::<Peek>(text) {
        Ok(Peek { spec: Some(n) }) if n != u64::from(SPEC_VERSION) => Err(Diagnostic::error(
            code,
            format!("spec {n} is not supported (this tool reads spec {SPEC_VERSION})"),
        )),
        _ => Ok(()),
    }
}

/// The deepest nesting of objects and arrays in JSON `bytes`, ignoring brackets in strings.
#[must_use]
pub fn json_depth(bytes: &[u8]) -> usize {
    let (mut depth, mut deepest, mut in_string, mut escaped) = (0usize, 0, false, false);
    for &b in bytes {
        if in_string {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// `E-LINK` when a field failed because it is not an allowed link, else `E-PARSE`.
fn parse_failure(file: &str, message: String) -> Diagnostic {
    let code = if message.contains("invalid HttpsUrl") {
        ErrorCode::Link
    } else {
        ErrorCode::Parse
    };
    Diagnostic::error(code, super::plain_message(&message)).in_file(file)
}

/// Parses TOML text with no size cap or checks; prefer [`read`].
///
/// # Errors
/// `E-PARSE` when the text is not TOML or does not match the type; `E-LINK` for a link
/// that is not allowed.
pub fn from_toml<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, Diagnostic> {
    toml::from_str(text).map_err(|e| parse_failure(file, e.message().to_owned()))
}

/// Parses JSON text with no size cap or checks; prefer [`read`].
///
/// # Errors
/// `E-PARSE` when the text is not JSON or does not match the type; `E-LINK` for a link
/// that is not allowed.
pub fn from_json<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, Diagnostic> {
    serde_json::from_str(text).map_err(|e| parse_failure(file, e.to_string()))
}
