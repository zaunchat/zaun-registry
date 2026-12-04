//! The report file `validate --pr --report-out` writes and `zreg review` reads: the
//! verdict, every finding and the structured review summary. It holds no Markdown; the
//! comment is rendered from it, with every value escaped, when it is posted.

use serde::{Deserialize, Serialize};
use zaun_registry::Diagnostic;
use zaun_registry::validate::ReviewSummary;

/// The report format version.
pub const VERSION: u32 = 1;
/// The largest report file `zreg review` reads, bytes.
pub const REPORT_BYTES_MAX: usize = 4 << 20;

/// The author, as the event names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Author {
    /// The numeric account id.
    pub github_id: u64,
    /// The login, for display.
    pub login: String,
}

/// `--report-out`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// [`VERSION`].
    pub report: u32,
    /// Whether no finding is an error.
    pub passed: bool,
    /// `owner/name` of the registry repository.
    pub repository: String,
    /// The pull request number.
    pub pull_request: u64,
    /// The head commit validated (where the commit status goes).
    pub head_sha: String,
    /// The author.
    pub author: Author,
    /// Every finding.
    pub diagnostics: Vec<Diagnostic>,
    /// What a maintainer should look at.
    pub summary: ReviewSummary,
    /// The labels the review job adds (derived again by `zreg review`, never trusted).
    pub labels: Vec<String>,
}
