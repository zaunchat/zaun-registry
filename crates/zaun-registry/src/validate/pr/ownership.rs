//! Ownership changes in a publisher file, for the review comment.

use super::Ctx;
use crate::spec::{KeyStatus, Publisher};
use crate::validate::OwnershipChange;

/// What a maintainer reviewing the change should see about who owns what (RG-5).
pub(super) fn summarise(
    ctx: &mut Ctx<'_>,
    handle: &str,
    base: Option<&Publisher>,
    head: &Publisher,
) {
    let mut add = |what: OwnershipChange, value: String| {
        ctx.summary.ownership.push((handle.to_owned(), what, value));
    };
    for c in &head.namespaces {
        if base.is_none_or(|b| !b.namespaces.iter().any(|o| o.name == c.name)) {
            add(OwnershipChange::ClaimsNamespace, c.name.to_string());
        }
    }
    for m in &head.maintainers {
        if base.is_none_or(|b| !b.maintainers.iter().any(|o| o.github_id == m.github_id)) {
            add(
                OwnershipChange::AddsMaintainer,
                format!("{} ({})", m.login, m.github_id),
            );
        }
    }
    for k in &head.keys {
        match base.and_then(|b| b.keys.iter().find(|o| o.id == k.id)) {
            None => add(OwnershipChange::AddsKey, k.id.to_string()),
            Some(o) if o.status != k.status => {
                let to = match k.status {
                    KeyStatus::Active => "active",
                    KeyStatus::Retired => "retired",
                    KeyStatus::Revoked => "revoked",
                };
                add(
                    OwnershipChange::ChangesKeyStatus,
                    format!("{} to {to}", k.id),
                );
            }
            Some(_) => {}
        }
    }
    let Some(base) = base else { return };
    for c in &base.namespaces {
        if !head.namespaces.iter().any(|n| n.name == c.name) {
            add(OwnershipChange::RemovesNamespace, c.name.to_string());
        }
    }
    for m in &base.maintainers {
        if !head.maintainers.iter().any(|n| n.github_id == m.github_id) {
            add(
                OwnershipChange::RemovesMaintainer,
                format!("{} ({})", m.login, m.github_id),
            );
        }
    }
    for k in &base.keys {
        if !head.keys.iter().any(|n| n.id == k.id) {
            add(OwnershipChange::RemovesKey, k.id.to_string());
        }
    }
}
