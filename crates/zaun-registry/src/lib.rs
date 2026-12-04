//! Zaun bot registries: the file formats of a registry, their JSON Schemas and the errors
//! validation reports.
//!
//! A registry is a Git repository of bot listings. Its CI checks every change, re-hosts each
//! verified `.zbot` package, and publishes a signed `catalog.json` that clients verify with a
//! pinned key. The normative text is `spec/registry-spec.md`; [`spec`] holds a type for every
//! file it defines. Package parsing, signatures and manifest rules come from
//! `zaun-community-protocol` and are never restated here.

pub mod build;
pub mod confusable;
pub mod delta;
pub mod error;
pub mod fetch;
pub mod keys;
pub mod media;
pub mod package;
pub mod repo;
pub mod signing;
pub mod spec;
pub mod validate;

pub use error::{Diagnostic, ErrorCode, Severity};
