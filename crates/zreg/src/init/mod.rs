//! `zreg init <dir>`: a new registry: `registry.toml`, the `publishers/`, `bots/`,
//! `advisories/` and `collections/` directories, and the bot-repo templates
//! ([`templates::TEMPLATES`]). It never replaces an existing file.
//!
//! Without `--key`, `registry.toml` holds a clearly marked placeholder that `zreg validate`
//! refuses with a hint, so a registry cannot go live without its own key.

mod pages;
mod registry_toml;
pub mod templates;

use std::path::{Path, PathBuf};

use clap::{Args as ClapArgs, ValueEnum};
use zaun_registry::spec::Profile;

use crate::fail::Fail;
use crate::report::Outcome;
use templates::{TEMPLATES, Values, fill};

/// The GitHub owner written when none is given or found in `--url`.
pub const OWNER_PLACEHOLDER: &str = "OWNER";

/// The registry kinds `--profile` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ProfileArg {
    /// The Zaun project's own registry.
    Official,
    /// The Zaun project's reviewed community registry.
    Community,
    /// Anyone else's registry.
    Private,
}

impl ProfileArg {
    fn profile(self) -> Profile {
        match self {
            Self::Official => Profile::Official,
            Self::Community => Profile::Community,
            Self::Private => Profile::Private,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::Community => "community",
            Self::Private => "private",
        }
    }
}

/// `zreg init`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The new registry's directory (created when missing).
    pub dir: PathBuf,
    /// What kind of registry it is.
    #[arg(long, value_enum)]
    pub profile: ProfileArg,
    /// Its display name.
    #[arg(long)]
    pub name: String,
    /// The https base URL where catalog.json will be served.
    #[arg(long)]
    pub url: String,
    /// The registry's .pub file from `zreg keygen` (a placeholder is written without it).
    #[arg(long, value_name = "PUB")]
    pub key: Option<PathBuf>,
    /// The GitHub owner (user or organisation) of the registry repository, for its homepage.
    #[arg(long, value_name = "OWNER")]
    pub source_owner: Option<String>,
    /// Community profile: the official registry's key (.pub file or base64url).
    #[arg(long, value_name = "B64_OR_PUB")]
    pub official_key: Option<String>,
    /// Community profile: the official catalog's URL.
    #[arg(long, value_name = "URL", default_value = registry_toml::OFFICIAL_CATALOG)]
    pub official_url: String,
}

/// Runs `zreg init`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let (pages_owner, pages_repo) = pages::parts(&args.url);
    let dir_name = args.dir.file_name().and_then(|n| n.to_str());
    let repo = pages_repo
        .or_else(|| dir_name.map(str::to_owned))
        .ok_or_else(|| {
            Fail::usage(format!(
                "{} has no usable directory name",
                args.dir.display()
            ))
        })?;
    let owner = args.source_owner.clone().or(pages_owner);
    let made = registry_toml::text(args, &repo, owner.as_deref())?;
    let mut outcome = Outcome::new();
    if let Some(d) = made.problem {
        outcome.extend([d]);
        return Ok(outcome);
    }
    let target = args.dir.join("registry.toml");
    if target.exists() {
        return Err(Fail::usage(format!(
            "{} already exists; zreg init never replaces a file. To change a key or the official registry's key, edit `key` or `policy.official.key` in it",
            target.display()
        )));
    }
    std::fs::create_dir_all(&args.dir).map_err(|e| Fail::io(args.dir.display(), e))?;
    write_new(&target, &made.text)?;
    for dir in ["publishers", "bots", "advisories", "collections"] {
        let path = args.dir.join(dir);
        std::fs::create_dir_all(&path).map_err(|e| Fail::io(path.display(), e))?;
    }
    let values = Values {
        name: &args.name,
        profile: args.profile.as_str(),
        catalog_url: &made.catalog_url,
        owner: owner.as_deref().unwrap_or(OWNER_PLACEHOLDER),
        repo: &repo,
    };
    let mut written = vec!["registry.toml".to_owned()];
    for t in TEMPLATES
        .iter()
        .filter(|t| t.profile.is_none_or(|p| p == args.profile.profile()))
    {
        if t.path.starts_with('/') || t.path.split('/').any(|s| s == ".." || s.is_empty()) {
            return Err(Fail::usage(format!(
                "template path {} is not a plain relative path",
                t.path
            )));
        }
        write_new(&args.dir.join(t.path), &fill(t.contents, &values))?;
        written.push(t.path.to_owned());
    }
    outcome.line(format!(
        "Created the {} registry {} in {}.",
        args.profile.as_str(),
        args.name,
        args.dir.display()
    ));
    if owner.is_none() {
        outcome.line(format!(
            "CODEOWNERS, SECURITY.md and the issue links name the GitHub owner `{OWNER_PLACEHOLDER}`; replace it, or run init again with --source-owner."
        ));
    }
    if made.placeholders {
        outcome.line("registry.toml holds placeholder keys; `zreg validate` refuses it until you replace them.");
    }
    outcome.line("Next: add publishers and bots, then run `zreg validate`.");
    outcome.field("written", written);
    outcome.field("placeholders", made.placeholders);
    Ok(outcome)
}

/// Writes `text` to a new file, creating its directory; refuses an existing file.
fn write_new(path: &Path, text: &str) -> Result<(), Fail> {
    use std::io::Write as _;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Fail::io(parent.display(), e))?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| Fail::io(path.display(), e))
}
