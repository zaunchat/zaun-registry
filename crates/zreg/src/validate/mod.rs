//! `zreg validate`: the whole registry tree (the check the publish workflow runs, with
//! `--previous` so READMEs it already published do not block it), or with `--pr` one pull request from a base and a head checkout and
//! its event payload (the required check).

pub mod event;
mod full;
mod pr;
pub mod report;

use std::path::PathBuf;

use clap::Args as ClapArgs;

use crate::fail::Fail;
use crate::official::OfficialArgs;
use crate::report::Outcome;

/// `zreg validate`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The registry checkout (whole-tree check).
    #[arg(long, value_name = "DIR", default_value = ".", conflicts_with = "pr")]
    pub repo: PathBuf,
    /// Check one pull request instead of the whole tree.
    #[arg(long, requires_all = ["base", "head", "event"])]
    pub pr: bool,
    /// Whole tree: the last published catalog (a directory or base URL holding
    /// catalog.json, or catalog.json itself), verified with registry.toml's key. A README it
    /// lists unchanged gets warnings, not errors, so a newer zreg cannot block re-signing it.
    #[arg(long, value_name = "URL_OR_DIR", conflicts_with = "pr")]
    pub previous: Option<String>,
    /// --pr: the base branch checkout (the only source of who may change what).
    #[arg(long, value_name = "DIR", requires = "pr")]
    pub base: Option<PathBuf>,
    /// --pr: the pull request head checkout, read as data only.
    #[arg(long, value_name = "DIR", requires = "pr")]
    pub head: Option<PathBuf>,
    /// --pr: the pull_request_target event payload ($GITHUB_EVENT_PATH).
    #[arg(long, value_name = "FILE", requires = "pr")]
    pub event: Option<PathBuf>,
    /// --pr: `api` to ask GitHub with GITHUB_TOKEN, or a fixture JSON file with the answers.
    #[arg(long, value_name = "api|FILE", default_value = "api", requires = "pr")]
    pub github: String,
    /// --pr: catalogs (path or https URL, with <catalog>.sig next to it) whose bot names a
    /// new name must not look like; each must verify with this registry's or the official key.
    #[arg(long, value_name = "FILE", num_args = 1.., requires = "pr")]
    pub known: Vec<String>,
    /// --pr: where to write the JSON report `zreg review` reads.
    #[arg(long, value_name = "FILE", requires = "pr")]
    pub report_out: Option<PathBuf>,
    #[command(flatten)]
    pub official: OfficialArgs,
    /// Testing only: serve release URLs from this directory instead of the network.
    #[arg(long, value_name = "DIR", hide = true)]
    pub packages_from: Option<PathBuf>,
    /// Testing only: the time, Unix seconds.
    #[arg(long, value_name = "UNIX", hide = true)]
    pub now: Option<u64>,
}

/// Runs `zreg validate`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    if args.pr {
        pr::run(args)
    } else {
        full::run(args)
    }
}
