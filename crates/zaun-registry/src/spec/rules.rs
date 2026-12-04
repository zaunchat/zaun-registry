//! The [`Format`] of every registry file, with the rules that span several fields of one
//! file. Rules that need other files, the base branch or the network belong to validation.

mod files;
mod preview;

use super::limits::{CATALOG_BYTES_MAX, HISTORY_BYTES_MAX, PREVIEW_BYTES_MAX, TOML_BYTES_MAX};
use super::parse::{Format, Syntax};
use super::{
    Advisory, Catalog, Collection, History, Listing, Preview, Publisher, RegistryConfig,
    ReleasesFile,
};
use crate::error::{Diagnostic, ErrorCode};

/// Declares TOML formats with their checks.
macro_rules! toml_format {
    ($($ty:ty => $check:expr),* $(,)?) => {
        $(impl Format for $ty {
            const SYNTAX: Syntax = Syntax::Toml;
            const MAX_BYTES: usize = TOML_BYTES_MAX;
            fn check(&self) -> Result<(), Diagnostic> {
                let check: fn(&Self) -> Result<(), Diagnostic> = $check;
                check(self)
            }
        })*
    };
}

toml_format! {
    RegistryConfig => files::registry,
    Publisher => files::publisher,
    Listing => files::listing,
    ReleasesFile => files::releases,
    Advisory => files::advisory,
    Collection => |_| Ok(()),
}

impl Format for Preview {
    const SYNTAX: Syntax = Syntax::Json;
    const MAX_BYTES: usize = PREVIEW_BYTES_MAX;
    fn check(&self) -> Result<(), Diagnostic> {
        preview::check(self)
    }
}

impl Format for Catalog {
    const SYNTAX: Syntax = Syntax::Json;
    const MAX_BYTES: usize = CATALOG_BYTES_MAX;
    const SPEC_CODE: ErrorCode = ErrorCode::CatalogSpec;
    fn check(&self) -> Result<(), Diagnostic> {
        Catalog::check(self)
    }
}

/// A history file is checked against its catalog entry with [`History::check`].
impl Format for History {
    const SYNTAX: Syntax = Syntax::Json;
    const MAX_BYTES: usize = HISTORY_BYTES_MAX;
    const SPEC_CODE: ErrorCode = ErrorCode::CatalogSpec;
}
