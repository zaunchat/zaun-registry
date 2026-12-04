//! The facts of a change that come from its trusted event payload, never from the change.

/// The label a registry maintainer applies to approve what only maintainers may approve.
pub const MAINTAINER_OVERRIDE: &str = "maintainer-override";
/// The label a registry maintainer applies to let a release change its signing key.
pub const KEY_TRANSITION: &str = "key-transition";

/// A GitHub account, as the event payload names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The numeric account id: what every ownership check uses.
    pub github_id: u64,
    /// The login, for display only.
    pub login: String,
}

/// A label on the change, who applied it and when (from the issue's label events).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The label's name.
    pub name: String,
    /// The numeric id of the account that applied it; `None` when it is not known, which
    /// fails a gating label closed.
    pub actor: Option<u64>,
    /// When it was last applied, Unix seconds, as GitHub recorded it; `None` when not
    /// known. Compared with [`PrEvent::head_since`].
    pub applied_at: Option<u64>,
}

/// Facts from the trusted event payload, never from the change itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrEvent {
    /// `pull_request.user`.
    pub author: Account,
    /// The labels on the change.
    pub labels: Vec<Label>,
    /// The paths the change touches, as GitHub lists them (a cross-check of the checkouts).
    pub changed_files: Vec<String>,
    /// A time, Unix seconds from GitHub's own clock (never a commit date, which the author
    /// sets), at or after which the head commit under review was pushed. When it is known,
    /// a gating label counts only if it was applied after it. `None` when no such time is
    /// known. Either way a gating label also needs its actor's approval of the head commit,
    /// which binds it to the reviewed commit on every event.
    pub head_since: Option<u64>,
}
