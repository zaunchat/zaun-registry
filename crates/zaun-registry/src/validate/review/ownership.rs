//! The kinds of ownership change a review comment lists.

use serde::{Deserialize, Serialize};

/// What kind of ownership change a publisher file makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnershipChange {
    /// A namespace claim was added.
    ClaimsNamespace,
    /// A maintainer was added.
    AddsMaintainer,
    /// A key was added.
    AddsKey,
    /// A key's status changed.
    ChangesKeyStatus,
    /// A namespace claim was removed.
    RemovesNamespace,
    /// A maintainer was removed.
    RemovesMaintainer,
    /// A key row was removed (only a registry maintainer may, to settle a duplicate).
    RemovesKey,
}

impl OwnershipChange {
    /// The words the review comment uses.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClaimsNamespace => "claims namespace",
            Self::AddsMaintainer => "adds maintainer",
            Self::AddsKey => "adds key",
            Self::ChangesKeyStatus => "changes the status of key",
            Self::RemovesNamespace => "removes namespace",
            Self::RemovesMaintainer => "removes maintainer",
            Self::RemovesKey => "removes key",
        }
    }
}
