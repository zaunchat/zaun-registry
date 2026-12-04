//! The review summary posted on a change: what a maintainer should look at. Every value
//! comes from the verified packages and base, never from text the change asserts about
//! itself; every string that came from the change is escaped when rendered (SEC-15).

mod markdown;
mod ownership;
mod release_md;
mod requested;

pub use markdown::escape_inline;
pub use ownership::OwnershipChange;
pub(crate) use requested::flag_name;
use requested::requested;

use serde::{Deserialize, Serialize};
use zaun_community_protocol::command::object::Manifest;

use crate::delta::permission_delta;
use crate::package::VerifiedPackage;
use crate::spec::{AppId, GitRev, HttpsUrl, KeyId, PermissionDelta, ReleaseRow, Version};
use crate::validate::rows::github_repo;

/// Whether the release's build provenance was checked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceStatus {
    /// Not checked: attestation checks are not built yet.
    #[default]
    NotChecked,
}

/// What a maintainer should look at for one new release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseReview {
    /// The new version.
    pub version: Version,
    /// The delta from the highest earlier release that is not yanked; none for a first
    /// release or when it could not be fetched.
    pub delta: Option<PermissionDelta>,
    /// For a first release (no delta): what the manifest asks for, in plain names.
    pub requested: Vec<String>,
    /// Internet hosts this release reaches that the previous one did not (all of them for
    /// a first release).
    pub new_network_hosts: Vec<String>,
    /// A link to the source changes (`compare`), or to the source tree of a first release.
    pub compare: Option<String>,
    /// Build provenance.
    pub provenance: ProvenanceStatus,
    /// Bytes of the package.
    pub size: u64,
    /// The package's world; hosts that support it run the bot.
    pub world: String,
    /// The signing key.
    pub key: KeyId,
    /// The signing key differs from the previous release's (an approved key transition).
    pub key_changed: bool,
    /// The previous release's version when its file could not be verified as the merged
    /// one, so the delta is unknown and the release counts as widening.
    pub previous_unverified: Option<Version>,
}

impl ReleaseReview {
    /// The review of `row`, whose verified package is `pkg`, after a release built from
    /// `prev_rev` with manifest `prev`.
    #[must_use]
    pub fn new(
        row: &ReleaseRow,
        pkg: &VerifiedPackage,
        source: &HttpsUrl,
        prev_rev: Option<&GitRev>,
        prev: Option<&(Version, Manifest)>,
        key_changed: bool,
    ) -> Self {
        let m = pkg.manifest.manifest();
        let delta = prev.map(|(v, old)| permission_delta(v, old, m));
        let requested = if prev.is_some() {
            Vec::new()
        } else {
            requested(m)
        };
        let new_network_hosts = match &delta {
            Some(d) => d.network_added.clone(),
            None => m.capabilities.network.clone(),
        };
        let compare = github_repo(source).map(|(o, r)| match prev_rev {
            Some(p) => format!(
                "https://github.com/{o}/{r}/compare/{p}...{}",
                row.source_rev
            ),
            None => format!("https://github.com/{o}/{r}/tree/{}", row.source_rev),
        });
        Self {
            version: row.version.clone(),
            delta,
            requested,
            new_network_hosts,
            compare,
            provenance: ProvenanceStatus::NotChecked,
            size: pkg.size,
            world: pkg.header.world.clone(),
            key: pkg.key,
            key_changed,
            previous_unverified: None,
        }
    }

    /// Whether this release asks for more than the previous one, or the previous one could
    /// not be verified (so it may).
    #[must_use]
    pub fn widens(&self) -> bool {
        self.previous_unverified.is_some()
            || self.delta.as_ref().is_some_and(PermissionDelta::widens)
    }
}

/// The review of one change. Its JSON form is what `zreg validate --pr --report-out` writes
/// and `zreg review` reads back; rendering ([`ReviewSummary::to_markdown`]) escapes every
/// value again, so a report file is never trusted to hold safe Markdown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSummary {
    /// The bot the change touches.
    pub app_id: Option<AppId>,
    /// Its publisher's handle, as the head listing names it.
    pub publisher: Option<String>,
    /// The bot is new.
    pub new_bot: bool,
    /// The change adds a publisher file.
    pub new_publisher: bool,
    /// One entry per new release, in order.
    pub releases: Vec<ReleaseReview>,
    /// Ownership changes in publisher files: namespaces claimed, maintainers and keys added
    /// or removed, key statuses changed, each as `(publisher handle, what, value)`.
    pub ownership: Vec<(String, OwnershipChange, String)>,
    /// The publisher files the change adds or edits, by path.
    #[serde(default)]
    pub publisher_files: Vec<String>,
}

impl ReviewSummary {
    /// The labels the review job adds: `expands-permissions`, `new-publisher` and
    /// `new-bot`. A release with no earlier one to compare with (a new bot's first, or any
    /// release of a bot whose base rows could not be read) asks for everything it asks
    /// for, so it counts as expanding permissions when it asks for anything.
    #[must_use]
    pub fn labels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let first_asks = |r: &ReleaseReview| {
            r.delta.is_none() && (!r.requested.is_empty() || !r.new_network_hosts.is_empty())
        };
        if self.releases.iter().any(|r| r.widens() || first_asks(r)) {
            out.push("expands-permissions");
        }
        if self.new_publisher {
            out.push("new-publisher");
        }
        if self.new_bot {
            out.push("new-bot");
        }
        out
    }
}
