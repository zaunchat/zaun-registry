//! `zreg aggregate`: the marketplace's data. Each `--source` catalog is verified under its
//! pinned key as a client verifies it (signature, format, registry id, lifetime, clock,
//! expiry and, with `--seen`, serial), then every history file of a shown bot through
//! `verify_history`, and every listing file by size and `SHA3-256` before it is copied. The
//! output is plain JSON the static site reads at build time; the site trusts nothing else.
//!
//! A source is official (or community) only when the operator labelled it so with `--kind`
//! and its catalog's profile agrees; anything else is a third-party registry. Any refused
//! source refuses the run: nothing is written and the exit status is 1.

mod derive;
mod detail;
mod files;
mod lists;
mod load;
mod merge;
mod model;
mod row;
mod slugs;
mod sources;
mod stage;
mod strip;
mod trust;
mod write;

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use zaun_registry::Diagnostic;
use zaun_registry::signing::FileSeenStore;

use self::load::Loaded;
use self::model::{DATA_SPEC, DataManifest, RegistryRef};
use self::stage::{Stage, generated_by};
use crate::fail::Fail;
use crate::report::Outcome;
use crate::{clock, input};

/// `zreg aggregate`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// A registry to include: NAME=CATALOG#KEY, where CATALOG is catalog.json (a path or an
    /// https URL; its .sig, history/ and bots/ sit next to it) and KEY the pinned registry
    /// key (a .pub file or base64url). Repeat for each registry.
    #[arg(long = "source", value_name = "NAME=CATALOG#KEY")]
    pub sources: Vec<String>,
    /// What a source is: NAME=official, NAME=community or NAME=third_party (the default).
    /// Official and Community also need the catalog's own profile to agree.
    #[arg(long = "kind", value_name = "NAME=KIND")]
    pub kinds: Vec<String>,
    /// The output directory. It is replaced only if zreg aggregate wrote it.
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// The time to check expiry against, Unix seconds (default: now).
    #[arg(long, value_name = "UNIX")]
    pub now: Option<u64>,
    /// A file that keeps the highest serial seen per registry; a lower one is refused.
    #[arg(long, value_name = "FILE")]
    pub seen: Option<PathBuf>,
    /// Development only: show an expired catalog instead of refusing it, with a warning.
    #[arg(long)]
    pub allow_expired: bool,
}

/// A source the site shows bots from.
#[derive(Debug)]
pub struct Shown<'a> {
    /// Its position in `--source` order.
    pub index: usize,
    /// The verified source.
    pub src: &'a Loaded,
    /// How rows name it.
    pub registry: RegistryRef,
    /// The app ids it shows.
    pub kept: BTreeSet<String>,
}

/// Runs `zreg aggregate`.
///
/// # Errors
/// A usage error, or a file that cannot be read or written.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let specs = sources::parse(&args.sources, &args.kinds)?;
    let net = input::network();
    let mut store = args.seen.as_ref().map(FileSeenStore::new);
    let mut found: Vec<Diagnostic> = Vec::new();
    let mut loaded = Vec::new();
    for spec in specs {
        let one = load::load(
            spec,
            now,
            store.as_mut(),
            args.allow_expired,
            &net,
            &mut found,
        )?;
        loaded.extend(one);
    }
    let mut outcome = Outcome::new();
    if found
        .iter()
        .any(|d| d.severity == zaun_registry::Severity::Error)
    {
        return Ok(write::refused(outcome, found));
    }
    let kept = merge::choose(&loaded, &mut found);
    let mut shown: Vec<Shown<'_>> = loaded
        .iter()
        .zip(kept)
        .enumerate()
        .map(|(index, (src, kept))| Shown {
            index,
            registry: RegistryRef {
                source: src.arg.name.clone(),
                name: src.verified.catalog.registry.name.to_string(),
                id: src.verified.registry,
                origin: src.origin,
            },
            src,
            kept,
        })
        .collect();
    shown.sort_by_key(|s| (merge::rank(s.src.origin), s.index));
    let stage = Stage::new(&args.out)?;
    let (rows, errors) = write::bots(&shown, &stage, &net)?;
    if !errors.is_empty() {
        found.extend(errors);
        return Ok(write::refused(outcome, found));
    }
    write::lists(&shown, &rows, &stage)?;
    let manifest = DataManifest {
        spec: DATA_SPEC,
        generated_by: generated_by(),
        generated_at: now,
        sources: write::serials(&shown),
        warnings: found.clone(),
    };
    stage.json("manifest.json", &manifest)?;
    stage.commit()?;
    outcome.extend(found);
    outcome.line(format!(
        "{}: {} from {}",
        args.out.display(),
        crate::report::count(rows.len(), "bot", "bots"),
        crate::report::count(shown.len(), "registry", "registries")
    ));
    outcome.field("bots", rows.len());
    outcome.field("registries", shown.len());
    Ok(outcome)
}
