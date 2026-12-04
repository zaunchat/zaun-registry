//! Reading a registry checkout into a typed [`RepoState`].
//!
//! The checkout is read as data, never executed. [`RepoState::load`] walks it without
//! following any link and refuses (`E-PATH`) symbolic links, submodules, Git LFS pointers,
//! anything that is not a regular file, paths that are not ASCII, and paths that collide
//! when lower-cased. Every file under `bots/`, `publishers/`, `advisories/` and
//! `collections/` must have a shape the registry layout allows. Each file is capped before
//! it is parsed, then read with [`crate::spec::read`], which runs the format's own rules.
//!
//! Loading never stops at the first problem: it returns everything it could read and one
//! [`Diagnostic`] per problem, each naming its file. A file that failed is recorded in
//! [`RepoState::broken`], so a check never mistakes it for a missing or unchanged file.

mod collide;
mod owners;
mod parse;
mod paths;
mod releases;
mod walk;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub use owners::overlaps;
pub use paths::{PathKind, bot_file_allowed, check_path, classify};

use crate::error::Diagnostic;
use crate::spec::{
    Advisory, AppId, Collection, Listing, Preview, Publisher, RegistryConfig, ReleasesFile,
};

/// Everything read from one checkout of a registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoState {
    /// Every regular file that was read, by repository-relative path (`/`-separated).
    pub files: BTreeMap<String, Vec<u8>>,
    /// Paths that exist but could not be read or parsed (links, oversized or invalid files).
    pub broken: BTreeSet<String>,
    /// The bytes of broken files that could be read but not parsed, so an unchanged broken
    /// file is not mistaken for a change.
    pub unparsed: BTreeMap<String, Vec<u8>>,
    /// `registry.toml`, when it parsed.
    pub registry: Option<RegistryConfig>,
    /// Publisher files that parsed, by handle.
    pub publishers: BTreeMap<String, Publisher>,
    /// Bot directories, by app id (present even when their files failed to parse).
    pub bots: BTreeMap<String, BotDir>,
    /// Advisories that parsed, by id.
    pub advisories: BTreeMap<String, Advisory>,
    /// Collections that parsed, by slug.
    pub collections: BTreeMap<String, Collection>,
}

/// One `bots/<app_id>/` directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotDir {
    /// The directory name, which is the app id.
    pub app_id: AppId,
    /// `listing.toml`, when it parsed.
    pub listing: Option<Listing>,
    /// `releases.toml`, when it parsed.
    pub releases: Option<ReleasesFile>,
    /// Preview files that parsed, by path relative to the bot directory.
    pub previews: BTreeMap<String, Preview>,
}

impl BotDir {
    /// `bots/<app_id>`.
    #[must_use]
    pub fn dir(&self) -> String {
        format!("bots/{}", self.app_id)
    }

    /// `bots/<app_id>/<rel>`.
    #[must_use]
    pub fn path(&self, rel: &str) -> String {
        format!("bots/{}/{rel}", self.app_id)
    }
}

/// A loaded checkout and every problem found while loading it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// What could be read.
    pub state: RepoState,
    /// One finding per problem, each naming its file.
    pub diagnostics: Vec<Diagnostic>,
}

impl RepoState {
    /// Reads the checkout at `root`. `.git` at the root is skipped; nothing is followed.
    #[must_use]
    pub fn load(root: &Path) -> Loaded {
        let tree = walk::walk(root);
        let mut loaded = Self::from_files(tree.files);
        loaded.state.broken.extend(tree.broken);
        let mut diagnostics = tree.diagnostics;
        diagnostics.append(&mut loaded.diagnostics);
        loaded.diagnostics = diagnostics;
        loaded
    }

    /// Builds the state from file contents already in memory (path to bytes). Applies the
    /// same path, size and format rules as [`RepoState::load`], except those about links.
    #[must_use]
    pub fn from_files(files: BTreeMap<String, Vec<u8>>) -> Loaded {
        parse::parse(files)
    }

    /// The bytes of `bots/<app_id>/<rel>`, if it was read.
    #[must_use]
    pub fn bot_file(&self, app_id: &str, rel: &str) -> Option<&[u8]> {
        self.files
            .get(&format!("bots/{app_id}/{rel}"))
            .map(Vec::as_slice)
    }

    /// The handle and file of the publisher `app_id`'s listing names, when both parsed.
    #[must_use]
    pub fn publisher_of(&self, app_id: &str) -> Option<(&str, &Publisher)> {
        let handle = self.bots.get(app_id)?.listing.as_ref()?.publisher.as_str();
        self.publishers
            .get_key_value(handle)
            .map(|(h, p)| (h.as_str(), p))
    }

    /// The bytes of `path`, parsed or not; `None` when it is missing or could not be read.
    #[must_use]
    pub fn bytes(&self, path: &str) -> Option<&[u8]> {
        self.files
            .get(path)
            .or_else(|| self.unparsed.get(path))
            .map(Vec::as_slice)
    }

    /// Whether `path` exists in this checkout, readable or not.
    #[must_use]
    pub fn has(&self, path: &str) -> bool {
        self.files.contains_key(path) || self.broken.contains(path)
    }
}
