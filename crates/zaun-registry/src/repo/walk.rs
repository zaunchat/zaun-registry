//! Walking a checkout on disk. Nothing is followed: a link is reported, never read.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::Path;

use super::paths::{check_path, size_cap};
use crate::error::{Diagnostic, ErrorCode};

/// Most files read from one checkout.
pub(crate) const FILES_MAX: usize = 200_000;

/// What a walk found.
#[derive(Debug, Default)]
pub(crate) struct Tree {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) broken: BTreeSet<String>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl Tree {
    fn refuse(&mut self, path: &str, code: ErrorCode, message: String) {
        self.broken.insert(path.to_owned());
        self.diagnostics
            .push(Diagnostic::error(code, message).in_file(path));
    }
}

/// Reads every regular file under `root` (sorted), skipping `.git` at the root.
pub(crate) fn walk(root: &Path) -> Tree {
    let mut tree = Tree::default();
    if let Err(e) = fs::read_dir(root) {
        tree.diagnostics.push(Diagnostic::error(
            ErrorCode::Path,
            format!("cannot read the checkout at {}: {e}", root.display()),
        ));
        return tree;
    }
    visit(root, "", &mut tree);
    tree
}

fn visit(dir: &Path, prefix: &str, tree: &mut Tree) {
    let mut entries = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(Result::ok).collect::<Vec<_>>(),
        Err(e) => return tree.refuse(prefix, ErrorCode::Path, format!("cannot read: {e}")),
    };
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        if path == ".git" {
            continue;
        }
        if tree.files.len() + tree.broken.len() >= FILES_MAX {
            let msg = format!("the checkout has more than {FILES_MAX} files");
            return tree.refuse(&path, ErrorCode::Limit, msg);
        }
        if let Err(d) = check_path(&path) {
            tree.broken.insert(path);
            tree.diagnostics.push(d);
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            tree.refuse(
                &path,
                ErrorCode::Path,
                "cannot read its metadata".to_owned(),
            );
            continue;
        };
        let kind = meta.file_type();
        if kind.is_symlink() {
            let msg = "is a symbolic link; commit the file itself".to_owned();
            tree.refuse(&path, ErrorCode::Path, msg);
        } else if kind.is_dir() {
            if fs::symlink_metadata(entry.path().join(".git")).is_ok() {
                let msg = "is a Git submodule; commit plain files instead".to_owned();
                tree.refuse(&path, ErrorCode::Path, msg);
            } else {
                visit(&entry.path(), &format!("{path}/"), tree);
            }
        } else if !kind.is_file() {
            let msg = "is not a regular file".to_owned();
            tree.refuse(&path, ErrorCode::Path, msg);
        } else if path == ".gitmodules" {
            let msg = "declares Git submodules, which a registry refuses".to_owned();
            tree.refuse(&path, ErrorCode::Path, msg);
        } else {
            read_capped(&entry.path(), &path, tree);
        }
    }
}

/// Reads at most the cap for `path` plus one byte, so an oversized file is never held.
fn read_capped(file: &Path, path: &str, tree: &mut Tree) {
    let (cap, code) = size_cap(path);
    let mut bytes = Vec::new();
    let read = fs::File::open(file).and_then(|f| {
        f.take(u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1))
            .read_to_end(&mut bytes)
    });
    match read {
        Err(e) => tree.refuse(path, ErrorCode::Path, format!("cannot read: {e}")),
        Ok(n) if n > cap => tree.refuse(path, code, format!("the file is over {cap} bytes")),
        Ok(_) => {
            tree.files.insert(path.to_owned(), bytes);
        }
    }
}
