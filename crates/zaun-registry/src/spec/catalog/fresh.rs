//! Catalog freshness: lifetime, clock and serial checks every client applies after the
//! signature verified. Time is passed in, so callers choose their clock.

use super::Catalog;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::{CATALOG_LIFETIME_DAYS_MAX, CLOCK_SKEW_SECS, DAY_SECS};
use crate::spec::value::Sha3Hex;

/// What a client stored for one registry id: the highest serial it accepted, and the
/// `SHA3-256` of that catalog's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The serial.
    pub serial: u64,
    /// `SHA3-256` of the catalog bytes accepted with it.
    pub sha3: Sha3Hex,
}

/// A catalog that passed the freshness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Not expired: installs and updates may use it.
    Current,
    /// Expired (`E-CATALOG-EXPIRED`): installs and updates are refused unless an operator
    /// overrides; advisories, yanks and revoked keys from it still apply.
    Expired,
}

impl Catalog {
    /// Checks lifetime, clock and serial, in that order. `sha3` is the `SHA3-256` of the
    /// catalog's bytes, `now` the client's Unix time in seconds, `seen` what the client stored
    /// for this registry id. On success the caller stores `(serial, sha3)` when the serial
    /// is higher than `seen`'s.
    ///
    /// # Errors
    /// `E-CATALOG-LIFETIME`, `E-CATALOG-FUTURE` or `E-CATALOG-SERIAL`.
    pub fn freshness(
        &self,
        sha3: &Sha3Hex,
        now: u64,
        seen: Option<&Seen>,
    ) -> Result<Freshness, Diagnostic> {
        let lifetime = self.expires.saturating_sub(self.issued_at);
        if lifetime == 0 || lifetime > CATALOG_LIFETIME_DAYS_MAX * DAY_SECS {
            return Err(Diagnostic::error(
                ErrorCode::CatalogLifetime,
                format!("the catalog is valid for {lifetime} seconds"),
            ));
        }
        let horizon = now.saturating_add(CLOCK_SKEW_SECS);
        if self.issued_at > horizon || self.serial > horizon {
            return Err(Diagnostic::error(
                ErrorCode::CatalogFuture,
                "the catalog's issued_at or serial is more than a day in the future",
            ));
        }
        if let Some(seen) = seen {
            let replay =
                self.serial < seen.serial || (self.serial == seen.serial && *sha3 != seen.sha3);
            if replay {
                return Err(Diagnostic::error(
                    ErrorCode::CatalogSerial,
                    format!(
                        "serial {} after serial {} was accepted",
                        self.serial, seen.serial
                    ),
                ));
            }
        }
        Ok(if now >= self.expires {
            Freshness::Expired
        } else {
            Freshness::Current
        })
    }
}
