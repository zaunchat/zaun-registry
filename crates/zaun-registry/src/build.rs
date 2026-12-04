//! Building `catalog.json` and the history files from a validated default branch.
//!
//! [`build`] lists every bot that has at least one release whose re-hosted package verified
//! and matched its row, and that no advisory delists. Output is deterministic: the same
//! inputs give the same bytes ([`canonical_json`]). Time is passed in, never read. The
//! caller validates the branch first ([`crate::validate::check_repo`]), then signs
//! [`BuildOutput::catalog_json`] with [`crate::signing::sign_catalog`].
//!
//! Before that, [`stage`] fetches and verifies the publisher's file of every release the
//! last catalog does not hold, so the publish workflow can re-host it.

mod bots;
mod dropped;
mod io;
mod kept;
mod latest;
mod output;
mod previous;
mod publishers;
mod releases;
mod source;
mod stage;
mod trust;

use std::collections::BTreeSet;

pub use dropped::LeftOut;
pub use io::{BuildInput, BuildOutput, StageOutput};
pub use output::canonical_json;
pub use previous::{Published, next_serial};
pub use source::{DirSource, FetchSource, PackageSource, asset_url};
pub use stage::{Staged, stage};
pub use trust::trust_signals;

use crate::error::{Diagnostic, ErrorCode, Severity};
use crate::spec::limits::DAY_SECS;
use crate::spec::{Catalog, CatalogRegistry, SpecVersion};

fn fail(code: ErrorCode, message: String) -> Vec<Diagnostic> {
    vec![Diagnostic::error(code, message)]
}

/// Builds the catalog. A release that fails is left out with a finding in
/// [`BuildOutput::diagnostics`]: an error when it was published, a warning (also named in
/// [`BuildOutput::left_out`]) when it never was. The rest is still built.
///
/// # Errors
/// When no catalog may be published: no `registry.toml`, an asset base outside the
/// artifact hosts, a published release row or bot directory gone or changed, or a
/// published release that fails to build (SEC-17), a serial too far ahead, or an output
/// that fails its own client checks or the 16 MiB cap.
pub fn build(input: &BuildInput<'_>) -> Result<BuildOutput, Vec<Diagnostic>> {
    let repo = input.repo;
    let Some(registry) = &repo.registry else {
        return Err(fail(
            ErrorCode::Parse,
            "the registry has no valid registry.toml".to_owned(),
        ));
    };
    let policy = &registry.policy;
    if !policy
        .artifact_hosts
        .iter()
        .any(|h| h.as_str() == input.asset_base.host())
    {
        let msg = format!(
            "{} is not an artifact host of this registry",
            input.asset_base.host()
        );
        return Err(fail(ErrorCode::ArtifactUrl, msg));
    }
    let mut out = Vec::new();
    let delisted = bots::delisted(repo);
    if let Some(previous) = input.previous {
        previous::compare(repo, previous, input.asset_base, &delisted, &mut out);
        if out.iter().any(|d| d.severity == Severity::Error) {
            return Err(out);
        }
    }
    let serial =
        next_serial(input.previous.map(|p| p.catalog.serial), input.now).map_err(|d| vec![d])?;
    let revoked_keys = publishers::revoked_keys(repo, &mut out);
    let revoked: BTreeSet<_> = revoked_keys.iter().map(|k| k.id).collect();
    let built = bots::bots(input, &revoked, &mut out).map_err(|d| vec![d])?;
    if let Some(previous) = input.previous {
        let lost = kept::published_kept(previous, &built.versions, &delisted);
        if !lost.is_empty() {
            out.extend(lost);
            return Err(out);
        }
    }
    let (bots, histories, files, left_out) =
        (built.bots, built.histories, built.files, built.left_out);
    let listed_ids: BTreeSet<&str> = bots.iter().map(|b| b.app_id.as_str()).collect();
    let collections = kept::collections(repo, &listed_ids, &mut out);
    let listed: BTreeSet<String> = bots
        .iter()
        .map(|b| b.listing.publisher.to_string())
        .collect();
    let catalog = Catalog {
        spec: SpecVersion,
        registry: CatalogRegistry {
            id: registry.id(),
            name: registry.name.clone(),
            profile: registry.profile,
            catalog_url: registry.catalog_url.clone(),
            homepage: registry.homepage.clone(),
            artifact_hosts: policy.artifact_hosts.clone(),
            redirect_hosts: policy.redirect_hosts.clone(),
        },
        serial,
        issued_at: input.now,
        expires: input
            .now
            .saturating_add(policy.catalog_lifetime_days.get().saturating_mul(DAY_SECS)),
        bots,
        publishers: publishers::publishers(repo, &listed, input.fetch, &mut out),
        advisories: repo.advisories.values().cloned().collect(),
        collections,
        revoked_keys,
    };
    let catalog_json = canonical_json(&catalog).map_err(|d| vec![d])?;
    output::check(&catalog_json, &histories, &mut out).map_err(|d| vec![d])?;
    Ok(BuildOutput {
        catalog,
        catalog_json,
        histories,
        files,
        diagnostics: out,
        left_out,
    })
}
