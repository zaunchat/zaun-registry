//! `collections/<slug>.toml`: a curated list of bots. Maintainers only.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::ids::AppId;
use super::limits::{COLLECTION_BOTS, COLLECTION_DESCRIPTION_MAX, COLLECTION_TITLE};
use super::list::{Set, distinct_by_display};
use super::text::{Name, Text};

distinct_by_display!(AppId);

/// A collection file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Collection {
    /// Its title.
    pub title: Name<{ COLLECTION_TITLE.0 }, { COLLECTION_TITLE.1 }>,
    /// What ties the bots together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text<1, COLLECTION_DESCRIPTION_MAX>>,
    /// The bots, in order; each must be in the same registry.
    pub bots: Set<AppId, { COLLECTION_BOTS.0 }, { COLLECTION_BOTS.1 }>,
}
