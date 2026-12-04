//! [`validate_pr`]: whether one change may merge (spec section 24).

mod authority;
mod bot;
mod broken;
mod claims;
mod ctx;
mod event;
mod history;
mod keys;
mod names;
mod ownership;
mod package;
mod publisher;
mod release;
mod shape;

use ctx::Ctx;
pub use event::{Account, KEY_TRANSITION, Label, MAINTAINER_OVERRIDE, PrEvent};
use shape::Change;

use super::files::{RepoContext, check_repo};
use super::{GitHub, ReviewSummary};
use crate::error::{Diagnostic, ErrorCode, Severity};
use crate::fetch::Fetch;
use crate::repo::{Loaded, PathKind, RepoState, classify};
use crate::signing::VerifiedCatalog;
use crate::spec::Catalog;

/// Everything [`validate_pr`] reads.
pub struct PrInput<'a> {
    /// The default branch before the change: the only source of who may do what.
    pub base: &'a RepoState,
    /// The change's head, read as data, with its loading diagnostics.
    pub head: &'a Loaded,
    /// The event's facts.
    pub event: &'a PrEvent,
    /// GitHub API facts.
    pub github: &'a dyn GitHub,
    /// Fetches packages and namespace proofs.
    pub fetch: &'a dyn Fetch,
    /// The verified official catalog (required on a community registry).
    pub official: Option<&'a VerifiedCatalog>,
    /// Verified catalogs whose names a new name must not look like (official, community).
    pub known: &'a [&'a Catalog],
}

impl std::fmt::Debug for PrInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrInput")
            .field("event", &self.event)
            .finish_non_exhaustive()
    }
}

/// The verdict on one change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReport {
    /// Every finding; the change passes when none is an error.
    pub diagnostics: Vec<Diagnostic>,
    /// What a maintainer should look at, for the review comment.
    pub summary: ReviewSummary,
}

impl PrReport {
    /// Whether the change passes: no finding is an error.
    #[must_use]
    pub fn passed(&self) -> bool {
        !super::has_errors(&self.diagnostics)
    }

    /// The review comment, as escaped Markdown.
    #[must_use]
    pub fn comment(&self) -> String {
        self.summary.to_markdown(&self.diagnostics)
    }
}

/// Validates one change: shape and protected paths, authorization from base, labels,
/// publisher-file edits, append-only releases, and every new release's package. Network
/// failures fail the change.
#[must_use]
pub fn validate_pr(input: &PrInput<'_>) -> PrReport {
    let mut out = Vec::new();
    let Some(registry) = input.base.registry.as_ref() else {
        let msg = "the base branch has no valid registry.toml";
        out.push(Diagnostic::error(ErrorCode::Parse, msg).in_file("registry.toml"));
        return PrReport {
            diagnostics: out,
            summary: ReviewSummary::default(),
        };
    };
    let head = &input.head.state;
    let changes = shape::changes(input.base, head, &input.event.changed_files, &mut out);
    let auth = authority::resolve(input.github, input.event, &mut out);
    shape::check(&changes, input.base, head, &auth, &mut out);
    let mut ctx = Ctx {
        input,
        head,
        registry,
        auth,
        changes,
        out,
        summary: ReviewSummary::default(),
    };
    for d in &input.head.diagnostics {
        if ctx.concerns(d) {
            ctx.out.push(d.clone());
        }
    }
    let (bots, publishers) = shape::touched(&ctx.changes);
    ctx.summary.new_publisher = ctx.changes.iter().any(|(path, change)| {
        *change == Change::Added && matches!(classify(path), PathKind::Publisher(_))
    });
    broken::check(&mut ctx, &publishers, &bots);
    for handle in &publishers {
        ctx.summary
            .publisher_files
            .push(format!("publishers/{handle}.toml"));
        publisher::check(&mut ctx, handle);
    }
    for app_id in &bots {
        bot::check(&mut ctx, app_id);
    }
    // Whole-repository rules on the merged result. An error the change brings in is
    // reported wherever it sits, so a change that passes never breaks the default branch;
    // errors already on base count only in the files the change touches.
    let repo_ctx = RepoContext {
        official: input.official,
    };
    let before = check_repo(input.base, &repo_ctx);
    for d in check_repo(head, &repo_ctx) {
        let waived = d.severity == Severity::Warning
            && matches!(d.code, ErrorCode::ReservedWord | ErrorCode::Confusable);
        // Compared by code and file, not message text: a message that names something
        // else (another publisher) must not make an error already on base look new.
        let brought = d.severity == Severity::Error
            && !before
                .iter()
                .any(|b| b.code == d.code && b.file == d.file && b.severity == d.severity);
        if !waived && (brought || ctx.concerns(&d)) {
            ctx.out.push(d);
        }
    }
    let mut diagnostics = Vec::new();
    for d in ctx.out {
        if !diagnostics.contains(&d) {
            diagnostics.push(d);
        }
    }
    PrReport {
        diagnostics,
        summary: ctx.summary,
    }
}
