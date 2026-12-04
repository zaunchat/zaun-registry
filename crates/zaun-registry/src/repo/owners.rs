//! Who owns what in a checkout: proven keys and held namespaces (spec sections 5 and 6).
//!
//! Both are derived from merged release rows, which PR validation accepted, never from what
//! a publisher file merely lists or claims. A key or a claim that is not proven or held
//! belongs to no one.

use std::collections::{BTreeMap, BTreeSet};

use super::{PathKind, RepoState, classify};
use crate::spec::{KeyId, NamespaceClaim};

/// Whether namespace `a` sits under `b` or `b` under `a` (or they are equal).
#[must_use]
pub fn overlaps(a: &str, b: &str) -> bool {
    let under = |x: &str, y: &str| x.strip_prefix(y).is_some_and(|r| r.starts_with('.'));
    a == b || under(a, b) || under(b, a)
}

impl RepoState {
    /// The registry id and the ids of the registry keys it pins (`policy.official`). No
    /// publisher may list any of them.
    #[must_use]
    pub fn registry_ids(&self) -> Vec<KeyId> {
        self.registry
            .iter()
            .flat_map(|r| {
                std::iter::once(r.id()).chain(r.policy.official.as_ref().map(|o| o.key.id()))
            })
            .collect()
    }

    /// The publisher files that exist but could not be read or parsed. While any is left,
    /// nobody can tell which keys and namespaces that publisher holds.
    #[must_use]
    pub fn broken_publishers(&self) -> Vec<&str> {
        self.broken
            .iter()
            .filter(|p| matches!(classify(p), PathKind::Publisher(_)))
            .map(String::as_str)
            .collect()
    }

    /// The proven keys of every publisher, by handle. A key is proven for publisher `P`
    /// when `P`'s file lists it and it signed a release row, and either a bot `P` lists now
    /// has such a row, or no other publisher file lists the key. So a key stays with its
    /// publisher after its bots are transferred, and never goes to a second file that
    /// copied its id. While a publisher file is broken, the second rule is off: the
    /// broken file may list the key too (fail closed).
    #[must_use]
    pub fn proven_by_handle(&self) -> BTreeMap<String, BTreeSet<KeyId>> {
        let sole_lister_counts = self.broken_publishers().is_empty();
        let mut signed: BTreeSet<KeyId> = BTreeSet::new();
        let mut current: BTreeMap<&str, BTreeSet<KeyId>> = BTreeMap::new();
        for bot in self.bots.values() {
            let Some(rows) = &bot.releases else { continue };
            let keys = rows.releases.iter().map(|r| r.key);
            signed.extend(keys.clone());
            if let Some(listing) = &bot.listing {
                current
                    .entry(listing.publisher.as_str())
                    .or_default()
                    .extend(keys);
            }
        }
        let mut listers: BTreeMap<KeyId, usize> = BTreeMap::new();
        for p in self.publishers.values() {
            for k in &p.keys {
                *listers.entry(k.id).or_default() += 1;
            }
        }
        let mut out = BTreeMap::new();
        for (handle, p) in &self.publishers {
            let mine = current.get(handle.as_str());
            let proven: BTreeSet<KeyId> = p
                .keys
                .iter()
                .map(|k| k.id)
                .filter(|k| {
                    mine.is_some_and(|m| m.contains(k))
                        || (sole_lister_counts && signed.contains(k) && listers.get(k) == Some(&1))
                })
                .collect();
            out.insert(handle.clone(), proven);
        }
        out
    }

    /// The proven keys of publisher `handle` (see [`RepoState::proven_by_handle`]).
    #[must_use]
    pub fn proven_keys(&self, handle: &str) -> BTreeSet<KeyId> {
        self.proven_by_handle().remove(handle).unwrap_or_default()
    }

    /// Whether any release row in the checkout is signed by `key`.
    #[must_use]
    pub fn signed_by(&self, key: &KeyId) -> bool {
        self.bots
            .values()
            .filter_map(|b| b.releases.as_ref())
            .any(|r| r.releases.iter().any(|row| row.key == *key))
    }

    /// Whether publisher `handle` holds `claim`. A GitHub namespace is held by its recorded
    /// `github_id`, which PR validation accepted. A domain namespace is held once a release
    /// of a bot under it, listed by this publisher, was merged: that release passed the
    /// domain proof. A claim that is not held blocks no one and grants nothing.
    #[must_use]
    pub fn holds(&self, handle: &str, claim: &NamespaceClaim) -> bool {
        if claim.name.github_login().is_some() {
            return claim.github_id.is_some();
        }
        self.bots.values().any(|b| {
            b.listing
                .as_ref()
                .is_some_and(|l| l.publisher.as_str() == handle)
                && claim.name.contains(&b.app_id)
                && b.releases.as_ref().is_some_and(|r| !r.releases.is_empty())
        })
    }

    /// The handle of a publisher other than `handle` that holds a namespace overlapping
    /// `name`, if any.
    #[must_use]
    pub fn held_elsewhere(&self, handle: &str, name: &str) -> Option<&str> {
        self.publishers
            .iter()
            .filter(|(h, _)| h.as_str() != handle)
            .find(|(h, p)| {
                p.namespaces
                    .iter()
                    .any(|c| overlaps(c.name.as_str(), name) && self.holds(h, c))
            })
            .map(|(h, _)| h.as_str())
    }
}
