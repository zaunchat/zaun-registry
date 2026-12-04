//! The official catalog a community registry checks app ids against, and other known
//! catalogs whose names a new bot name must not look like.
//!
//! The pinned key always comes from `registry.toml` (base's, for a pull request):
//! `--official-key` may only confirm it. Without `--official`, a community registry fetches
//! `policy.official.catalog_url`. An expired official catalog freezes a community registry:
//! nothing validates or publishes until the official registry re-signs it.

use clap::Args as ClapArgs;
use zaun_registry::fetch::Fetch;
use zaun_registry::signing::{SIGNATURE_TEXT_BYTES_MAX, VerifiedCatalog, verify_catalog};
use zaun_registry::spec::limits::CATALOG_BYTES_MAX;
use zaun_registry::spec::{Profile, RegistryConfig, RegistryKey};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;
use crate::input::Source;
use crate::keyarg::registry_key;

/// Where the official catalog comes from.
#[derive(Debug, Clone, Default, ClapArgs)]
pub struct OfficialArgs {
    /// The official catalog.json (path or https URL); its signature is read from
    /// <catalog>.sig. Default: policy.official.catalog_url of registry.toml.
    #[arg(long, value_name = "FILE_OR_URL")]
    pub official: Option<String>,
    /// The official registry key (a .pub file or base64url); it must equal
    /// policy.official.key of registry.toml.
    #[arg(long, value_name = "B64_OR_PUB")]
    pub official_key: Option<String>,
}

/// The hint every finding about a stale official catalog carries.
pub const FROZEN: &str = "This community registry is frozen until the official registry re-signs its catalog: nothing validates, merges or publishes until then. Fetch the official catalog again later, or ask the official registry's maintainers.";

/// The verified official catalog, when the registry needs or names one. Findings explain a
/// catalog that could not be had; validation then refuses on its own.
pub fn load(
    registry: &RegistryConfig,
    args: &OfficialArgs,
    now: u64,
    fetch: &dyn Fetch,
) -> Result<(Option<VerifiedCatalog>, Vec<Diagnostic>), Fail> {
    let pinned = registry.policy.official.as_ref();
    if registry.profile != Profile::Community && args.official.is_none() {
        return Ok((None, Vec::new()));
    }
    let given = match &args.official_key {
        Some(text) => Some(registry_key(text).map_err(|d| Fail::usage(d.message))?),
        None => None,
    };
    let key: RegistryKey = match (pinned, given) {
        (Some(p), Some(g)) if p.key != g => {
            let msg = "--official-key is not the key policy.official of registry.toml pins";
            return Ok((
                None,
                vec![at(Diagnostic::error(ErrorCode::CatalogRegistry, msg))],
            ));
        }
        (Some(p), _) => p.key.clone(),
        (None, Some(g)) => g,
        (None, None) => {
            let msg =
                "registry.toml has no policy.official, so the official catalog cannot be verified";
            return Ok((None, vec![at(Diagnostic::error(ErrorCode::Parse, msg))]));
        }
    };
    let source = match (&args.official, pinned) {
        (Some(s), _) => Source::parse(s)?,
        (None, Some(p)) => Source::parse(p.catalog_url.as_str())?,
        (None, None) => return Ok((None, Vec::new())),
    };
    match verified(&source, &key, now, fetch)? {
        Ok(v) => Ok((Some(v), Vec::new())),
        Err(d) => Ok((None, vec![at(d)])),
    }
}

/// What to do when the official catalog cannot be read.
const OFFLINE: &str = "Download catalog.json and catalog.json.sig from policy.official.catalog_url, then pass --official <catalog.json>; the key always comes from registry.toml.";

fn at(d: Diagnostic) -> Diagnostic {
    let hint = match d.code {
        ErrorCode::CatalogExpired => FROZEN.to_owned(),
        ErrorCode::Fetch => OFFLINE.to_owned(),
        _ => d.hint.clone(),
    };
    Diagnostic {
        message: format!("official catalog: {}", d.message),
        ..d
    }
    .with_hint(hint)
    .in_file("registry.toml")
}

/// Reads `source` and `<source>.sig` and verifies them with `key` (no stored serial).
pub fn verified(
    source: &Source,
    key: &RegistryKey,
    now: u64,
    fetch: &dyn Fetch,
) -> Result<Result<VerifiedCatalog, Diagnostic>, Fail> {
    let missing = |s: &Source| match s {
        Source::Path(p) if !p.is_file() => Some(Diagnostic::error(
            ErrorCode::Fetch,
            format!("{} is missing", p.display()),
        )),
        _ => None,
    };
    let sig_source = source.with_suffix(".sig");
    if let Some(d) = missing(source).or_else(|| missing(&sig_source)) {
        return Ok(Err(d.with_hint(OFFLINE)));
    }
    let bytes = match source.read(CATALOG_BYTES_MAX, fetch)? {
        Ok(b) => b,
        Err(d) => return Ok(Err(d)),
    };
    let sig = match sig_source.read(SIGNATURE_TEXT_BYTES_MAX, fetch)? {
        Ok(b) => b,
        Err(d) => return Ok(Err(d)),
    };
    let sig = String::from_utf8_lossy(&sig);
    Ok(verify_catalog(key, &bytes, &sig, now, None))
}

/// Marks a stale official catalog as freezing the registry, wherever the finding came from.
pub fn explain_frozen(found: &mut [Diagnostic]) {
    for d in found.iter_mut() {
        if d.code == ErrorCode::CatalogExpired && d.file.as_deref() == Some("registry.toml") {
            d.hint = FROZEN.to_owned();
        }
    }
}

/// `--known` catalogs, each verified with this registry's key or the official key.
pub fn known(
    sources: &[String],
    keys: &[RegistryKey],
    now: u64,
    fetch: &dyn Fetch,
) -> Result<(Vec<VerifiedCatalog>, Vec<Diagnostic>), Fail> {
    let (mut out, mut found) = (Vec::new(), Vec::new());
    for text in sources {
        let source = Source::parse(text)?;
        let mut why = None;
        for key in keys {
            match verified(&source, key, now, fetch)? {
                Ok(v) => {
                    out.push(v);
                    why = None;
                    break;
                }
                Err(d) => why = Some(d),
            }
        }
        if let Some(d) = why {
            let msg = format!(
                "known catalog {source} does not verify with this registry's key or the official key: {}",
                d.message
            );
            found.push(Diagnostic { message: msg, ..d });
        }
    }
    Ok((out, found))
}
