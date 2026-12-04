//! `zreg`: the operator CLI for Zaun bot registries. It makes registry keys, scaffolds a
//! registry, validates a whole tree or one pull request, writes the review comment, stages
//! the packages to re-host, builds, signs and verifies the catalog, and aggregates verified
//! catalogs into the marketplace's data.
//!
//! Exit status: 0 when everything passed, 1 when a check refused (one or more error
//! findings), 2 for a usage or input/output error. Findings print as
//! `error[E-CODE] <file>: <message>` with a `hint:` line; `--format json` prints one JSON
//! object instead. Secret key material is never printed.

mod aggregate;
mod build;
mod clock;
mod fail;
mod first;
mod github;
mod init;
mod input;
mod keyarg;
mod keygen;
mod official;
mod offline;
mod previous;
mod publish;
mod report;
mod review;
mod sign;
mod stage;
mod tree;
mod validate;
mod verify;

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

use crate::fail::Fail;
use crate::report::Outcome;

/// Operator tools for Zaun bot registries.
#[derive(Debug, Parser)]
#[command(name = "zreg", version, about, max_term_width = 100)]
struct Cli {
    /// Output format.
    #[arg(long, global = true, value_enum, default_value_t = Format::Text)]
    format: Format,
    #[command(subcommand)]
    command: Command,
}

/// How results are printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Findings for people, coloured on a terminal.
    Text,
    /// One JSON object on standard output.
    Json,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Make a registry signing key: writes <out> (mode 0600) and <out>.pub.
    Keygen(keygen::Args),
    /// Scaffold a new registry repository.
    Init(init::Args),
    /// Check a whole registry tree, or one pull request with --pr.
    Validate(validate::Args),
    /// Print the review comment and labels for a pull request report.
    Review(review::Args),
    /// Fetch and verify every release the last catalog does not hold, for re-hosting.
    Stage(stage::Args),
    /// Build catalog.json, the history files and the published media.
    Build(build::Args),
    /// Sign catalog.json with the registry key.
    Sign(sign::Args),
    /// Verify a catalog and its signature with a pinned registry key.
    Verify(verify::Args),
    /// Verify registry catalogs and their files, and write the marketplace's data.
    Aggregate(aggregate::Args),
}

fn run(command: Command) -> Result<Outcome, Fail> {
    match command {
        Command::Keygen(a) => keygen::run(&a),
        Command::Init(a) => init::run(&a),
        Command::Validate(a) => validate::run(&a),
        Command::Review(a) => review::run(&a),
        Command::Stage(a) => stage::run(&a),
        Command::Build(a) => build::run(&a),
        Command::Sign(a) => sign::run(&a),
        Command::Verify(a) => verify::run(&a),
        Command::Aggregate(a) => aggregate::run(&a),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let code = match run(cli.command) {
        Ok(outcome) => outcome.print(cli.format),
        Err(fail) => fail.print(cli.format),
    };
    ExitCode::from(code)
}
