//! Turning file contents into a typed [`RepoState`].

use std::collections::BTreeMap;

use super::collide::collisions;
use super::paths::{PathKind, bot_file_allowed, check_not_lfs, check_path, classify, size_cap};
use super::releases::releases;
use super::{BotDir, Loaded, RepoState};
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{AdvisoryId, AppId, Handle, Slug, read};

/// Parses every file; see [`RepoState::from_files`].
pub(super) fn parse(files: BTreeMap<String, Vec<u8>>) -> Loaded {
    let mut out = Loaded {
        diagnostics: collisions(files.keys().map(String::as_str)),
        ..Loaded::default()
    };
    for (path, bytes) in files {
        match admit(&path, &bytes).and_then(|()| file(&mut out.state, &path, &bytes)) {
            Ok(()) => {
                out.state.files.insert(path, bytes);
            }
            Err(d) => {
                out.state.broken.insert(path.clone());
                out.state.unparsed.insert(path, bytes);
                out.diagnostics.push(d);
            }
        }
    }
    out
}

/// Path, size and LFS rules that hold before a file is parsed.
fn admit(path: &str, bytes: &[u8]) -> Result<(), Diagnostic> {
    if crate::keys::looks_like_secret(bytes) {
        return Err(Diagnostic::error(
            ErrorCode::KeyFile,
            "this file holds a Zaun secret key, so anyone who can see the change can copy it",
        )
        .in_file(path)
        .with_hint("Treat the key as leaked: remove the file, revoke the key (see SECURITY.md), and make a new one with `zbot keygen`."));
    }
    check_path(path)?;
    let (cap, code) = size_cap(path);
    if bytes.len() > cap {
        let msg = format!("the file is over {cap} bytes");
        return Err(Diagnostic::error(code, msg).in_file(path));
    }
    check_not_lfs(path, bytes)
}

fn stray(path: &str, why: &str) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::Path,
        format!("{path} is not a file the registry layout allows: {why}"),
    )
    .in_file(path)
    .with_hint("Keep only the files the registry layout lists; remove or rename this one.")
}

/// A stem `name.toml` parsed as `T`.
fn stem<T: std::str::FromStr>(path: &str, name: &str) -> Result<String, Diagnostic> {
    name.strip_suffix(".toml")
        .filter(|s| s.parse::<T>().is_ok())
        .map(str::to_owned)
        .ok_or_else(|| stray(path, "the file name is not a valid name ending .toml"))
}

/// Reads one file into `state`.
fn file(state: &mut RepoState, path: &str, bytes: &[u8]) -> Result<(), Diagnostic> {
    match classify(path) {
        PathKind::Registry => state.registry = Some(read(path, bytes)?),
        PathKind::Publisher(name) => {
            let handle = stem::<Handle>(path, name)?;
            state.publishers.insert(handle, read(path, bytes)?);
        }
        PathKind::Advisory(name) => {
            let id = stem::<AdvisoryId>(path, name)?;
            let advisory: crate::spec::Advisory = read(path, bytes)?;
            if advisory.id.as_str() != id {
                let msg = format!("the advisory id {} is not the file name", advisory.id);
                return Err(Diagnostic::error(ErrorCode::Parse, msg).in_file(path));
            }
            state.advisories.insert(id, advisory);
        }
        PathKind::Collection(name) => {
            let slug = stem::<Slug>(path, name)?;
            state.collections.insert(slug, read(path, bytes)?);
        }
        PathKind::Bot { app_id, rel } => bot(state, path, app_id, rel, bytes)?,
        PathKind::Stray => return Err(stray(path, "it is not where its directory expects files")),
        PathKind::Other => {}
    }
    Ok(())
}

fn bot(
    state: &mut RepoState,
    path: &str,
    app_id: &str,
    rel: &str,
    bytes: &[u8],
) -> Result<(), Diagnostic> {
    let id = app_id.parse::<AppId>().map_err(|_| {
        Diagnostic::error(
            ErrorCode::Path,
            format!("bots/{app_id} is not named by a valid app id"),
        )
        .in_file(path)
        .with_hint("Name the directory exactly the bot's app id, like io.github.alice.ping.")
    })?;
    let dir = state
        .bots
        .entry(app_id.to_owned())
        .or_insert_with(|| BotDir {
            app_id: id,
            listing: None,
            releases: None,
            previews: BTreeMap::new(),
        });
    if !bot_file_allowed(rel) {
        return Err(stray(
            path,
            "use listing.toml, releases.toml, README.md, pictures and previews/*.json",
        ));
    }
    match rel {
        "listing.toml" => dir.listing = Some(read(path, bytes)?),
        "releases.toml" => dir.releases = Some(releases(path, bytes)?),
        _ if rel.ends_with(".json") => {
            let preview =
                read(path, bytes).map_err(|d| retag(d, ErrorCode::Parse, ErrorCode::Preview))?;
            dir.previews.insert(rel.to_owned(), preview);
        }
        _ => {}
    }
    Ok(())
}

fn retag(mut d: Diagnostic, from: ErrorCode, to: ErrorCode) -> Diagnostic {
    if d.code == from {
        d.code = to;
        d.hint = to.hint().to_owned();
    }
    d
}
