//! A shown bot's row of `bots.json` and its `bots/<app_id>.json`: the full detail a bot page
//! renders.

use serde::Serialize;
use zaun_registry::spec::{Advisory, CatalogBot, CatalogPublisher, Listing, Preview, Sha3Hex};

use super::derive::{
    ReleaseOut, capability_flags, covering, latest, permission_names, release_out, shown,
};
use super::files::{BotFiles, media_path};
use super::load::Loaded;
use super::model::{PublisherRef, RegistryRef};
use super::row::{BotRow, Reach};
use super::trust::signals;

/// `bots/<app_id>.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotDetail {
    /// The same row as in `bots.json`.
    pub summary: BotRow,
    /// The listing, as in the catalog.
    pub listing: Listing,
    /// The publisher file and its verified namespaces, as in the catalog.
    pub publisher: CatalogPublisher,
    /// The listing's files, each verified and copied under `media/`.
    pub files: Vec<FileOut>,
    /// The README (Markdown, not yet sanitized: render it through the site's sanitizer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readme: Option<String>,
    /// The preview scripts, in the listing's order.
    pub previews: Vec<PreviewOut>,
    /// Every release, highest version first, yanked ones included.
    pub releases: Vec<ReleaseOut>,
    /// Every advisory of its registry that lists this bot, withdrawn ones included.
    pub advisories: Vec<Advisory>,
}

/// A verified file.
#[derive(Debug, Serialize)]
pub struct FileOut {
    /// Relative to the bot's directory (`icon.webp`).
    pub path: String,
    /// `SHA3-256`.
    pub sha3: Sha3Hex,
    /// Bytes.
    pub size: u64,
    /// Where the site serves it, under the site root.
    pub media: String,
}

/// A preview script.
#[derive(Debug, Serialize)]
pub struct PreviewOut {
    /// Its path (`previews/ping.json`).
    pub path: String,
    /// The script, as published.
    pub preview: Preview,
}

/// The row and detail of `bot` from source `src`.
pub fn build(
    src: &Loaded,
    registry: &RegistryRef,
    bot: &CatalogBot,
    publisher: (&CatalogPublisher, PublisherRef),
    files: BotFiles,
) -> Option<(BotRow, BotDetail)> {
    let release = shown(bot)?;
    let catalog = &src.verified.catalog;
    let reg = src.verified.registry;
    let app_id = bot.app_id.as_str();
    let m = release.manifest.manifest();
    let has = |p: &str| files.paths.iter().any(|f| f == p);
    let icon = bot
        .listing
        .icon
        .as_ref()
        .filter(|i| has(i.as_str()))
        .map(|i| media_path(&reg, app_id, i.as_str()));
    let row = BotRow {
        app_id: app_id.to_owned(),
        name: m.name.clone(),
        summary: bot.listing.summary.to_string(),
        description: m.description.clone(),
        publisher: publisher.1,
        origin: src.origin,
        registry: registry.clone(),
        version: release.version.to_string(),
        channel: release.channel,
        updated: release.date.clone(),
        icon,
        commands: bot
            .listing
            .commands
            .iter()
            .map(|c| c.name.to_string())
            .collect(),
        reach: Reach {
            network: m.capabilities.network.clone(),
            reads_all: m.capabilities.message_content,
        },
        categories: bot.listing.categories.iter().copied().collect(),
        tags: bot.listing.tags.iter().map(ToString::to_string).collect(),
        license: bot.listing.license.to_string(),
        permissions: permission_names(release),
        capabilities: capability_flags(&m.capabilities),
        local_network: m.capabilities.local_network.clone(),
        storage_bytes: m.capabilities.storage_bytes,
        events: m.events.clone(),
        memory_bytes: m.limits.and_then(|l| l.memory_bytes),
        cpu_ms: m.limits.and_then(|l| l.cpu_ms),
        size: release.size,
        world: release.world.to_string(),
        latest: latest(bot),
        first_released: files
            .history
            .releases
            .iter()
            .map(|r| &r.date)
            .min_by(|a, b| a.as_str().cmp(b.as_str()))
            .unwrap_or(&release.date)
            .clone(),
        trust: signals(src.origin, reg, publisher.0, &bot.app_id, release),
        advisories: covering(&catalog.advisories, bot, release),
        previews: files.previews.len(),
        screenshots: bot
            .listing
            .screenshots
            .iter()
            .filter(|s| has(s.path.as_str()))
            .count(),
    };
    let detail = BotDetail {
        summary: row.clone(),
        listing: bot.listing.clone(),
        publisher: publisher.0.clone(),
        files: bot
            .files
            .iter()
            .filter(|f| has(f.path.as_str()))
            .map(|f| FileOut {
                path: f.path.to_string(),
                sha3: f.sha3.clone(),
                size: f.size,
                media: media_path(&reg, app_id, f.path.as_str()),
            })
            .collect(),
        readme: files.readme,
        previews: files
            .previews
            .into_iter()
            .map(|(path, preview)| PreviewOut { path, preview })
            .collect(),
        releases: files
            .history
            .releases
            .into_iter()
            .map(|r| release_out(&catalog.advisories, &catalog.revoked_keys, bot, r))
            .collect(),
        advisories: catalog
            .advisories
            .iter()
            .filter(|a| a.affected.iter().any(|x| x.app_id == bot.app_id))
            .cloned()
            .collect(),
    };
    Some((row, detail))
}
