//! The output directory. Everything is written to a staging directory next to it and moved
//! into place only when every source verified, so a refused run never leaves part of a new
//! output behind. An existing output is replaced only when `zreg aggregate` wrote it.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::fail::Fail;
use crate::publish::write_under;

/// The JSON field that marks an output directory as this command's.
const MARK: &str = "zreg aggregate";

/// A staging directory that becomes `out` on [`Stage::commit`], and is removed otherwise.
#[derive(Debug)]
pub struct Stage {
    /// Where files are written now.
    pub dir: PathBuf,
    out: PathBuf,
}

fn sibling(out: &Path, suffix: &str) -> Result<PathBuf, Fail> {
    let name = out
        .file_name()
        .ok_or_else(|| Fail::usage(format!("{}: name a directory for --out", out.display())))?;
    let parent = out.parent().unwrap_or(Path::new("."));
    Ok(parent.join(format!(".{}.{suffix}", name.to_string_lossy())))
}

/// Whether `out` may be replaced: it does not exist, is empty, or holds our manifest.
fn replaceable(out: &Path) -> Result<bool, Fail> {
    if !out.exists() {
        return Ok(true);
    }
    let mut entries = std::fs::read_dir(out).map_err(|e| Fail::io(out.display(), e))?;
    if entries.next().is_none() {
        return Ok(true);
    }
    let Ok(text) = std::fs::read_to_string(out.join("manifest.json")) else {
        return Ok(false);
    };
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    Ok(value["generatedBy"]
        .as_str()
        .is_some_and(|g| g.starts_with(MARK)))
}

/// `zreg aggregate <version>`.
pub fn generated_by() -> String {
    format!("{MARK} {}", env!("CARGO_PKG_VERSION"))
}

impl Stage {
    /// A fresh staging directory for `out`.
    ///
    /// # Errors
    /// A usage error when `out` holds files this command did not write.
    pub fn new(out: &Path) -> Result<Self, Fail> {
        if !replaceable(out)? {
            return Err(Fail::usage(format!(
                "{} holds files zreg aggregate did not write; pass a new or empty directory",
                out.display()
            )));
        }
        let dir = sibling(out, "zreg-staging")?;
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| Fail::io(dir.display(), e))?;
        }
        std::fs::create_dir_all(&dir).map_err(|e| Fail::io(dir.display(), e))?;
        Ok(Self {
            dir,
            out: out.to_path_buf(),
        })
    }

    /// Writes `value` as pretty JSON with a final newline to `rel`.
    ///
    /// # Errors
    /// When it cannot be serialized or written.
    pub fn json(&self, rel: &str, value: &impl Serialize) -> Result<(), Fail> {
        let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| Fail::io(rel, e))?;
        bytes.push(b'\n');
        write_under(&self.dir, rel, &bytes)
    }

    /// Moves the staging directory to `out`, replacing what was there.
    ///
    /// # Errors
    /// When a directory cannot be moved or removed.
    pub fn commit(self) -> Result<(), Fail> {
        let old = sibling(&self.out, "zreg-old")?;
        if old.exists() {
            std::fs::remove_dir_all(&old).map_err(|e| Fail::io(old.display(), e))?;
        }
        if self.out.exists() {
            std::fs::rename(&self.out, &old).map_err(|e| Fail::io(self.out.display(), e))?;
        }
        std::fs::rename(&self.dir, &self.out).map_err(|e| Fail::io(self.out.display(), e))?;
        if old.exists() {
            std::fs::remove_dir_all(&old).map_err(|e| Fail::io(old.display(), e))?;
        }
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.dir.exists() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}
