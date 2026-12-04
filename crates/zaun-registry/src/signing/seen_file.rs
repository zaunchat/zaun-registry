//! [`FileSeenStore`]: serial state in one JSON file, for hosts and CLIs.
//!
//! ```json
//! {"spec": 1, "registries": {"<registry id>": {"serial": 1796300000, "sha3": "<hex>"}}}
//! ```

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::atomic::write_atomic;
use super::seen::SeenStore;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{KeyId, Seen, Sha3Hex};

/// The largest state file read, bytes.
const STATE_BYTES_MAX: u64 = 1 << 20;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    spec: u32,
    registries: BTreeMap<String, Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    serial: u64,
    sha3: Sha3Hex,
}

/// Serial state kept in one JSON file. A missing file means nothing was seen; a file that
/// cannot be read or parsed is an error, never a reset. A change holds an exclusive lock on
/// `<path>.lock` while it reads, changes and writes the state, so two verifiers never lose
/// each other's serials, and a stored serial is never lowered. Writes go to a new temporary
/// file next to it, are synced, and are renamed over it. On Unix the state file and the
/// lock are created readable by their owner only (`0600`).
#[derive(Debug, Clone)]
pub struct FileSeenStore {
    path: PathBuf,
}

impl FileSeenStore {
    /// A store kept at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Where it is kept.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn fail(&self, what: impl std::fmt::Display) -> Diagnostic {
        Diagnostic::error(
            ErrorCode::CatalogSerial,
            format!("the stored catalog serials cannot be used: {what}"),
        )
        .in_file(self.path.display().to_string())
        .with_hint("Restore or repair the file; remove it only to reset every registry on purpose.")
    }

    fn load(&self) -> Result<State, Diagnostic> {
        let file = match std::fs::File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(State {
                    spec: 1,
                    ..State::default()
                });
            }
            Err(e) => return Err(self.fail(e)),
        };
        let mut bytes = Vec::new();
        file.take(STATE_BYTES_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| self.fail(e))?;
        if bytes.len() as u64 > STATE_BYTES_MAX {
            return Err(self.fail("the file is too large"));
        }
        let state: State = serde_json::from_slice(&bytes).map_err(|e| self.fail(e))?;
        if state.spec != 1 {
            return Err(self.fail(format!("spec {} is not supported", state.spec)));
        }
        Ok(state)
    }

    /// `<path>.lock`, opened read-only when it exists (a lock needs no write access), else
    /// created `0600` on Unix.
    fn lock_file(&self) -> std::io::Result<std::fs::File> {
        let mut lock = self.path.as_os_str().to_owned();
        lock.push(".lock");
        let lock = PathBuf::from(lock);
        match std::fs::File::open(&lock) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match super::atomic::create_private(&lock) {
                    // Another process created it meanwhile.
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        std::fs::File::open(&lock)
                    }
                    other => other,
                }
            }
            other => other,
        }
    }

    /// Runs `change` on the state under the lock, then saves it.
    fn update(
        &self,
        change: impl FnOnce(&mut State) -> Result<(), Diagnostic>,
    ) -> Result<(), Diagnostic> {
        let lock = self.lock_file().map_err(|e| self.fail(e))?;
        lock.lock().map_err(|e| self.fail(e))?;
        let mut state = self.load()?;
        change(&mut state)?;
        self.save(&state)
        // The lock is released when `lock` is dropped.
    }

    fn save(&self, state: &State) -> Result<(), Diagnostic> {
        let mut text = serde_json::to_vec_pretty(state).map_err(|e| self.fail(e))?;
        text.push(b'\n');
        write_atomic(&self.path, &text).map_err(|e| self.fail(e))
    }
}

impl SeenStore for FileSeenStore {
    fn get(&self, registry: &KeyId) -> Result<Option<Seen>, Diagnostic> {
        let state = self.load()?;
        Ok(state.registries.get(&registry.to_string()).map(|e| Seen {
            serial: e.serial,
            sha3: e.sha3.clone(),
        }))
    }

    fn put(&mut self, registry: &KeyId, seen: Seen) -> Result<(), Diagnostic> {
        self.update(|state| {
            let key = registry.to_string();
            // Another verifier may have stored a higher serial meanwhile: that is refused,
            // under the lock, never silently kept or overwritten.
            let stored = state.registries.get(&key).map(|e| Seen {
                serial: e.serial,
                sha3: e.sha3.clone(),
            });
            super::seen::refuse_older(stored.as_ref(), &seen)?;
            let entry = Entry {
                serial: seen.serial,
                sha3: seen.sha3,
            };
            state.registries.insert(key, entry);
            Ok(())
        })
    }

    fn reset(&mut self, registry: &KeyId) -> Result<(), Diagnostic> {
        self.update(|state| {
            state.registries.remove(&registry.to_string());
            Ok(())
        })
    }
}
