//! One new release in the review comment: its permission delta (new internet hosts first),
//! size, world, key and source link.

use std::fmt::Write as _;

use super::markdown::{code, list};
use super::{ReleaseReview, flag_name};
use crate::spec::{CapabilityFlag, PermissionDelta};

fn flags(items: &[CapabilityFlag]) -> Vec<String> {
    items.iter().map(flag_name).collect()
}

fn line(out: &mut String, label: &str, items: &[String]) {
    if !items.is_empty() {
        let _ = writeln!(out, "- {label}: {}", list(items));
    }
}

fn delta(out: &mut String, d: &PermissionDelta) {
    let names = |p: zaun_community_protocol::bits::Permissions| -> Vec<String> {
        let mut v: Vec<String> = p.iter_names().map(|(n, _)| n.to_owned()).collect();
        let unnamed = p
            .difference(zaun_community_protocol::bits::Permissions::all())
            .bits();
        if unnamed != 0 {
            v.push(format!("bits {unnamed}"));
        }
        v
    };
    let _ = writeln!(out, "- Compared with {}", code(d.from.as_str()));
    if !d.network_added.is_empty() {
        let _ = writeln!(
            out,
            "- **Reaches new internet hosts:** {}",
            list(&d.network_added)
        );
    }
    line(out, "**Permissions added**", &names(d.permissions_added));
    line(out, "**Capabilities added**", &flags(&d.capabilities_added));
    line(out, "**Local network added**", &d.local_network_added);
    line(out, "Permissions removed", &names(d.permissions_removed));
    line(out, "Capabilities removed", &flags(&d.capabilities_removed));
    line(out, "Internet hosts removed", &d.network_removed);
    line(out, "Events added", &d.events_added);
    line(
        out,
        "Settings added",
        &d.config_added
            .iter()
            .map(|c| c.key.clone())
            .collect::<Vec<_>>(),
    );
    if let Some(s) = d.storage_bytes {
        let _ = writeln!(out, "- Storage: {} → {} bytes", s.from, s.to);
    }
    if let Some(u) = &d.update_url {
        let show = |v: &Option<String>| v.as_deref().map_or_else(|| "none".to_owned(), code);
        let _ = writeln!(out, "- update_url: {} → {}", show(&u.from), show(&u.to));
    }
}

pub(super) fn release(out: &mut String, r: &ReleaseReview) {
    let _ = writeln!(out, "\n### Release {}\n", code(r.version.as_str()));
    match &r.delta {
        Some(d) => delta(out, d),
        None => {
            let _ = match &r.previous_unverified {
                Some(v) => writeln!(
                    out,
                    "- **Release {} could not be verified, so the delta is unknown: review every permission**",
                    code(v.as_str())
                ),
                None => writeln!(out, "- First release (no earlier release to compare with)"),
            };
            line(out, "Asks for", &r.requested);
            line(out, "**Reaches internet hosts**", &r.new_network_hosts);
        }
    }
    let _ = writeln!(out, "- Size: {} bytes · world {}", r.size, code(&r.world));
    let key = r.key.to_string();
    let changed = if r.key_changed {
        " · **key changed: hosts treat this as a new install**"
    } else {
        ""
    };
    let _ = writeln!(
        out,
        "- Signing key {}{changed}",
        code(key.get(..8).unwrap_or(&key))
    );
    if let Some(link) = &r.compare {
        let _ = writeln!(out, "- Source: <{link}>");
    }
    let _ = writeln!(out, "- Build provenance: not checked");
}
