//! What `stage` and `build` check before they touch any package: the whole default branch
//! validates (with the official catalog for a community registry, so an expired one stops
//! publishing loudly), and the previous catalog, when given, verifies with the registry key.

use std::path::Path;

use zaun_registry::build::Published;
use zaun_registry::repo::RepoState;
use zaun_registry::validate::{RepoContext, check_repo, has_errors};
use zaun_registry::{Diagnostic, Severity};

use crate::fail::Fail;
use crate::official::{self, OfficialArgs};
use crate::previous;
use crate::{input, tree};

/// A default branch that may be published.
#[derive(Debug)]
pub struct Ready {
    /// The checkout.
    pub state: RepoState,
    /// The verified previous catalog, if given.
    pub previous: Option<Published>,
    /// Warnings found on the way.
    pub warnings: Vec<Diagnostic>,
}

/// Checks the checkout at `repo`. `Ok(Err(found))` when it may not be published.
pub fn prepare(
    repo: &Path,
    official_args: &OfficialArgs,
    previous_arg: Option<&str>,
    require_previous: bool,
    now: u64,
) -> Result<Result<Ready, Vec<Diagnostic>>, Fail> {
    let loaded = tree::load(repo)?;
    let mut found = loaded.diagnostics.clone();
    let net = input::network();
    let Some(registry) = &loaded.state.registry else {
        found.extend(check_repo(&loaded.state, &RepoContext::default()));
        return Ok(Err(found));
    };
    let (official, more) = official::load(registry, official_args, now, &net)?;
    found.extend(more);
    for d in check_repo(
        &loaded.state,
        &RepoContext {
            official: official.as_ref(),
        },
    ) {
        if !found.contains(&d) {
            found.push(d);
        }
    }
    official::explain_frozen(&mut found);
    let previous = match previous_arg {
        Some(text) => match previous::load(text, &registry.key, now, &net)? {
            Ok(p) => Some(p),
            Err(more) => {
                found.extend(more);
                None
            }
        },
        None if require_previous => {
            found.push(previous::required());
            None
        }
        None => None,
    };
    if has_errors(&found) {
        return Ok(Err(found));
    }
    let warnings = found
        .into_iter()
        .filter(|d| d.severity == Severity::Warning)
        .collect();
    Ok(Ok(Ready {
        state: loaded.state,
        previous,
        warnings,
    }))
}

/// Creates `dir`, refusing one that exists and is not empty (outputs never mix runs).
pub fn fresh_dir(dir: &Path) -> Result<(), Fail> {
    if dir.exists() {
        let mut entries = std::fs::read_dir(dir).map_err(|e| Fail::io(dir.display(), e))?;
        if entries.next().is_some() {
            return Err(Fail::usage(format!(
                "{} is not empty; pass a new or empty directory",
                dir.display()
            )));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| Fail::io(dir.display(), e))
}

/// Writes `bytes` to `dir/rel`, where `rel` is a plain relative `/` path.
pub fn write_under(dir: &Path, rel: &str, bytes: &[u8]) -> Result<(), Fail> {
    if rel.starts_with('/')
        || rel
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err(Fail::usage(format!(
            "refusing to write the unsafe path {rel:?}"
        )));
    }
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Fail::io(parent.display(), e))?;
    }
    std::fs::write(&path, bytes).map_err(|e| Fail::io(path.display(), e))
}
