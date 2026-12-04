//! `zreg stage`: fetches and fully verifies the publisher's file of every release row the
//! previous catalog does not hold, writes it as `<out>/<app_id>-<version>.zbot`, and writes
//! `<out>/plan.json`: what the release job must re-host, as tag and asset. A release that
//! fails is left out with a warning; the rest are still staged.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde::Serialize;
use zaun_registry::build::{LeftOut, stage};
use zaun_registry::spec::Channel;

use crate::fail::Fail;
use crate::official::OfficialArgs;
use crate::previous::PreviousArgs;
use crate::publish::{fresh_dir, prepare, write_under};
use crate::report::Outcome;
use crate::{clock, offline};

/// `zreg stage`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The registry checkout (the default branch).
    #[arg(long, value_name = "DIR")]
    pub repo: PathBuf,
    #[command(flatten)]
    pub previous: PreviousArgs,
    /// Where to write the packages and plan.json (new or empty).
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    #[command(flatten)]
    pub official: OfficialArgs,
    /// Testing only: serve release URLs from this directory instead of the network.
    #[arg(long, value_name = "DIR", hide = true)]
    pub packages_from: Option<PathBuf>,
    /// Testing only: the time, Unix seconds.
    #[arg(long, value_name = "UNIX", hide = true)]
    pub now: Option<u64>,
}

/// `plan.json`.
#[derive(Debug, Serialize)]
pub struct Plan {
    /// Format version, 1.
    pub plan: u32,
    /// The registry id.
    pub registry_id: String,
    /// One entry per release to re-host, in app id and row order.
    pub releases: Vec<PlanRelease>,
}

/// One release to re-host.
#[derive(Debug, Serialize)]
pub struct PlanRelease {
    /// The bot.
    pub app_id: String,
    /// The version.
    pub version: String,
    /// `stable` or `prerelease`.
    pub channel: String,
    /// The registry's release tag, `<app_id>@<version>`.
    pub tag: String,
    /// The asset name, `<app_id>-<version>.zbot`; the file of that name in the output
    /// directory holds the verified bytes.
    pub asset: String,
    /// The publisher's URL it was fetched from.
    pub source_url: String,
    /// `SHA3-256` of the file.
    pub sha3: String,
    /// `SHA3-256` of the signed header.
    pub header_hash: String,
    /// Bytes.
    pub size: u64,
    /// The signing key id.
    pub key: String,
    /// Whether the row is already yanked.
    pub yanked: bool,
}

/// Runs `zreg stage`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let mut outcome = Outcome::new();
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
            outcome.line("Nothing was staged: the default branch may not be published.");
            return Ok(outcome);
        }
    };
    outcome.extend(ready.warnings.iter().cloned());
    let fetch = offline::fetcher(args.packages_from.as_deref(), &ready.state)?;
    let done = stage(&ready.state, ready.previous.as_ref(), &*fetch);
    // A release that fails is left out with a warning; the others are still staged, so one
    // publisher's broken upload does not hold up everyone else's releases or the re-sign.
    let (staged, left_out) = (done.staged, done.left_out);
    outcome.extend(done.diagnostics);
    fresh_dir(&args.out)?;
    let mut releases = Vec::new();
    for s in &staged {
        write_under(&args.out, &s.asset(), &s.bytes)?;
        releases.push(PlanRelease {
            app_id: s.app_id.to_string(),
            version: s.row.version.to_string(),
            channel: match s.row.channel {
                Channel::Stable => "stable",
                Channel::Prerelease => "prerelease",
            }
            .to_owned(),
            tag: s.tag(),
            asset: s.asset(),
            source_url: s.row.url.to_string(),
            sha3: s.package.sha3.to_string(),
            header_hash: s.package.header_hash.to_string(),
            size: s.package.size,
            key: s.package.key.to_string(),
            yanked: s.row.yanked.is_some(),
        });
        outcome.line(format!("staged {} ({} bytes)", s.tag(), s.package.size));
    }
    if !left_out.is_empty() {
        outcome.line("Releases with warnings above were left out of the plan; they are tried again on the next run.");
    }
    outcome.field(
        "left_out",
        left_out.iter().map(LeftOut::tag).collect::<Vec<_>>(),
    );
    let registry_id = ready
        .state
        .registry
        .as_ref()
        .map(|r| r.id().to_string())
        .unwrap_or_default();
    let plan = Plan {
        plan: 1,
        registry_id,
        releases,
    };
    let json = serde_json::to_vec_pretty(&plan).map_err(|e| Fail::io("plan.json", e))?;
    write_under(&args.out, "plan.json", &json)?;
    outcome.line(format!(
        "{} to re-host; plan in {}",
        crate::report::count(plan.releases.len(), "release", "releases"),
        args.out.join("plan.json").display()
    ));
    outcome.field("plan", serde_json::to_value(&plan).unwrap_or_default());
    Ok(outcome)
}
