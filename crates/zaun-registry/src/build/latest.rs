//! The latest release of each channel.

use std::collections::BTreeSet;

use crate::spec::{CatalogRelease, Channel, KeyId, Latest};

/// The highest stable and pre-release that are not yanked and not signed by a revoked key;
/// the pre-release only when it is higher than the stable one. `releases` is highest first.
pub(super) fn latest(releases: &[CatalogRelease], revoked: &BTreeSet<KeyId>) -> Latest {
    let usable = |c: Channel| {
        releases
            .iter()
            .find(|r| r.channel == c && r.yanked.is_none() && !revoked.contains(&r.key))
            .cloned()
    };
    let stable = usable(Channel::Stable);
    let prerelease = usable(Channel::Prerelease).filter(|p| {
        stable
            .as_ref()
            .is_none_or(|s| p.version.precedence(&s.version).is_gt())
    });
    Latest { stable, prerelease }
}
