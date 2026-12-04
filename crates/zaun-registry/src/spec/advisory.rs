//! `advisories/ZBA-YYYY-NNNN.toml`: a security or safety notice about bots or keys.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::ids::{AppId, Version};
use super::key::KeyId;
use super::limits::{
    ADVISORY_AFFECTED_MAX, ADVISORY_DETAILS_MAX, ADVISORY_REFERENCES_MAX,
    ADVISORY_REVOKED_KEYS_MAX, ADVISORY_SUMMARY,
};
use super::link::HttpsUrl;
use super::list::{List, Set, distinct_by_display};
use super::names::AdvisoryId;
use super::text::{Markdown, Text};
use super::value::Date;

distinct_by_display!(KeyId, HttpsUrl);

/// How serious an advisory is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AdvisorySeverity {
    /// Little impact.
    Low,
    /// Limited impact.
    Medium,
    /// Serious impact; update soon.
    High,
    /// Severe impact; act now.
    Critical,
}

/// An advisory file. Maintainers write it; its id equals the file stem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Advisory {
    /// `ZBA-YYYY-NNNN`.
    pub id: AdvisoryId,
    /// When it was published.
    pub published: Date,
    /// When it last changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<Date>,
    /// When it was withdrawn because it was published in error. A withdrawn advisory affects
    /// nothing: no version counts as affected, no bot is delisted and no key is revoked by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<Date>,
    /// How serious it is.
    pub severity: AdvisorySeverity,
    /// One line.
    pub summary: Text<{ ADVISORY_SUMMARY.0 }, { ADVISORY_SUMMARY.1 }>,
    /// The full text, restricted Markdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Markdown<1, ADVISORY_DETAILS_MAX>>,
    /// The bots and versions it covers. One app id may appear in several entries, one per
    /// range.
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub affected: List<Affected, 0, ADVISORY_AFFECTED_MAX>,
    /// Publisher keys of this registry it revokes; they appear in the catalog's
    /// `revoked_keys`.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub revoked_keys: Set<KeyId, 0, ADVISORY_REVOKED_KEYS_MAX>,
    /// Further reading.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub references: Set<HttpsUrl, 0, ADVISORY_REFERENCES_MAX>,
}

/// One affected bot: the versions `v` with `introduced <= v < fixed` in SemVer precedence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Affected {
    /// The bot.
    pub app_id: AppId,
    /// The first affected version; none means every version before `fixed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introduced: Option<Version>,
    /// The first version without the problem; none means no fix yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<Version>,
    /// Removes the whole bot from the catalog, whatever the version range says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delisted: bool,
}

impl Affected {
    /// Whether `version` of `app_id` is affected.
    #[must_use]
    pub fn covers(&self, app_id: &AppId, version: &Version) -> bool {
        use std::cmp::Ordering::Less;
        &self.app_id == app_id
            && self
                .introduced
                .as_ref()
                .is_none_or(|from| version.precedence(from) != Less)
            && self
                .fixed
                .as_ref()
                .is_none_or(|fixed| version.precedence(fixed) == Less)
    }
}
