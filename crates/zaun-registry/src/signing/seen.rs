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

    /// Stores `seen` for `registry`, replacing what was there.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when the state cannot be written.
    fn put(&mut self, registry: &KeyId, seen: Seen) -> Result<(), Diagnostic>;

    /// Forgets `registry`. Only an explicit operator action calls this (for example after a
    /// registry rotated its key); a client never resets on its own.
    ///
    /// # Errors
    /// `E-CATALOG-SERIAL` when the state cannot be written.
    fn reset(&mut self, registry: &KeyId) -> Result<(), Diagnostic>;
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
        self.0.insert(*registry, seen);
        Ok(())
    }

    fn reset(&mut self, registry: &KeyId) -> Result<(), Diagnostic> {
        self.0.remove(registry);
        Ok(())
    }
}
