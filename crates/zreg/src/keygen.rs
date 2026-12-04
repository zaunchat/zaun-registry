//! `zreg keygen <out>`: a new registry signing key. Writes `<out>` (mode 0600, never over an
//! existing file) and `<out>.pub`, and prints the registry id. The secret is never printed.

use std::path::{Path, PathBuf};

use clap::Args as ClapArgs;
use zaun_registry::keys::{KeyKind, PublicKeyFile, SecretKeyFile};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;
use crate::report::Outcome;

/// `zreg keygen`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Where to write the secret key file; the public key goes to <out>.pub. Keep it outside
    /// any Git repository.
    pub out: PathBuf,
}

/// Runs `zreg keygen`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let mut outcome = Outcome::new();
    let public_path = PublicKeyFile::path_for(&args.out);
    for path in [&args.out, &public_path] {
        if path.exists() {
            return Err(Fail::usage(format!(
                "{} already exists; zreg never replaces a key file",
                path.display()
            )));
        }
    }
    let (secret, public) =
        SecretKeyFile::generate(KeyKind::Registry).map_err(|d| Fail::usage(d.message))?;
    if let Err(d) = secret.write(&args.out) {
        outcome.extend([d]);
        return Ok(outcome);
    }
    if let Err(d) = public.write(&public_path) {
        outcome.extend([d]);
        return Ok(outcome);
    }
    if let Some(repo) = git_root(&args.out).filter(|_| !ignored(&args.out)) {
        let msg = format!(
            "{} is inside the Git work tree {}; never commit a secret key",
            args.out.display(),
            repo.display()
        );
        outcome.extend([Diagnostic::warning(ErrorCode::KeyFile, msg)
            .with_hint("Move the key outside the repository, or make sure .gitignore covers it.")]);
    }
    let id = secret.id().to_string();
    outcome.line(format!("registry id: {id}"));
    outcome.line(format!("public key:  {}", public_path.display()));
    outcome.line("Put the .pub file's `key` value in registry.toml. Back up the secret key: losing it means a new registry id.");
    outcome.line(format!(
        "In CI, store the whole secret key file in the {} secret.",
        KeyKind::Registry.env_var()
    ));
    outcome.field("registry_id", id);
    outcome.field("public_key_file", public_path.display().to_string());
    Ok(outcome)
}

/// Whether Git ignores `path` (`git check-ignore`); `false` when Git cannot tell.
fn ignored(path: &Path) -> bool {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let Some(name) = path.file_name() else {
        return false;
    };
    std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["check-ignore", "-q", "--"])
        .arg(name)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The nearest directory above `path` that holds `.git`, if any.
fn git_root(path: &Path) -> Option<PathBuf> {
    let abs = std::path::absolute(path).ok()?;
    abs.ancestors()
        .skip(1)
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}
