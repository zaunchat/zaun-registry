//! The JSON shapes the exports share.

use serde::Serialize;
use zaun_registry::{Diagnostic, ErrorCode};

/// One finding: `{code, message, hint, severity}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorReport {
    /// The stable code, like `E-CATALOG-SIGNATURE`.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// What to do about it.
    pub hint: String,
    /// `error` blocks; `warning` does not.
    pub severity: &'static str,
}

impl From<Diagnostic> for ErrorReport {
    fn from(d: Diagnostic) -> Self {
        Self {
            code: d.code.as_str(),
            message: d.message,
            hint: d.hint,
            severity: match d.severity {
                zaun_registry::Severity::Error => "error",
                zaun_registry::Severity::Warning => "warning",
            },
        }
    }
}

/// The report when no clock is available.
pub(crate) fn no_clock() -> Diagnostic {
    Diagnostic::error(ErrorCode::CatalogFuture, "no valid current time was given")
        .with_hint("Pass the current Unix time in seconds.")
}

/// Serializes a report; never fails in practice, and never panics.
pub(crate) fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| {
        let e = e.to_string().replace(['"', '\\'], "'");
        format!(
            r#"{{"errors":[{{"code":"E-PARSE","message":"{e}","hint":"","severity":"error"}}]}}"#
        )
    })
}
