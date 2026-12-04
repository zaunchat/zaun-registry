//! Rules across publisher files: one owner per namespace, one publisher per key, no
//! registry key as a publisher key, and (as warnings) reserved words and look-alike names.

use std::collections::{BTreeMap, BTreeSet};

use super::rows::is_reserved;
use crate::confusable::{reserved_word, skeletons};
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::{RepoState, overlaps};
use crate::spec::{KeyId, Profile, RegistryConfig};

fn file(handle: &str) -> String {
    format!("publishers/{handle}.toml")
}

pub(super) fn check(state: &RepoState, registry: &RegistryConfig, out: &mut Vec<Diagnostic>) {
    namespaces(state, registry, out);
    keys(state, registry, out);
    names(state, out);
}

/// A namespace held by two publishers is an error on both files. A claim that is not held
/// and overlaps another publisher's claim is a warning: it blocks no one and grants nothing,
/// and registry maintainers remove it (spec section 6).
fn namespaces(state: &RepoState, registry: &RegistryConfig, out: &mut Vec<Diagnostic>) {
    for (handle, p) in &state.publishers {
        for claim in &p.namespaces {
            let ns = claim.name.as_str();
            if registry.profile != Profile::Official && is_reserved(ns) {
                let msg = format!("{ns} is reserved for the official registry");
                out.push(Diagnostic::error(ErrorCode::Reserved, msg).in_file(file(handle)));
            }
            let held = state.holds(handle, claim);
            let others = state.publishers.iter().filter(|(h, _)| *h != handle);
            let overlapping = others.flat_map(|(h, o)| {
                o.namespaces
                    .iter()
                    .filter(|c| overlaps(c.name.as_str(), ns))
                    .map(move |c| (h.as_str(), c))
            });
            let mut first: Option<(&str, bool)> = None;
            for (other, c) in overlapping {
                let theirs = state.holds(other, c);
                if first.is_none_or(|(_, t)| theirs && !t) {
                    first = Some((other, theirs));
                }
            }
            let Some((other, theirs)) = first else {
                continue;
            };
            let d = match (held, theirs) {
                (true, true) => Diagnostic::error(
                    ErrorCode::NamespaceTaken,
                    format!("{ns} overlaps a namespace that publisher {other} also holds"),
                ),
                (false, true) => Diagnostic::warning(
                    ErrorCode::NamespaceTaken,
                    format!("{ns} is not held, and publisher {other} holds a namespace overlapping it; the claim grants nothing"),
                )
                .with_hint("Registry maintainers remove the claim that is not held."),
                (true, false) => continue,
                (false, false) => Diagnostic::warning(
                    ErrorCode::NamespaceTaken,
                    format!("{ns} overlaps a claim of publisher {other}; neither is held, so the first to prove its claim holds it"),
                )
                .with_hint("Prove the namespace with a release under it; a claim that is not held blocks no one."),
            };
            out.push(d.in_file(file(handle)));
        }
    }
}

fn keys(state: &RepoState, registry: &RegistryConfig, out: &mut Vec<Diagnostic>) {
    let proven = state.proven_by_handle();
    let registry_ids: BTreeSet<KeyId> = std::iter::once(registry.id())
        .chain(registry.policy.official.iter().map(|o| o.key.id()))
        .collect();
    let mut listed: BTreeMap<KeyId, Vec<&str>> = BTreeMap::new();
    for (handle, p) in &state.publishers {
        for key in &p.keys {
            listed.entry(key.id).or_default().push(handle);
            if registry_ids.contains(&key.id) {
                let msg = format!("key {} is a registry key, never a publisher key", key.id);
                out.push(Diagnostic::error(ErrorCode::KeyDuplicate, msg).in_file(file(handle)));
            }
        }
    }
    let is_proven = |h: &str, k: &KeyId| proven.get(h).is_some_and(|s| s.contains(k));
    let remove =
        "A registry maintainer removes the key row from the file that does not own the key.";
    for (key, handles) in listed.iter().filter(|(_, hs)| hs.len() > 1) {
        let owner = handles.iter().find(|h| is_proven(h, key));
        let signed = state.signed_by(key);
        for h in handles {
            let d = match owner {
                Some(o) if o != h => Diagnostic::error(
                    ErrorCode::KeyDuplicate,
                    format!("key {key} is a proven key of publisher {o}"),
                )
                .with_hint(remove),
                Some(_) => continue,
                None if signed => Diagnostic::error(
                    ErrorCode::KeyDuplicate,
                    format!("key {key} signed a release and is listed by several publishers, so its owner is unknown"),
                )
                .with_hint(remove),
                None => Diagnostic::warning(
                    ErrorCode::KeyDuplicate,
                    format!(
                        "key {key} is listed by several publishers; it reserves nothing until it signs a release"
                    ),
                ),
            };
            out.push(d.in_file(file(h)));
        }
    }
}

fn names(state: &RepoState, out: &mut Vec<Diagnostic>) {
    let mut forms: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (handle, p) in &state.publishers {
        if let Some(word) = reserved_word(p.name.as_str()) {
            let msg = format!(
                "the name {:?} contains the reserved word {word:?}",
                p.name.as_str()
            );
            out.push(Diagnostic::warning(ErrorCode::ReservedWord, msg).in_file(file(handle)));
        }
        for form in skeletons(p.name.as_str())
            .into_iter()
            .chain(skeletons(handle))
        {
            forms.entry(form).or_default().insert(handle);
        }
    }
    let mut alike: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for handles in forms.values().filter(|h| h.len() > 1) {
        for h in handles {
            alike
                .entry(h)
                .or_default()
                .extend(handles.iter().filter(|o| *o != h));
        }
    }
    for (h, others) in alike {
        let list = others.into_iter().collect::<Vec<_>>().join(", ");
        let msg = format!("publisher {h} looks like publisher {list}");
        out.push(Diagnostic::warning(ErrorCode::Confusable, msg).in_file(file(h)));
    }
}
