//! Errors with a stable code, a message and a hint, so a publisher knows what to fix.

mod code;

pub use code::ErrorCode;

use std::fmt;

/// Whether a finding blocks a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Shown, but does not block.
    Warning,
    /// Blocks the change.
    Error,
}

/// One finding: what is wrong, where, and what to do.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code} {message}{}", location(.file.as_deref()))]
pub struct Diagnostic {
    /// The stable code.
    pub code: ErrorCode,
    /// Whether it blocks.
    pub severity: Severity,
    /// What is wrong, in one sentence.
    pub message: String,
    /// What to do about it.
    pub hint: String,
    /// The repository-relative file it is about, if any.
    pub file: Option<String>,
}

fn location(file: Option<&str>) -> String {
    file.map(|f| format!(" ({f})")).unwrap_or_default()
}

impl Diagnostic {
    /// An error with the code's default hint.
    #[must_use]
    pub fn error(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            hint: code.hint().to_owned(),
            file: None,
        }
    }

    /// A warning with the code's default hint.
    #[must_use]
    pub fn warning(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(code, message)
        }
    }

    /// The same finding about `file`.
    #[must_use]
    pub fn in_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// The same finding with a more specific hint.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
