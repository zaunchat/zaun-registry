//! Reading and writing key files. A secret key file is created with mode 0600, never
//! overwrites anything, and is refused on read when group or others may access it.

use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::path::Path;

use zeroize::Zeroizing;

use super::key_error;
use crate::error::Diagnostic;

/// Who may read a new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// Only the owner (mode 0600).
    Owner,
    /// The default for new files (the umask decides).
    Default,
}

fn io_error(path: &Path, what: &str, e: &std::io::Error) -> Diagnostic {
    key_error(format!("cannot {what} the key file: {e}")).in_file(path.display().to_string())
}

#[cfg(unix)]
fn options(access: Access) -> OpenOptions {
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut o = OpenOptions::new();
    if access == Access::Owner {
        o.mode(0o600);
    }
    o
}

#[cfg(not(unix))]
fn options(_: Access) -> OpenOptions {
    OpenOptions::new()
}

/// Creates `path` with `contents`. An existing file is never replaced.
pub(super) fn write_new(path: &Path, contents: &[u8], access: Access) -> Result<(), Diagnostic> {
    let mut file = options(access)
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            let d = io_error(path, "create", &e);
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                d.with_hint("A key file is never overwritten; move the old one away first.")
            } else {
                d
            }
        })?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|e| {
            // A partial file would block the next attempt, which never overwrites.
            drop(file);
            let _ = std::fs::remove_file(path);
            io_error(path, "write", &e)
        })
}

/// Refuses a file that group or others may read or write.
#[cfg(unix)]
fn check_private(file: &File, path: &Path) -> Result<(), Diagnostic> {
    use std::os::unix::fs::PermissionsExt as _;
    let meta = file.metadata().map_err(|e| io_error(path, "inspect", &e))?;
    let mode = meta.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(key_error(format!(
            "the secret key file has mode {mode:03o}; group or others may access it"
        ))
        .in_file(path.display().to_string())
        .with_hint(format!("Run `chmod 600 {}`.", path.display())));
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_private(_: &File, _: &Path) -> Result<(), Diagnostic> {
    Ok(())
}

/// Reads at most `max` bytes of a regular file; a secret one must be private.
pub(super) fn read(
    path: &Path,
    max: usize,
    access: Access,
) -> Result<Zeroizing<Vec<u8>>, Diagnostic> {
    // A FIFO or device would block `open` itself, so the type is checked first; the open
    // file is checked again below, in case the path changed in between.
    let before = std::fs::metadata(path).map_err(|e| io_error(path, "inspect", &e))?;
    if !before.is_file() {
        return Err(
            key_error("the key path is not a regular file").in_file(path.display().to_string())
        );
    }
    let file = File::open(path).map_err(|e| io_error(path, "open", &e))?;
    let meta = file.metadata().map_err(|e| io_error(path, "inspect", &e))?;
    if !meta.is_file() {
        return Err(
            key_error("the key path is not a regular file").in_file(path.display().to_string())
        );
    }
    if access == Access::Owner {
        check_private(&file, path)?;
    }
    // Room for the whole file up front, so no reallocation leaves a copy behind.
    let mut bytes = Zeroizing::new(Vec::with_capacity(max.saturating_add(1)));
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|e| io_error(path, "read", &e))?;
    if bytes.len() > max {
        return Err(key_error(format!("the key file is over {max} bytes"))
            .in_file(path.display().to_string()));
    }
    Ok(bytes)
}
