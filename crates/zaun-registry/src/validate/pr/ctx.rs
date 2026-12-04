//! State shared by the checks of one change.

use std::collections::BTreeMap;

use super::PrInput;
use super::authority::Authority;
use super::shape::Change;
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::{PathKind, RepoState, classify};
use crate::spec::RegistryConfig;
use crate::validate::ReviewSummary;

/// State shared by the checks of one change.
pub(crate) struct Ctx<'a> {
    pub(crate) input: &'a PrInput<'a>,
    pub(crate) head: &'a RepoState,
    pub(crate) registry: &'a RegistryConfig,
    pub(crate) auth: Authority,
    pub(crate) changes: BTreeMap<String, Change>,
    pub(crate) out: Vec<Diagnostic>,
    pub(crate) summary: ReviewSummary,
}

impl Ctx<'_> {
    pub(crate) fn push(&mut self, code: ErrorCode, message: String, file: &str) {
        self.out
            .push(Diagnostic::error(code, message).in_file(file));
    }

    pub(crate) fn push_hinted(&mut self, code: ErrorCode, message: String, file: &str, hint: &str) {
        self.out.push(
            Diagnostic::error(code, message)
                .in_file(file)
                .with_hint(hint.to_owned()),
        );
    }

    pub(crate) fn author(&self) -> u64 {
        self.input.event.author.github_id
    }

    /// Whether the author maintains publisher `handle` on base.
    pub(crate) fn maintains(&self, handle: &str) -> bool {
        let id = self.author();
        self.input
            .base
            .publishers
            .get(handle)
            .is_some_and(|p| p.maintainers.iter().any(|m| m.github_id == id))
    }

    /// Whether a finding about `file` belongs to this change.
    pub(crate) fn concerns(&self, d: &Diagnostic) -> bool {
        let Some(file) = &d.file else { return true };
        let bot_changed = |app_id: &str| {
            self.changes
                .keys()
                .any(|p| matches!(classify(p), PathKind::Bot { app_id: a, .. } if a == app_id))
        };
        // A path problem counts unless it is about a file both sides hold unchanged (a
        // stray file already on base must not block every change); a directory prefix of
        // a case collision has no bytes, so it always counts.
        let base_bytes = self.input.base.bytes(file);
        let unchanged = base_bytes.is_some() && base_bytes == self.head.bytes(file);
        matches!(
            d.code,
            ErrorCode::Fetch | ErrorCode::CatalogRegistry | ErrorCode::CatalogExpired
        ) || (d.code == ErrorCode::Path && !unchanged)
            || self.changes.contains_key(file)
            || matches!(classify(file), PathKind::Bot { app_id, .. } if bot_changed(app_id))
    }
}
