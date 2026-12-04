//! [`check_repo`]: the rules of a whole checkout.

use std::collections::BTreeSet;

use super::{bots, publishers};
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::RepoState;
use crate::signing::VerifiedCatalog;
use crate::spec::{Profile, RegistryConfig};

/// What whole-repository validation needs beyond the checkout.
#[derive(Debug, Clone, Copy, Default)]
pub struct RepoContext<'a> {
    /// The official catalog, verified with the key `policy.official` pins. A community
    /// registry fails validation without it (SEC-11).
    pub official: Option<&'a VerifiedCatalog>,
}

/// Checks a checkout on its own: every rule that needs no base branch, no author and no
/// package. Rules a registry maintainer may override (reserved words, look-alike names) are
/// warnings here; [`super::validate_pr`] enforces them on the change that introduces them.
#[must_use]
pub fn check_repo(state: &RepoState, ctx: &RepoContext<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(registry) = &state.registry else {
        if !state.broken.contains("registry.toml") {
            let d = Diagnostic::error(ErrorCode::Parse, "the registry has no registry.toml")
                .in_file("registry.toml")
                .with_hint("Create registry.toml with `zreg init`.");
            out.push(d);
        }
        return out;
    };
    publishers::check(state, registry, &mut out);
    let official = official_ids(registry, ctx, &mut out);
    for bot in state.bots.values() {
        bots::check(state, registry, bot, official.as_ref(), &mut out);
    }
    for (slug, collection) in &state.collections {
        for app_id in &collection.bots {
            if !state.bots.contains_key(app_id.as_str()) {
                let msg = format!("{app_id} is not a bot of this registry");
                out.push(
                    Diagnostic::error(ErrorCode::Parse, msg)
                        .in_file(format!("collections/{slug}.toml")),
                );
            }
        }
    }
    let keys: BTreeSet<_> = state
        .publishers
        .values()
        .flat_map(|p| p.keys.iter().map(|k| k.id))
        .collect();
    for (id, advisory) in &state.advisories {
        for key in advisory.revoked_keys.iter().filter(|k| !keys.contains(k)) {
            let msg =
                format!("{key} is not a key of this registry's publishers; it is not revoked here");
            out.push(
                Diagnostic::warning(ErrorCode::KeyUnknown, msg)
                    .in_file(format!("advisories/{id}.toml")),
            );
        }
    }
    out
}

/// The official catalog's app ids, for a community registry. Without a verified official
/// catalog of the pinned key, a community registry fails.
fn official_ids(
    registry: &RegistryConfig,
    ctx: &RepoContext<'_>,
    out: &mut Vec<Diagnostic>,
) -> Option<BTreeSet<String>> {
    if registry.profile != Profile::Community {
        return None;
    }
    let at = |d: Diagnostic| d.in_file("registry.toml");
    let Some(official) = ctx.official else {
        let msg = "the official catalog was not fetched and verified, so app ids cannot be checked";
        out.push(at(Diagnostic::error(ErrorCode::Fetch, msg).with_hint(
            "Fetch policy.official's catalog and verify it with its pinned key, then retry.",
        )));
        return None;
    };
    let pinned = registry.policy.official.as_ref().map(|o| o.key.id());
    if pinned != Some(official.registry) {
        let msg = "the official catalog given was not verified with policy.official's key";
        out.push(at(Diagnostic::error(ErrorCode::CatalogRegistry, msg)));
        return None;
    }
    // An expired official catalog may be a replay that hides app ids added since; with no
    // stored serial in CI, its expiry is what bounds that.
    if let Err(d) = official.installable() {
        let msg = format!("the official catalog given is not current: {}", d.message);
        out.push(at(Diagnostic::error(ErrorCode::CatalogExpired, msg).with_hint(
            "Fetch the official catalog again; the official registry re-signs it before it expires.",
        )));
        return None;
    }
    Some(
        official
            .catalog
            .bots
            .iter()
            .map(|b| b.app_id.to_string())
            .collect(),
    )
}
