//! What the site derives from a verified release: the release a row shows, permission and
//! capability names, covering advisories and latest versions.

use serde::Serialize;
use zaun_registry::spec::{Advisory, CatalogBot, CatalogRelease, RevokedKey};

use super::row::{AdvisoryBrief, LatestVersions, VersionRef};

/// A release with what the site derives from it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseOut {
    /// The release, as in the history file.
    pub release: CatalogRelease,
    /// Permission names its manifest asks for.
    pub permissions: Vec<String>,
    /// Capability flags its manifest asks for.
    pub capabilities: Vec<&'static str>,
    /// Signed by a key in the catalog's `revoked_keys`: treated as yanked.
    pub revoked: bool,
    /// Ids of advisories that cover it and are not withdrawn.
    pub advisories: Vec<String>,
}

/// The release a row shows: stable, else the pre-release.
pub fn shown(bot: &CatalogBot) -> Option<&CatalogRelease> {
    bot.latest
        .stable
        .as_ref()
        .or(bot.latest.prerelease.as_ref())
}

/// The capability flags `c` asks for, by name.
pub fn capability_flags(
    c: &zaun_community_protocol::command::object::Capabilities,
) -> Vec<&'static str> {
    [
        ("message_content", c.message_content),
        ("members", c.members),
        ("presence", c.presence),
        ("timers", c.timers),
        ("attachments", c.attachments),
        ("voice", c.voice),
        ("dms", c.dms),
    ]
    .into_iter()
    .filter_map(|(name, on)| on.then_some(name))
    .collect()
}

/// Permission names of `release`'s manifest, in bit order.
pub fn permission_names(release: &CatalogRelease) -> Vec<String> {
    release
        .manifest
        .manifest()
        .permissions
        .iter_names()
        .map(|(n, _)| n.to_owned())
        .collect()
}

/// Advisories in `all` that cover `release` of `bot` and are not withdrawn.
pub fn covering(
    all: &[Advisory],
    bot: &CatalogBot,
    release: &CatalogRelease,
) -> Vec<AdvisoryBrief> {
    all.iter()
        .filter(|a| a.withdrawn.is_none())
        .filter(|a| {
            a.affected
                .iter()
                .any(|x| x.covers(&bot.app_id, &release.version))
        })
        .map(|a| AdvisoryBrief {
            id: a.id.to_string(),
            severity: a.severity,
            summary: a.summary.to_string(),
        })
        .collect()
}

fn version_ref(r: Option<&CatalogRelease>) -> Option<VersionRef> {
    r.map(|r| VersionRef {
        version: r.version.to_string(),
        date: r.date.clone(),
    })
}

/// The latest versions of `bot`.
pub fn latest(bot: &CatalogBot) -> LatestVersions {
    LatestVersions {
        stable: version_ref(bot.latest.stable.as_ref()),
        prerelease: version_ref(bot.latest.prerelease.as_ref()),
    }
}

/// A history release with what the site derives from it.
pub fn release_out(
    advisories: &[Advisory],
    revoked: &[RevokedKey],
    bot: &CatalogBot,
    release: CatalogRelease,
) -> ReleaseOut {
    ReleaseOut {
        permissions: permission_names(&release),
        capabilities: capability_flags(&release.manifest.manifest().capabilities),
        revoked: revoked.iter().any(|k| k.id == release.key),
        advisories: covering(advisories, bot, &release)
            .into_iter()
            .map(|a| a.id)
            .collect(),
        release,
    }
}
