//! Usage and input/output errors: exit status 2, unlike a refusal (status 1).

use std::fmt::Display;

use crate::Format;
use crate::report::clean;

/// Exit status of a usage or input/output error.
pub const USAGE: u8 = 2;

/// A command that could not run: bad arguments, or a file that cannot be read or written.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Fail(pub String);

impl Fail {
    /// A usage error.
    pub fn usage(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// An input/output error about `what`.
    pub fn io(what: impl Display, e: impl Display) -> Self {
        Self(format!("{what}: {e}"))
    }

    /// Prints the error and returns exit status 2.
    pub fn print(&self, format: Format) -> u8 {
        match format {
            Format::Text => eprintln!("error: {}", clean(&self.0)),
            Format::Json => {
                let v = serde_json::json!({ "ok": false, "error": self.0 });
                println!("{v}");
            }
        }
        USAGE
    }
}
