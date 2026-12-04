//! `verifyCatalog`: the registry's client verification of `catalog.json`.

use serde::{Deserialize, Serialize};
use zaun_registry::keys::public_key_from_b64;
use zaun_registry::signing::{VerifiedCatalog, verify_catalog};
use zaun_registry::spec::{Freshness, Profile, RegistryKey, Seen, Sha3Hex};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::report::ErrorReport;

/// What a caller stored for a registry after an earlier success: `{serial, sha3}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenInput {
    /// The highest serial accepted.
    pub serial: u64,
    /// `SHA3-256` of the catalog accepted with it, hex.
    pub sha3: Sha3Hex,
}

impl SeenInput {
    /// Parses the optional `seenJson` argument.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when it is given but malformed: the stored state cannot be used.
    pub fn parse(json: Option<&str>) -> Result<Option<Seen>, Diagnostic> {
        let Some(json) = json.filter(|j| !j.trim().is_empty()) else {
            return Ok(None);
        };
        let input: Self = serde_json::from_str(json).map_err(|e| {
            Diagnostic::error(
                ErrorCode::CatalogSerial,
                format!("the stored serial state is malformed: {e}"),
            )
            .with_hint("Pass the `seen` object an earlier verification returned, unchanged.")
        })?;
        Ok(Some(Seen {
            serial: input.serial,
            sha3: input.sha3,
        }))
    }
}

/// The result of `verifyCatalog`. When `ok` is false, only `errors` is meaningful. When `ok`
/// is true but `installable` is false, the catalog has expired: show it with a warning,
/// apply its advisories, yanks and revoked keys, and never install or update from it
/// (`errors` then holds `E-CATALOG-EXPIRED`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct CatalogReport {
    /// Whether the catalog is authentic and passed every check before expiry.
    pub ok: bool,
    /// Whether installs and updates may use it: `ok` and not expired.
    pub installable: bool,
    /// The registry id (the pinned key's id), base64url.
    pub registry_id: Option<String>,
    /// The registry's own name: a claim, shown with the id.
    pub name: Option<String>,
    /// The registry's own profile: a claim, never a badge.
    pub profile: Option<Profile>,
    /// The catalog's serial.
    pub serial: Option<u64>,
    /// When it was signed, Unix seconds.
    pub issued_at: Option<u64>,
    /// When it expires, Unix seconds.
    pub expires: Option<u64>,
    /// Whether it has expired: browse only, never install or update from it.
    pub expired: bool,
    /// How many bots it lists.
    pub bots: usize,
    /// `SHA3-256` of the catalog bytes, hex.
    pub sha3: Option<String>,
    /// What to store for this registry (pass it back as `seenJson` next time).
    pub seen: Option<SeenInput>,
    /// What failed.
    pub errors: Vec<ErrorReport>,
}

impl CatalogReport {
    /// A report of one failure.
    #[must_use]
    pub fn failed(d: Diagnostic) -> Self {
        Self {
            errors: vec![d.into()],
            ..Self::default()
        }
    }
}

/// Verifies `catalog.json` bytes and the text of `catalog.json.sig` against the pinned
/// registry key (base64url), at Unix time `now`, after `seen`.
#[must_use]
pub fn verify(
    bytes: &[u8],
    sig: &str,
    pinned_key_b64: &str,
    now: u64,
    seen: Option<&Seen>,
) -> CatalogReport {
    let pinned = match public_key_from_b64(pinned_key_b64) {
        Ok(k) => RegistryKey(k),
        Err(d) => {
            return CatalogReport::failed(
                d.with_hint("Pin the `key` from the registry's registry.toml."),
            );
        }
    };
    match verify_catalog(&pinned, bytes, sig, now, seen) {
        Ok(v) => {
            let expired = v.installable().err().map(ErrorReport::from);
            report(v, expired)
        }
        Err(d) => CatalogReport::failed(d),
    }
}

fn report(v: VerifiedCatalog, expired: Option<ErrorReport>) -> CatalogReport {
    CatalogReport {
        ok: true,
        installable: expired.is_none(),
        registry_id: Some(v.registry.to_string()),
        name: Some(v.catalog.registry.name.to_string()),
        profile: Some(v.catalog.registry.profile),
        serial: Some(v.catalog.serial),
        issued_at: Some(v.catalog.issued_at),
        expires: Some(v.catalog.expires),
        expired: v.freshness == Freshness::Expired,
        bots: v.catalog.bots.len(),
        sha3: Some(v.sha3.to_string()),
        seen: Some(SeenInput {
            serial: v.seen.serial,
            sha3: v.seen.sha3,
        }),
        errors: expired.into_iter().collect(),
    }
}
