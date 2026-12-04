//! `zreg build`: `catalog.json`, `history/<app_id>.json` and the published media of a
//! validated default branch. Every release's package is read from the registry's own
//! re-hosted copy (`--asset-base`, fetched) or from a local directory of those copies
//! (`--packages`), and verified again. Without `--previous` it refuses, unless this is the
//! registry's very first build (`--first-build`), which nothing may have published before.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use zaun_registry::build::{BuildInput, DirSource, FetchSource, LeftOut, PackageSource, build};
use zaun_registry::spec::{HttpsUrl, RegistryConfig};

use crate::fail::Fail;
use crate::official::OfficialArgs;
use crate::previous::PreviousArgs;
use crate::publish::{fresh_dir, prepare, write_under};
use crate::report::Outcome;
use crate::{clock, input};

/// `zreg build`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The registry checkout (the default branch).
    #[arg(long, value_name = "DIR")]
    pub repo: PathBuf,
    /// Read each release from DIR/<app_id>-<version>.zbot (the re-hosted copies) instead of
    /// fetching it from --asset-base.
    #[arg(long, value_name = "DIR")]
    pub packages: Option<PathBuf>,
    /// The registry's release download base, like
    /// https://github.com/<owner>/<repo>/releases/download. The catalog's URLs point here.
    /// Default: from registry.toml's homepage when it is a GitHub repository.
    #[arg(long, value_name = "URL")]
    pub asset_base: Option<String>,
    #[command(flatten)]
    pub previous: PreviousArgs,
    /// This is the registry's first build: there is no previous catalog.
    #[arg(long, conflicts_with = "previous")]
    pub first_build: bool,
    /// Where to write the outputs (new or empty).
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// The time to build at, Unix seconds (default: now).
    #[arg(long, value_name = "UNIX")]
    pub now: Option<u64>,
    /// Testing only: where --first-build looks for a live catalog instead of the
    /// registry's catalog_url (a missing local file counts as none).
    #[arg(long, value_name = "FILE_OR_URL", hide = true)]
    pub live_catalog: Option<String>,
    #[command(flatten)]
    pub official: OfficialArgs,
}

/// `https://github.com/<o>/<r>/releases/download` from a GitHub homepage.
fn derived_base(registry: &RegistryConfig) -> Option<String> {
    let home = registry.homepage.as_ref()?;
    let rest = home
        .as_str()
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/');
    let (owner, repo) = rest.split_once('/')?;
    (!owner.is_empty() && !repo.is_empty() && !repo.contains('/'))
        .then(|| format!("https://github.com/{owner}/{repo}/releases/download"))
}

/// Runs `zreg build`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let mut outcome = Outcome::new();
    if !args.first_build && args.previous.previous.is_none() {
        return Err(Fail::usage(
            "pass --previous with the live catalog's URL or directory, so published releases are kept; only a registry's very first build uses --first-build",
        ));
    }
    let ready = match prepare(
        &args.repo,
        &args.official,
        args.previous.previous.as_deref(),
        false,
        now,
    )? {
        Ok(r) => r,
        Err(found) => {
            outcome.extend(found);
            outcome.line("Nothing was built: fix the errors above on the default branch first.");
            return Ok(outcome);
        }
    };
    outcome.extend(ready.warnings.iter().cloned());
    let Some(registry) = &ready.state.registry else {
        return Err(Fail::usage("the registry has no registry.toml"));
    };
    let net = input::network();
    if args.first_build
        && let Some(d) =
            crate::first::nothing_published(registry, args.live_catalog.as_deref(), &net)?
    {
        outcome.extend([d]);
        outcome.line("Nothing was built.");
        return Ok(outcome);
    }
    let base_text = args
        .asset_base
        .clone()
        .or_else(|| derived_base(registry))
        .ok_or_else(|| {
            Fail::usage("pass --asset-base: registry.toml has no GitHub homepage to derive it from")
        })?;
    let asset_base: HttpsUrl = base_text
        .parse()
        .map_err(|e: String| Fail::usage(format!("--asset-base: {e}")))?;
    let fetched;
    let local;
    let packages: &dyn PackageSource = match &args.packages {
        Some(dir) => {
            local = DirSource::new(dir, &registry.policy);
            &local
        }
        None => {
            fetched = FetchSource::new(&net, &registry.policy);
            &fetched
        }
    };
    let built = build(&BuildInput {
        repo: &ready.state,
        packages,
        asset_base: &asset_base,
        now,
        previous: ready.previous.as_ref(),
        fetch: Some(&net),
    });
    let out = match built {
        Ok(out) => out,
        Err(found) => {
            outcome.extend(found);
            outcome.line("Nothing was built.");
            return Ok(outcome);
        }
    };
    fresh_dir(&args.out)?;
    write_under(&args.out, "catalog.json", &out.catalog_json)?;
    for (path, bytes) in out.histories.iter().chain(out.files.iter()) {
        write_under(&args.out, path, bytes)?;
    }
    let c = &out.catalog;
    outcome.extend(out.diagnostics.iter().cloned());
    outcome.line(format!(
        "catalog.json: serial {}, {}, issued {}, expires {}; written to {}",
        c.serial,
        crate::report::count(c.bots.len(), "bot", "bots"),
        c.issued_at,
        c.expires,
        args.out.display()
    ));
    if !outcome.ok() {
        outcome.line("Some releases were left out (errors above); do not sign this catalog until they are fixed.");
    } else if !out.left_out.is_empty() {
        outcome.line("Some releases that were never published were left out (warnings above); they are tried again on the next build.");
    }
    outcome.field(
        "left_out",
        out.left_out.iter().map(LeftOut::tag).collect::<Vec<_>>(),
    );
    outcome.field("serial", c.serial);
    outcome.field("bots", c.bots.len());
    outcome.field("expires", c.expires);
    Ok(outcome)
}
