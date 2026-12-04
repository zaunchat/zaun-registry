//! The catalog last published (`--previous`): a directory or an https location holding
//! `catalog.json`, `catalog.json.sig` and `history/<app_id>.json`. It is verified with the
//! registry's own key from `registry.toml`, and every history file against the hash the
//! catalog lists, before anything in it is used. An expired previous catalog is fine: it
//! is the one being replaced.

use clap::Args as ClapArgs;
use zaun_registry::build::Published;
use zaun_registry::fetch::Fetch;
use zaun_registry::signing::{VerifiedCatalog, verify_history};
use zaun_registry::spec::limits::HISTORY_BYTES_MAX;
use zaun_registry::spec::{Catalog, HistoryRef, RegistryKey};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;
use crate::input::Source;
use crate::official::verified;

/// Where the last published catalog is.
#[derive(Debug, Clone, Default, ClapArgs)]
pub struct PreviousArgs {
    /// The last published catalog: a directory or base URL holding catalog.json, or the
    /// catalog.json itself (path or https URL). Its .sig and history/ sit next to it.
    #[arg(long, value_name = "URL_OR_DIR")]
    pub previous: Option<String>,
}

/// The catalog.json `text` names.
fn catalog_source(text: &str) -> Result<Source, Fail> {
    let source = Source::parse(text)?;
    Ok(match source {
        Source::Path(p) if p.is_dir() => Source::Path(p.join("catalog.json")),
        Source::Url(mut u) if !u.path().ends_with(".json") => {
            let path = format!("{}/catalog.json", u.path().trim_end_matches('/'));
            u.set_path(&path);
            Source::Url(u)
        }
        other => other,
    })
}

fn tag(source: &Source, d: Diagnostic) -> Diagnostic {
    Diagnostic {
        message: format!("previous catalog {source}: {}", d.message),
        ..d
    }
}

/// The verified previous catalog at `source`, without its histories.
fn verified_at(
    source: &Source,
    key: &RegistryKey,
    now: u64,
    fetch: &dyn Fetch,
) -> Result<Result<VerifiedCatalog, Diagnostic>, Fail> {
    Ok(verified(source, key, now, fetch)?.map_err(|d| {
        tag(source, d).with_hint(
            "Pass the catalog this registry published last, signed by the key in registry.toml.",
        )
    }))
}

/// The verified previous catalog alone (no histories), or the finding that refuses it.
pub fn catalog(
    text: &str,
    key: &RegistryKey,
    now: u64,
    fetch: &dyn Fetch,
) -> Result<Result<Catalog, Diagnostic>, Fail> {
    let source = catalog_source(text)?;
    Ok(verified_at(&source, key, now, fetch)?.map(|c| c.catalog))
}

/// The verified previous catalog and histories, or the findings that refuse it.
pub fn load(
    text: &str,
    key: &RegistryKey,
    now: u64,
    fetch: &dyn Fetch,
) -> Result<Result<Published, Vec<Diagnostic>>, Fail> {
    let source = catalog_source(text)?;
    let tag = |d: Diagnostic| tag(&source, d);
    let catalog = match verified_at(&source, key, now, fetch)? {
        Ok(c) => c,
        Err(d) => return Ok(Err(vec![d])),
    };
    let mut histories = std::collections::BTreeMap::new();
    let mut found = Vec::new();
    for bot in &catalog.catalog.bots {
        let rel = HistoryRef::path(&bot.app_id);
        let bytes = match source.sibling(&rel)?.read(HISTORY_BYTES_MAX, fetch)? {
            Ok(b) => b,
            Err(d) => {
                found.push(tag(d));
                continue;
            }
        };
        match verify_history(&catalog, bot.app_id.as_str(), &bytes) {
            Ok(h) => {
                histories.insert(bot.app_id.to_string(), h);
            }
            Err(d) => found.push(tag(d)),
        }
    }
    if !found.is_empty() {
        return Ok(Err(found));
    }
    Ok(Ok(Published {
        catalog: catalog.catalog,
        histories,
    }))
}

/// Refuses a build or stage with neither `--previous` nor `--first-build`.
pub fn required() -> Diagnostic {
    Diagnostic::error(
        ErrorCode::Fetch,
        "no previous catalog was given, so published releases cannot be kept or compared",
    )
    .with_hint("Pass --previous with the live catalog's URL; only the very first build of a registry uses --first-build.")
}
