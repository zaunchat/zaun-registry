//! Limits of the registry file formats: the one source of every number in the
//! specification's limits table (a test compares them). Text lengths count Unicode scalar
//! values; sizes are bytes.

/// `spec` value of every file in this version of the specification.
pub const SPEC_VERSION: u32 = 1;

/// Registry display name, scalars.
pub const REGISTRY_NAME: (usize, usize) = (1, 64);
/// Publisher display name, scalars.
pub const PUBLISHER_NAME: (usize, usize) = (1, 64);
/// Publisher description, scalars.
pub const PUBLISHER_DESCRIPTION_MAX: usize = 280;
/// Maintainers per publisher.
pub const MAINTAINERS: (usize, usize) = (1, 16);
/// Namespaces per publisher (a new publisher may start with none).
pub const NAMESPACES: (usize, usize) = (0, 8);
/// Keys per publisher (every status).
pub const KEYS: (usize, usize) = (1, 16);

/// Listing summary, scalars.
pub const SUMMARY: (usize, usize) = (1, 140);
/// Categories per listing.
pub const CATEGORIES: (usize, usize) = (1, 3);
/// Tags per listing.
pub const TAGS_MAX: usize = 8;
/// Screenshots per listing.
pub const SCREENSHOTS_MAX: usize = 8;
/// Screenshot alt text, scalars.
pub const ALT_TEXT: (usize, usize) = (1, 200);
/// Declared commands per listing.
pub const COMMANDS_MAX: usize = 100;
/// Declared options per command.
pub const COMMAND_OPTIONS_MAX: usize = 25;
/// Declared command or option description, scalars.
pub const COMMAND_DESCRIPTION: (usize, usize) = (1, 100);
/// Permission explanations per listing.
pub const WHY_MAX: usize = 64;
/// One permission explanation, scalars.
pub const WHY_TEXT: (usize, usize) = (1, 300);
/// Previews per listing.
pub const PREVIEWS_MAX: usize = 4;

/// Release changelog, scalars (Markdown).
pub const CHANGELOG_MAX: usize = 4_000;
/// Yank reason, scalars.
pub const YANK_REASON: (usize, usize) = (1, 200);
/// Releases per bot.
pub const RELEASES_MAX: usize = 1_000;
/// `.zbot` file bytes a registry accepts at most (65 MiB: the protocol's 64 MiB component
/// plus the header, signature and manifest). Also the default.
pub const PACKAGE_BYTES_MAX: u64 = 65 << 20;

/// Advisory summary, scalars.
pub const ADVISORY_SUMMARY: (usize, usize) = (1, 200);
/// Advisory details, scalars (Markdown).
pub const ADVISORY_DETAILS_MAX: usize = 8_000;
/// Affected bots per advisory.
pub const ADVISORY_AFFECTED_MAX: usize = 32;
/// References per advisory.
pub const ADVISORY_REFERENCES_MAX: usize = 16;
/// Keys one advisory revokes.
pub const ADVISORY_REVOKED_KEYS_MAX: usize = 16;

/// Collection title, scalars.
pub const COLLECTION_TITLE: (usize, usize) = (1, 60);
/// Collection description, scalars.
pub const COLLECTION_DESCRIPTION_MAX: usize = 280;
/// Bots per collection.
pub const COLLECTION_BOTS: (usize, usize) = (1, 48);

/// Preview title, scalars.
pub const PREVIEW_TITLE: (usize, usize) = (1, 80);
/// Steps per preview.
pub const PREVIEW_STEPS: (usize, usize) = (1, 40);
/// Text a step shows for an invoke option, a user message or a submitted value, scalars.
pub const PREVIEW_INPUT_MAX: usize = 400;

/// Icon bytes.
pub const ICON_BYTES_MAX: usize = 256 << 10;
/// Icon edge, pixels (square, 64–1024).
pub const ICON_EDGE: (u32, u32) = (64, 1_024);
/// Screenshot or preview picture bytes.
pub const PICTURE_BYTES_MAX: usize = 1 << 20;
/// Screenshot or preview picture edge, pixels.
pub const PICTURE_EDGE_MAX: u32 = 2_560;
/// Link bytes.
pub const LINK_BYTES_MAX: usize = 2_048;
/// Picture path bytes.
pub const MEDIA_PATH_BYTES_MAX: usize = 128;
/// Host names in one policy list.
pub const POLICY_HOSTS_MAX: usize = 8;

/// Bytes of a TOML file (registry, publisher, listing, releases, advisory, collection).
pub const TOML_BYTES_MAX: usize = 64 << 10;
/// Bytes of a preview file.
pub const PREVIEW_BYTES_MAX: usize = 64 << 10;
/// Bytes of a README.
pub const README_BYTES_MAX: usize = 256 << 10;
/// Bytes of `catalog.json` a client reads.
pub const CATALOG_BYTES_MAX: usize = 16 << 20;
/// Bytes of `catalog.json` above which the catalog builder warns: the trigger for sharding
/// the catalog (a later `spec` version). Not a limit; the 16 MiB cap still applies.
pub const CATALOG_WARN_BYTES: usize = 8 << 20;
/// Bytes of a history file a client reads.
pub const HISTORY_BYTES_MAX: usize = 16 << 20;
/// Bytes of a catalog an app passes to a host as a badge source.
pub const BADGE_CATALOG_BYTES_MAX: usize = 8 << 20;
/// Nesting depth of any JSON file (objects and arrays).
pub const JSON_DEPTH_MAX: usize = 32;
/// Nesting depth of quotes and lists that a marketplace renders in Markdown (README,
/// changelog, advisory details); deeper parts are shown as plain text.
pub const MARKDOWN_DEPTH_MAX: usize = 32;
/// Bytes of `/.well-known/zaun-publisher.txt` read for a namespace proof.
pub const NAMESPACE_PROOF_BYTES_MAX: usize = 4 << 10;

/// Redirects followed for one download.
pub const REDIRECTS_MAX: usize = 3;
/// Seconds to connect, for every fetch.
pub const CONNECT_TIMEOUT_SECS: u64 = 10;
/// Seconds for a whole small fetch: catalog, history, namespace proof.
pub const SMALL_FETCH_TIMEOUT_SECS: u64 = 60;
/// Seconds for a whole package download.
pub const PACKAGE_FETCH_TIMEOUT_SECS: u64 = 600;

/// Default catalog lifetime, days.
pub const CATALOG_LIFETIME_DAYS: u64 = 30;
/// Longest catalog lifetime, days.
pub const CATALOG_LIFETIME_DAYS_MAX: u64 = 45;
/// How far ahead of a client's clock `issued_at` and `serial` may be, seconds.
pub const CLOCK_SKEW_SECS: u64 = 86_400;
/// Seconds in a day.
pub const DAY_SECS: u64 = 86_400;
