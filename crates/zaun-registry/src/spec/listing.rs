//! `bots/<app_id>/listing.toml`: how a bot is presented. Mutable; never part of a release.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::declared::{DeclaredCommand, WhyKey};
use super::limits::{
    ALT_TEXT, CATEGORIES, COMMANDS_MAX, PREVIEWS_MAX, SCREENSHOTS_MAX, SUMMARY, TAGS_MAX, WHY_MAX,
    WHY_TEXT,
};
use super::link::HttpsUrl;
use super::list::{Distinct, Set, distinct_by_display};
use super::names::{Handle, Tag};
use super::path::{MediaPath, PreviewPath};
use super::text::Text;
use super::value::Spdx;

/// A listing file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    /// The publisher's handle (`publishers/<handle>.toml`).
    pub publisher: Handle,
    /// One line about what the bot does.
    pub summary: Text<{ SUMMARY.0 }, { SUMMARY.1 }>,
    /// 1–3 categories.
    pub categories: Set<Category, { CATEGORIES.0 }, { CATEGORIES.1 }>,
    /// Search tags.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub tags: Set<Tag, 0, TAGS_MAX>,
    /// The bot's licence, an SPDX expression.
    pub license: Spdx,
    /// Where the source code lives.
    pub source: Source,
    /// Other links.
    #[serde(default, skip_serializing_if = "Links::is_empty")]
    pub links: Links,
    /// A square picture of the bot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<MediaPath>,
    /// Screenshots, in order.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub screenshots: Set<Screenshot, 0, SCREENSHOTS_MAX>,
    /// Slash commands, as the publisher declares them. Nothing checks them against the bot.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub commands: Set<DeclaredCommand, 0, COMMANDS_MAX>,
    /// Why the bot asks for a permission or capability, keyed by its name (at most 64).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(length(max = WHY_MAX))]
    pub why: BTreeMap<WhyKey, Text<{ WHY_TEXT.0 }, { WHY_TEXT.1 }>>,
    /// Scripted previews, in order.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub previews: Set<PreviewPath, 0, PREVIEWS_MAX>,
}

/// A marketplace category.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Community life: welcomes, roles, events.
    Community,
    /// Tools for developers and bot authors.
    Developer,
    /// Fun and social.
    Fun,
    /// Games.
    Games,
    /// Bridges to other services.
    Integrations,
    /// Moderation and safety.
    Moderation,
    /// Music and audio.
    Music,
    /// Productivity: reminders, polls, notes.
    Productivity,
    /// General utilities.
    Utility,
}

/// `[source]` of a listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// The repository, like `https://github.com/alice/ping-bot` (no trailing `/` or `.git`).
    pub repo: HttpsUrl,
}

/// `[links]` of a listing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Links {
    /// The bot's home page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<HttpsUrl>,
    /// Its documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<HttpsUrl>,
    /// Where to ask for help or report a problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support: Option<HttpsUrl>,
}

impl Links {
    /// Whether no link is set.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.homepage.is_none() && self.docs.is_none() && self.support.is_none()
    }
}

/// One screenshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Screenshot {
    /// The picture.
    pub path: MediaPath,
    /// What it shows, for screen readers.
    pub alt: Text<{ ALT_TEXT.0 }, { ALT_TEXT.1 }>,
}

impl Distinct for Screenshot {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.path.to_string()]
    }
}

impl Distinct for Category {
    fn distinct_keys(&self) -> Vec<String> {
        vec![format!("{self:?}")]
    }
}

distinct_by_display!(Tag, PreviewPath);
