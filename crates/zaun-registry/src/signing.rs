//! Signing and verifying what a registry publishes, and what a publisher uploads.
//!
//! - [`sign_catalog`] and [`verify_catalog`]: the detached `catalog.json.sig` over the exact
//!   catalog bytes, with the context `zaun/v1/registry-catalog`, and the checks a client runs
//!   before it trusts a catalog (signature, format, registry id, lifetime, clock, serial).
//! - [`verify_history`]: a history file, accepted only when its hash is the verified
//!   catalog's.
//! - [`SeenStore`]: where a client keeps the highest serial it accepted per registry id, with
//!   a file-backed [`FileSeenStore`] for hosts and CLIs.
//! - [`sign_package`]: signs a `.zbot` file with a publisher key, then checks it as a host
//!   would.
//!
//! Signatures and package parsing are the protocol's; nothing here restates them.

mod atomic;
mod catalog;
mod history;
mod package;
mod seen;
mod seen_file;
mod sig;

pub use catalog::{VerifiedCatalog, verify_catalog, verify_catalog_and_record};
pub use history::verify_history;
pub use package::{SignedPackage, package_diagnostic, sign_package};
pub use seen::{MemorySeenStore, SeenStore};
pub use seen_file::FileSeenStore;
pub use sig::{SIGNATURE_TEXT_BYTES_MAX, decode_signature, sign_catalog};
