//! One row of `bots.json`: what listing, browse and search need about a bot, taken from its
//! latest release (stable, else the pre-release).

use serde::Serialize;
use zaun_registry::spec::{Category, Date};

use super::model::{PublisherRef, RegistryRef};
use super::trust::Trust;

/// A row of `bots.json`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotRow {
    /// The app id.
    pub app_id: String,
    /// The manifest's name.
    pub name: String,
    /// The listing's one-line summary.
    pub summary: String,
    /// The manifest's description (restricted Markdown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The publisher.
    pub publisher: PublisherRef,
    /// Official, community or third party (same as `trust.origin`).
    pub origin: zaun_registry::spec::Origin,
    /// The registry it is shown from.
    pub registry: RegistryRef,
    /// The version the row shows.
    pub version: String,
    /// `stable` or `prerelease`.
    pub channel: zaun_registry::spec::Channel,
    /// The date of that release (`YYYY-MM-DD`).
    pub updated: Date,
    /// The icon, as a media path under the site root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Declared command names, without the slash.
    pub commands: Vec<String>,
    /// What it reads and reaches, at a glance.
    pub reach: Reach,
    /// Categories, in the listing's order.
    pub categories: Vec<Category>,
    /// Tags.
    pub tags: Vec<String>,
    /// The licence (SPDX).
    pub license: String,
    /// Permission names it asks for (`SEND_MESSAGES`).
    pub permissions: Vec<String>,
    /// Capability flags it asks for (`message_content`, `timers`, …).
    pub capabilities: Vec<&'static str>,
    /// Local `host:port` addresses it asks to reach.
    pub local_network: Vec<String>,
    /// Storage quota it asks for, bytes.
    pub storage_bytes: u64,
    /// Event types it wants.
    pub events: Vec<String>,
    /// Memory it asks for, bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// CPU per call it asks for, ms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_ms: Option<u32>,
    /// Package size, bytes.
    pub size: u64,
    /// The WIT world.
    pub world: String,
    /// The latest release of each channel.
    pub latest: LatestVersions,
    /// The date of the earliest release the registry lists, yanked ones included.
    pub first_released: Date,
    /// The trust signals of the shown release.
    pub trust: Trust,
    /// Advisories of its registry that cover the shown version and are not withdrawn.
    pub advisories: Vec<AdvisoryBrief>,
    /// How many preview scripts it has.
    pub previews: usize,
    /// Screenshot count.
    pub screenshots: usize,
}

/// The at-a-glance reach.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    /// Internet hosts it may contact; empty for none.
    pub network: Vec<String>,
    /// Reads every message in channels it can see (`message_content`).
    pub reads_all: bool,
}

/// Latest versions.
#[derive(Debug, Clone, Serialize)]
pub struct LatestVersions {
    /// The latest stable release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stable: Option<VersionRef>,
    /// The latest pre-release, when newer than stable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prerelease: Option<VersionRef>,
}

/// A version and its date.
#[derive(Debug, Clone, Serialize)]
pub struct VersionRef {
    /// The version.
    pub version: String,
    /// Its date.
    pub date: Date,
}

/// An advisory in brief.
#[derive(Debug, Clone, Serialize)]
pub struct AdvisoryBrief {
    /// `ZBA-…`.
    pub id: String,
    /// low, medium, high or critical.
    pub severity: zaun_registry::spec::AdvisorySeverity,
    /// One line.
    pub summary: String,
}
