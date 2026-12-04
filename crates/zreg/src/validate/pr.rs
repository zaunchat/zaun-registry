//! `validate --pr`: one pull request. Who may change what comes from the base checkout and
//! the event payload; the head is read as data. Network facts come from GitHub (or a
//! fixture), and every new release's package is fetched and verified.

use std::path::Path;

use zaun_registry::spec::Catalog;
use zaun_registry::validate::{PrEvent, PrInput, validate_pr};
use zaun_registry::{Diagnostic, Severity};

use super::Args;
use super::event::{self, Facts};
use super::report::{Author, Report, VERSION};
use crate::fail::Fail;
use crate::report::Outcome;
use crate::{clock, github, input, official, offline, tree};

fn dir<'a>(given: Option<&'a std::path::PathBuf>, flag: &str) -> Result<&'a Path, Fail> {
    given
        .map(|p| p.as_path())
        .ok_or_else(|| Fail::usage(format!("--pr needs {flag}")))
}

/// Runs `zreg validate --pr`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let base = tree::load(dir(args.base.as_ref(), "--base")?)?;
    let head = tree::load(dir(args.head.as_ref(), "--head")?)?;
    let facts = event::read(dir(args.event.as_ref(), "--event")?)?;
    let gh = github::open(&args.github, &facts)?;
    let mut extra: Vec<Diagnostic> = Vec::new();
    let labels = gh.labels().unwrap_or_else(|d| {
        extra.push(d.with_hint("Retry once GitHub answers; validation never passes without it."));
        facts
            .label_names
            .iter()
            .map(|n| zaun_registry::validate::Label {
                name: n.clone(),
                actor: None,
                applied_at: None,
            })
            .collect()
    });
    let changed_files = gh.changed_files().unwrap_or_else(|d| {
        extra.push(d);
        None
    });
    let pr_event = PrEvent {
        author: facts.author.clone(),
        labels,
        changed_files: changed_files.unwrap_or_default(),
        head_since: facts.head_since,
    };
    let net = input::network();
    let mut official = None;
    let mut known_catalogs = Vec::new();
    if let Some(registry) = &base.state.registry {
        let (o, found) = official::load(registry, &args.official, now, &net)?;
        extra.extend(found);
        official = o;
        let mut keys = vec![registry.key.clone()];
        keys.extend(registry.policy.official.as_ref().map(|o| o.key.clone()));
        let (k, found) = official::known(&args.known, &keys, now, &net)?;
        extra.extend(found);
        known_catalogs = k;
    }
    let mut known: Vec<&Catalog> = known_catalogs.iter().map(|v| &v.catalog).collect();
    known.extend(official.as_ref().map(|v| &v.catalog));
    let fetch = offline::fetcher(args.packages_from.as_deref(), &head.state)?;
    let result = validate_pr(&PrInput {
        base: &base.state,
        head: &head,
        event: &pr_event,
        github: &*gh,
        fetch: &*fetch,
        official: official.as_ref(),
        known: &known,
    });
    let mut diagnostics = extra;
    let readmes = zaun_registry::validate::readme::check_changed(&base.state, &head.state);
    for d in result.diagnostics.into_iter().chain(readmes) {
        if !diagnostics.contains(&d) {
            diagnostics.push(d);
        }
    }
    official::explain_frozen(&mut diagnostics);
    finish(args, &facts, diagnostics, result.summary)
}

fn finish(
    args: &Args,
    facts: &Facts,
    diagnostics: Vec<Diagnostic>,
    summary: zaun_registry::validate::ReviewSummary,
) -> Result<Outcome, Fail> {
    let passed = !zaun_registry::validate::has_errors(&diagnostics);
    let labels: Vec<String> = summary.labels().into_iter().map(str::to_owned).collect();
    let report = Report {
        report: VERSION,
        passed,
        repository: facts.repository.clone(),
        pull_request: facts.number,
        head_sha: facts.head_sha.clone(),
        author: Author {
            github_id: facts.author.github_id,
            login: facts.author.login.clone(),
        },
        diagnostics,
        summary,
        labels,
    };
    if let Some(path) = &args.report_out {
        let json = serde_json::to_vec_pretty(&report).map_err(|e| Fail::io(path.display(), e))?;
        std::fs::write(path, json).map_err(|e| Fail::io(path.display(), e))?;
    }
    let errors = report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let mut outcome = Outcome::new();
    outcome.line(format!(
        "pull request #{} by {} ({}) at {}: {}",
        report.pull_request,
        report.author.login,
        report.author.github_id,
        report.head_sha,
        if passed {
            "passed".to_owned()
        } else {
            format!(
                "refused ({})",
                crate::report::count(errors, "error", "errors")
            )
        }
    ));
    outcome.field("passed", passed);
    outcome.field("labels", report.labels.clone());
    outcome.field(
        "summary",
        serde_json::to_value(&report.summary).unwrap_or_default(),
    );
    outcome.extend(report.diagnostics);
    Ok(outcome)
}
