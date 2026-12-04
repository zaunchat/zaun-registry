//! Loading a registry checkout, with the placeholder keys `zreg init` writes turned into
//! one clear finding each instead of a parse error.

use std::path::Path;

use zaun_registry::repo::{Loaded, RepoState};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;

/// The value `zreg init` writes for the registry key when none is given.
pub const REGISTRY_PLACEHOLDER: &str = "REPLACE-WITH-REGISTRY-PUBLIC-KEY";
/// The value `zreg init` writes for the official key of a community registry.
pub const OFFICIAL_PLACEHOLDER: &str = "REPLACE-WITH-OFFICIAL-REGISTRY-PUBLIC-KEY";

/// Reads the checkout at `dir`. A missing directory is a [`Fail`].
pub fn load(dir: &Path) -> Result<Loaded, Fail> {
    if !dir.is_dir() {
        return Err(Fail::usage(format!("{} is not a directory", dir.display())));
    }
    let mut loaded = RepoState::load(dir);
    placeholders(&mut loaded);
    owner_placeholder(&mut loaded);
    Ok(loaded)
}

/// Warns while the files `zreg init` wrote still name the placeholder GitHub owner.
fn owner_placeholder(loaded: &mut Loaded) {
    let placeholder = format!("@{}/", crate::init::OWNER_PLACEHOLDER);
    let file = ".github/CODEOWNERS";
    let still = loaded
        .state
        .bytes(file)
        .is_some_and(|b| String::from_utf8_lossy(b).contains(&placeholder));
    if still {
        loaded.diagnostics.push(
            Diagnostic::warning(
                ErrorCode::Parse,
                "CODEOWNERS still names the placeholder owner `zreg init` wrote, so no team must approve changes",
            )
            .in_file(file)
            .with_hint("Replace OWNER with the registry's GitHub organisation in CODEOWNERS, SECURITY.md and .github/ISSUE_TEMPLATE/config.yml."),
        );
    }
}

/// The registry's name from `registry.toml`, even when the file does not parse (a
/// placeholder key), for summaries.
pub fn registry_name(state: &RepoState) -> Option<String> {
    if let Some(r) = &state.registry {
        return Some(r.name.to_string());
    }
    let text = String::from_utf8_lossy(state.bytes("registry.toml")?).into_owned();
    let value: toml::Table = text.parse().ok()?;
    value.get("name")?.as_str().map(str::to_owned)
}

/// Replaces the parse error of a `registry.toml` that still holds a placeholder key.
fn placeholders(loaded: &mut Loaded) {
    let Some(text) = loaded
        .state
        .bytes("registry.toml")
        .map(String::from_utf8_lossy)
    else {
        return;
    };
    let mut found = Vec::new();
    if text.contains(&format!("\"{REGISTRY_PLACEHOLDER}\"")) {
        found.push(
            Diagnostic::error(ErrorCode::KeyFile, "registry.toml still holds the placeholder key `zreg init` wrote")
                .with_hint("Run `zreg keygen <path outside this repository>`, then set `key` to the `key` value of the .pub file it writes."),
        );
    }
    if text.contains(&format!("\"{OFFICIAL_PLACEHOLDER}\"")) {
        found.push(
            Diagnostic::error(
                ErrorCode::KeyFile,
                "registry.toml still holds the placeholder official registry key `zreg init` wrote",
            )
            .with_hint(
                "Set `policy.official.key` to the official registry's published public key.",
            ),
        );
    }
    if found.is_empty() {
        return;
    }
    loaded
        .diagnostics
        .retain(|d| !(d.code == ErrorCode::Parse && d.file.as_deref() == Some("registry.toml")));
    loaded
        .diagnostics
        .extend(found.into_iter().map(|d| d.in_file("registry.toml")));
}
