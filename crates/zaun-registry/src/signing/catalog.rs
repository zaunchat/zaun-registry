//! The pure steps of client verification of a catalog (spec section 16), and the same with
//! serial state kept in a [`SeenStore`].

use zaun_community_protocol::crypto::{self, content_hash};

use super::seen::SeenStore;
use super::sig::{decode_signature, signature_error, too_large};
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::CATALOG_BYTES_MAX;
use crate::spec::{CATALOG_CONTEXT, Catalog, Freshness, KeyId, RegistryKey, Seen, Sha3Hex, read};

/// A catalog that passed every check up to its expiry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCatalog {
    /// The parsed catalog.
    pub catalog: Catalog,
    /// The registry id: the pinned key's id, equal to `catalog.registry.id`.
    pub registry: KeyId,
    /// `SHA3-256` of the catalog bytes.
    pub sha3: Sha3Hex,
    /// Whether it has expired. An expired catalog is refused for installs and updates.
    pub freshness: Freshness,
    /// What a client stores for this registry id when `serial` is higher than before.
    pub seen: Seen,
}

impl VerifiedCatalog {
    /// `Ok` when installs and updates may use this catalog: it has not expired.
    ///
    /// # Errors
    /// `E-CATALOG-EXPIRED`, saying how long ago it expired.
    pub fn installable(&self) -> Result<(), Diagnostic> {
        match self.freshness {
            Freshness::Current => Ok(()),
            Freshness::Expired => Err(Diagnostic::error(
                ErrorCode::CatalogExpired,
                format!(
                    "the catalog expired at {}; installs and updates from it are refused",
                    self.catalog.expires
                ),
            )
            .in_file("catalog.json")),
        }
    }
}

/// Verifies `catalog.json` as a client must, in order: size, signature under the pinned key
/// over the exact bytes, format, registry id, lifetime, clock and serial. `now` is the
/// client's Unix time in seconds and `seen` what it stored for this registry id. Expiry is
/// reported in [`VerifiedCatalog::freshness`], not refused, because advisories, yanks and
/// revoked keys from an expired catalog still apply.
///
/// # Errors
/// The first failed step: `E-LIMIT`, `E-CATALOG-SIGNATURE`, `E-CATALOG-SPEC`, `E-PARSE`,
/// `E-CATALOG-INVALID`, `E-CATALOG-REGISTRY`, `E-CATALOG-LIFETIME`, `E-CATALOG-FUTURE` or
/// `E-CATALOG-SERIAL`.
pub fn verify_catalog(
    pinned: &RegistryKey,
    bytes: &[u8],
    signature: &str,
    now: u64,
    seen: Option<&Seen>,
) -> Result<VerifiedCatalog, Diagnostic> {
    let registry = pinned.id();
    if bytes.len() > CATALOG_BYTES_MAX {
        return Err(too_large(bytes.len()));
    }
    let sig = decode_signature(signature)?;
    crypto::verify(&pinned.0, &sig, CATALOG_CONTEXT, bytes, 1).map_err(|_| {
        signature_error(format!(
            "the catalog signature does not verify under the pinned key {registry}"
        ))
    })?;
    let catalog = read::<Catalog>("catalog.json", bytes)?;
    if catalog.registry.id != registry {
        return Err(Diagnostic::error(
            ErrorCode::CatalogRegistry,
            format!(
                "the catalog names registry {}, but the pinned key is {registry}",
                catalog.registry.id
            ),
        )
        .in_file("catalog.json"));
    }
    let sha3 = Sha3Hex::from_bytes(&content_hash(bytes));
    let freshness = catalog
        .freshness(&sha3, now, seen)
        .map_err(|d| d.in_file("catalog.json"))?;
    let seen = Seen {
        serial: catalog.serial,
        sha3: sha3.clone(),
    };
    Ok(VerifiedCatalog {
        catalog,
        registry,
        sha3,
        freshness,
        seen,
    })
}

/// [`verify_catalog`] with the serial state in `store`: reads what was seen for the pinned
/// registry id, verifies, and stores the new `(serial, sha3)` when the serial is higher (or
/// nothing was stored). Nothing is stored when verification fails. An expired catalog's
/// serial is stored too, since every check before expiry passed.
///
/// # Errors
/// As [`verify_catalog`], or the store's error.
pub fn verify_catalog_and_record(
    store: &mut dyn SeenStore,
    pinned: &RegistryKey,
    bytes: &[u8],
    signature: &str,
    now: u64,
) -> Result<VerifiedCatalog, Diagnostic> {
    let registry = pinned.id();
    let before = store.get(&registry)?;
    let verified = verify_catalog(pinned, bytes, signature, now, before.as_ref())?;
    if before.is_none_or(|b| verified.seen.serial > b.serial) {
        store.put(&registry, verified.seen.clone())?;
    }
    Ok(verified)
}
