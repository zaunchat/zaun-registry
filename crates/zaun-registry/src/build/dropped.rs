//! A release row that was never published and fails to stage or build is left out with a
//! warning, not an error: the rest of the catalog is still built and signed, so one
//! publisher who deletes or replaces an upload, or revokes a key, cannot freeze the whole
//! registry. A published release that fails stays an error (SEC-17).
//!
//! Each left-out row is also named in a [`LeftOut`] list beside the findings, so a caller
//! never has to recognise one by its message.

use super::releases::BotBuild;
use crate::error::{Diagnostic, ErrorCode, Severity};
use crate::spec::{AppId, CatalogRelease, ReleaseRow, Version};

/// A release row that was never published and was left out of a build or a stage with a
/// warning. It is tried again on the next run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// The bot.
    pub app_id: AppId,
    /// The row's version.
    pub version: Version,
}

impl LeftOut {
    pub(super) fn new(app_id: &AppId, row: &ReleaseRow) -> Self {
        Self {
            app_id: app_id.clone(),
            version: row.version.clone(),
        }
    }

    /// The registry's release tag: `<app_id>@<version>`.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("{}@{}", self.app_id, self.version)
    }
}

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

/// The rows of `bot` that were never published and are not among `built`: each one failed
/// with a warning ([`left_out`]).
pub(super) fn never_published(bot: &BotBuild<'_>, built: &[CatalogRelease]) -> Vec<LeftOut> {
    let published = |row: &ReleaseRow| {
        bot.previous
            .is_some_and(|h| h.releases.iter().any(|r| r.version == row.version))
    };
    bot.rows
        .iter()
        .filter(|row| !published(row) && !built.iter().any(|r| r.version == row.version))
        .map(|row| LeftOut::new(bot.app_id, row))
        .collect()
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
