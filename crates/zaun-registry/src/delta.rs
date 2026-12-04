//! The permission delta between two verified manifests (`spec::PermissionDelta`).
//!
//! The delta is **for display only**: it helps a reviewer or an owner read a release. A host
//! decides whether an update needs approval by comparing installed grants with the new
//! manifest (`Grants::within`), never from this. Every value comes from the verified
//! manifests, never from listing text (SEC-29).

use std::collections::BTreeSet;

use zaun_community_protocol::command::object::{Capabilities, Manifest};

use crate::spec::{CapabilityFlag, Change, ConfigKeyAdded, PermissionDelta, Version};

/// The yes/no capabilities `caps` asks for, in a fixed order.
#[must_use]
pub fn capability_flags(caps: &Capabilities) -> BTreeSet<CapabilityFlag> {
    [
        (caps.message_content, CapabilityFlag::MessageContent),
        (caps.members, CapabilityFlag::Members),
        (caps.presence, CapabilityFlag::Presence),
        (caps.timers, CapabilityFlag::Timers),
        (caps.attachments, CapabilityFlag::Attachments),
        (caps.voice, CapabilityFlag::Voice),
        (caps.dms, CapabilityFlag::Dms),
    ]
    .into_iter()
    .filter_map(|(on, flag)| on.then_some(flag))
    .collect()
}

/// `(added, removed)` between two sets, each sorted.
fn diff<T: Ord + Clone>(old: &BTreeSet<T>, new: &BTreeSet<T>) -> (Vec<T>, Vec<T>) {
    (
        new.difference(old).cloned().collect(),
        old.difference(new).cloned().collect(),
    )
}

fn set(items: &[String]) -> BTreeSet<String> {
    items.iter().cloned().collect()
}

fn change<T: PartialEq>(from: T, to: T) -> Option<Change<T>> {
    (from != to).then_some(Change { from, to })
}

/// What `new` asks for beyond, or no longer asks for compared with, `old` (the manifest of
/// version `from`). Lists are sorted; unchanged values are left out.
#[must_use]
pub fn permission_delta(from: &Version, old: &Manifest, new: &Manifest) -> PermissionDelta {
    let (oc, nc) = (&old.capabilities, &new.capabilities);
    let (capabilities_added, capabilities_removed) =
        diff(&capability_flags(oc), &capability_flags(nc));
    let (network_added, network_removed) = diff(&set(&oc.network), &set(&nc.network));
    let (local_network_added, local_network_removed) =
        diff(&set(&oc.local_network), &set(&nc.local_network));
    let (events_added, events_removed) = diff(&set(&old.events), &set(&new.events));
    let config_added = new
        .config
        .iter()
        .filter(|(k, _)| !old.config.contains_key(*k))
        .map(|(key, c)| ConfigKeyAdded {
            key: key.clone(),
            secret: c.secret,
        })
        .collect();
    let config_removed = old
        .config
        .keys()
        .filter(|k| !new.config.contains_key(*k))
        .cloned()
        .collect();
    let limits = |m: &Manifest| m.limits.unwrap_or_default();
    let (ol, nl) = (limits(old), limits(new));
    PermissionDelta {
        from: from.clone(),
        permissions_added: new.permissions.difference(old.permissions),
        permissions_removed: old.permissions.difference(new.permissions),
        capabilities_added,
        capabilities_removed,
        network_added,
        network_removed,
        local_network_added,
        local_network_removed,
        events_added,
        events_removed,
        storage_bytes: change(oc.storage_bytes, nc.storage_bytes),
        update_url: change(old.update_url.clone(), new.update_url.clone()),
        config_added,
        config_removed,
        memory_bytes: change(ol.memory_bytes, nl.memory_bytes),
        cpu_ms: change(ol.cpu_ms, nl.cpu_ms),
    }
}

/// Whether the delta changes nothing at all.
#[must_use]
pub fn is_empty(d: &PermissionDelta) -> bool {
    d.permissions_added.is_empty()
        && d.permissions_removed.is_empty()
        && d.capabilities_added.is_empty()
        && d.capabilities_removed.is_empty()
        && d.network_added.is_empty()
        && d.network_removed.is_empty()
        && d.local_network_added.is_empty()
        && d.local_network_removed.is_empty()
        && d.events_added.is_empty()
        && d.events_removed.is_empty()
        && d.storage_bytes.is_none()
        && d.update_url.is_none()
        && d.config_added.is_empty()
        && d.config_removed.is_empty()
        && d.memory_bytes.is_none()
        && d.cpu_ms.is_none()
}
