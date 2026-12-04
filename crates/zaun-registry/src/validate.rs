//! Validation of a registry: whole-repository rules ([`check_repo`]) and the rules for one
//! change under review ([`validate_pr`]).
//!
//! - [`check_repo`] checks a checkout on its own: every bot has a listing, releases and a
//!   README under a namespace its publisher claims, pictures and previews pass their checks,
//!   release rows name allowed artifact URLs, no two publishers share a namespace or a key,
//!   and collections name existing bots. The publish workflow runs it on the default branch.
//! - [`validate_pr`] decides whether one change may merge (spec section 24). Who may change
//!   what is read from **base** only, and the author is the numeric GitHub id of the event.
//!   Every new release row's package is fetched and inspected. Network facts (maintainers
//!   team, logins, repository ids, label actors) come through [`GitHub`]; any failure fails
//!   the check (SEC-43).
//!
//! - [`readme`] checks READMEs the way the marketplace renders them: a pull request check
//!   runs it on the READMEs a change touches, and the whole-tree check on every README.
//!
//! All return every finding, not just the first, as [`Diagnostic`]s naming their files.

mod bots;
mod files;
mod github;
mod media;
mod mismatch;
mod pr;
mod proof;
mod publishers;
pub mod readme;
mod review;
mod rows;
mod why;

pub use files::{RepoContext, check_repo};
pub use github::{GitHub, MockGitHub};
pub use media::published_files;
pub use mismatch::package_mismatches;
pub use pr::{
    Account, KEY_TRANSITION, Label, MAINTAINER_OVERRIDE, PrEvent, PrInput, PrReport, validate_pr,
};
pub use proof::{check_proof, parse_proof};
pub use review::{OwnershipChange, ProvenanceStatus, ReleaseReview, ReviewSummary, escape_inline};
pub use rows::{check_artifact_url, github_repo, is_reserved};

use crate::error::{Diagnostic, Severity};

/// Whether any finding blocks.
#[must_use]
pub fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|d| d.severity == Severity::Error)
}
