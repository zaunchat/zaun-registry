//! A release row that was never published and fails to stage or build is left out with a
//! warning, not an error: the rest of the catalog is still built and signed, so one
//! publisher who deletes or replaces an upload, or revokes a key, cannot freeze the whole
//! registry. A published release that fails stays an error (SEC-17).

use crate::error::{Diagnostic, ErrorCode, Severity};
use crate::spec::ReleaseRow;

/// `d` as a warning that says the release was left out, unless the release was published.
pub(super) fn left_out(published: bool, d: Diagnostic) -> Diagnostic {
    if published {
        return d;
    }
    Diagnostic {
        severity: Severity::Warning,
        message: format!("left out, never published: {}", d.message),
        ..d
    }
}

/// Why an unpublished row's key is not accepted.
pub(super) fn unaccepted(row: &ReleaseRow) -> Diagnostic {
    let msg = format!(
        "{}: signed by key {}, which the bot's publisher file does not list as active or retired, or which is revoked",
        row.version, row.key
    );
    Diagnostic::error(ErrorCode::KeyUnknown, msg)
        .with_hint("Add a release signed by an active key of the publisher.")
}
