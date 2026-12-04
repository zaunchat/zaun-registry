//! Where a client keeps the highest catalog serial it accepted, per registry id.

use std::collections::HashMap;

use crate::error::Diagnostic;
use crate::spec::{KeyId, Seen};

/// Serial state per registry id. A store that cannot be read fails closed: it returns an
/// error, never "nothing seen", so a damaged store cannot reopen a rollback.
pub trait SeenStore {
    /// What was stored for `registry`, if anything.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when the state cannot be read.
    fn get(&self, registry: &KeyId) -> Result<Option<Seen>, Diagnostic>;

    /// Stores `seen` for `registry`, replacing a lower serial. It never lowers the stored
    /// serial and never replaces the hash stored for the same serial: either means another
    /// verifier accepted a newer catalog, or the registry signed two catalogs with one
    /// serial, and is refused.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when the state cannot be written, or `seen` would lower the
    /// serial or change the hash of the stored one.
    fn put(&mut self, registry: &KeyId, seen: Seen) -> Result<(), Diagnostic>;

    /// Forgets `registry`. Only an explicit operator action calls this (for example after a
    /// registry rotated its key); a client never resets on its own.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when the state cannot be written.
    fn reset(&mut self, registry: &KeyId) -> Result<(), Diagnostic>;
}

/// `Err` when `seen` would lower the stored serial, or give the stored serial another hash.
pub(super) fn refuse_older(stored: Option<&Seen>, seen: &Seen) -> Result<(), Diagnostic> {
    let Some(stored) = stored else { return Ok(()) };
    let why = if stored.serial > seen.serial {
        format!(
            "a catalog with the higher serial {} was recorded meanwhile; serial {} is older",
            stored.serial, seen.serial
        )
    } else if stored.serial == seen.serial && stored.sha3 != seen.sha3 {
        format!(
            "serial {} was already recorded for a different catalog: the registry signed two catalogs with one serial",
            seen.serial
        )
    } else {
        return Ok(());
    };
    Err(
        Diagnostic::error(crate::error::ErrorCode::CatalogSerial, why).with_hint(
            "Fetch the catalog again; report two catalogs with one serial to the registry's maintainers.",
        ),
    )
}

/// A [`SeenStore`] in memory, for tests and short-lived verifiers.
#[derive(Debug, Clone, Default)]
pub struct MemorySeenStore(HashMap<KeyId, Seen>);

impl MemorySeenStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SeenStore for MemorySeenStore {
    fn get(&self, registry: &KeyId) -> Result<Option<Seen>, Diagnostic> {
        Ok(self.0.get(registry).cloned())
    }

    fn put(&mut self, registry: &KeyId, seen: Seen) -> Result<(), Diagnostic> {
        refuse_older(self.0.get(registry), &seen)?;
        self.0.insert(*registry, seen);
        Ok(())
    }

    fn reset(&mut self, registry: &KeyId) -> Result<(), Diagnostic> {
        self.0.remove(registry);
        Ok(())
    }
}
