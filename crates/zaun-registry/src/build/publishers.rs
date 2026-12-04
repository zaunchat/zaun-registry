//! The catalog's publishers, their verified namespaces, and the revoked keys. Trust facts
//! come only from what CI checked: a GitHub namespace's recorded claimant, a domain proof
//! fetched now, keys proven by accepted releases.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Diagnostic, ErrorCode};
use crate::fetch::Fetch;
use crate::repo::RepoState;
use crate::spec::{
    CatalogPublisher, Handle, KeyId, KeyStatus, Publisher, RevokedKey, VerifiedNamespace,
};
use crate::validate::check_proof;

/// The namespaces of publisher `handle` that are proved now. A GitHub namespace is proved by
/// the claim CI accepted (its `github_id`); a domain namespace by a proof, fetched again,
/// listing a proven key. A failed domain proof drops the signal, with a warning.
fn verified_namespaces(
    proven: &BTreeSet<KeyId>,
    handle: &str,
    publisher: &Publisher,
    fetch: Option<&dyn Fetch>,
    out: &mut Vec<Diagnostic>,
) -> Vec<VerifiedNamespace> {
    let file = format!("publishers/{handle}.toml");
    let mut verified = Vec::new();
    for claim in &publisher.namespaces {
        let namespace = claim.name.clone();
        if claim.name.github_login().is_some() {
            if let Some(id) = claim.github_id {
                verified.push(VerifiedNamespace {
                    namespace,
                    github_id: Some(id),
                    key: None,
                });
            }
            continue;
        }
        let Some(fetch) = fetch else { continue };
        match check_proof(fetch, &claim.name, proven) {
            Ok(key) => verified.push(VerifiedNamespace {
                namespace,
                github_id: None,
                key: Some(key),
            }),
            Err(d) => out.push(
                Diagnostic::warning(d.code, d.message)
                    .in_file(&file)
                    .with_hint(
                        "Fix the proof file; until then the namespace is not shown as verified.",
                    ),
            ),
        }
    }
    verified
}

/// Every publisher named by a listed bot, ordered by handle.
pub(super) fn publishers(
    state: &RepoState,
    listed: &BTreeSet<String>,
    fetch: Option<&dyn Fetch>,
    out: &mut Vec<Diagnostic>,
) -> Vec<CatalogPublisher> {
    let mut result = Vec::new();
    let proven = state.proven_by_handle();
    for handle in listed {
        let Some(publisher) = state.publishers.get(handle) else {
            continue;
        };
        let Ok(h) = handle.parse::<Handle>() else {
            continue;
        };
        let keys = proven.get(handle).cloned().unwrap_or_default();
        let verified_namespaces = verified_namespaces(&keys, handle, publisher, fetch, out);
        result.push(CatalogPublisher {
            handle: h,
            publisher: publisher.clone(),
            verified_namespaces,
        });
    }
    result
}

/// Proven keys whose own publisher file revokes them, and keys of this registry's
/// publishers that an advisory (not withdrawn) revokes, one entry per key, ordered by id.
pub(super) fn revoked_keys(state: &RepoState, out: &mut Vec<Diagnostic>) -> Vec<RevokedKey> {
    let mut keys: BTreeMap<String, RevokedKey> = BTreeMap::new();
    let mut owned: BTreeSet<KeyId> = BTreeSet::new();
    let proven_by = state.proven_by_handle();
    for (handle, publisher) in &state.publishers {
        let proven = proven_by.get(handle).cloned().unwrap_or_default();
        owned.extend(publisher.keys.iter().map(|k| k.id));
        for key in publisher
            .keys
            .iter()
            .filter(|k| k.status == KeyStatus::Revoked && proven.contains(&k.id))
        {
            let (Some(revoked), Ok(h)) = (key.revoked.clone(), handle.parse::<Handle>()) else {
                continue;
            };
            keys.insert(
                key.id.to_string(),
                RevokedKey {
                    id: key.id,
                    revoked,
                    publisher: Some(h),
                    advisory: None,
                },
            );
        }
    }
    for (id, advisory) in state
        .advisories
        .iter()
        .filter(|(_, a)| a.withdrawn.is_none())
    {
        for key in &advisory.revoked_keys {
            if !owned.contains(key) {
                let msg = format!(
                    "{key} is not a key of this registry's publishers; it is left out of revoked_keys"
                );
                out.push(
                    Diagnostic::warning(ErrorCode::KeyUnknown, msg)
                        .in_file(format!("advisories/{id}.toml")),
                );
                continue;
            }
            let entry = keys.entry(key.to_string()).or_insert_with(|| RevokedKey {
                id: *key,
                revoked: advisory.published.clone(),
                publisher: None,
                advisory: None,
            });
            if entry.advisory.is_none() {
                entry.advisory = Some(advisory.id.clone());
            }
        }
    }
    keys.into_values().collect()
}
