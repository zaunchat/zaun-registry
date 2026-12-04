//! The registry file formats (`spec/registry-spec.md`): serde types with JSON Schemas.
//!
//! Input files a person or tool writes (`registry.toml`, publisher, listing, releases,
//! advisory, collection and preview files) refuse unknown fields. The catalog's and history's
//! own objects accept unknown fields, so a later revision can add optional ones there. The
//! input files a catalog embeds as they are (listing, publisher, advisory, collection) stay
//! strict: a new field in them needs a new `spec` number. A client refuses a `spec` it does
//! not support.
//!
//! Every free-text field is a bounded [`Text`], [`Name`] or [`Markdown`], and every list a
//! bounded [`List`] or [`Set`], so limits hold as soon as a file parses. [`read`] is the one
//! entry point that also caps the file size and JSON depth and runs each format's own rules.

mod advisory;
mod bounded;
mod catalog;
mod checked;
mod collection;
mod declared;
mod delta;
mod history;
mod host;
mod ids;
mod key;
pub mod limits;
mod link;
mod list;
mod listing;
mod manifest;
mod names;
mod parse;
mod path;
mod plain;
pub mod preview;
mod publisher;
mod registry;
mod release;
mod rules;
mod schema;
mod text;
mod trust;
mod value;

pub use advisory::{Advisory, AdvisorySeverity, Affected};
pub use bounded::{Bounded, SpecVersion};
pub use catalog::{
    Catalog, CatalogBot, CatalogCollection, CatalogPublisher, CatalogRegistry, FileRef, Freshness,
    HistoryRef, Latest, RevokedKey, Seen, VerifiedNamespace,
};
pub use collection::Collection;
pub use declared::{CAPABILITY_NAMES, DeclaredCommand, DeclaredOption, Description, WhyKey};
pub use delta::{CapabilityFlag, Change, ConfigKeyAdded, PermissionDelta};
pub use history::{CatalogRelease, History, SourceRef};
pub use host::HostName;
pub use ids::{AppId, Namespace, PUBLIC_SUFFIX_NAMESPACES, Version};
pub use key::{KeyId, RegistryKey};
pub use limits::SPEC_VERSION;
pub use link::HttpsUrl;
pub use list::{Distinct, List, Set};
pub use listing::{Category, Links, Listing, Screenshot, Source};
pub use manifest::{ReleaseManifest, check_display_text};
pub use names::{AdvisoryId, CommandName, CustomId, Handle, Login, Slug, Tag};
pub use parse::{Format, Syntax, from_json, from_toml, json_depth, read};
pub use path::{BotFile, MediaPath, PreviewPath};
pub use plain::plain_message;
pub use preview::{Preview, PreviewModal, Step};
pub use publisher::{KeyStatus, Maintainer, NamespaceClaim, Publisher, PublisherKey};
pub use registry::{
    DEFAULT_ARTIFACT_HOSTS, DEFAULT_REDIRECT_HOSTS, HostList, Policy, Profile, RegistryConfig,
    RegistryName, UpstreamRegistry,
};
pub use release::{Changelog, Channel, ReleaseRow, ReleasesFile, YankReason};
pub use schema::schemas;
pub use text::{Markdown, Name, Text};
pub use trust::{Origin, Provenance, TrustSignals};
pub use value::{Date, GitRev, Sha3Hex, Sha256Hex, Spdx, World, to_hex};

/// Namespaces only the official registry may use (with every namespace under them).
pub const RESERVED_NAMESPACES: [&str; 2] = ["chat.zaun", "org.zaun"];

/// The context string a registry signs `catalog.json` with.
pub const CATALOG_CONTEXT: zaun_community_protocol::crypto::Context =
    zaun_community_protocol::crypto::Context::RegistryCatalog;
