//! `zreg review --report FILE`: the review comment and labels for a pull request, from the
//! report `validate --pr --report-out` wrote. The comment is rendered here from the
//! structured report, escaping every value; labels are derived again from the summary, so
//! only `expands-permissions` and `new-publisher` can ever come out.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use zaun_registry::validate::ReviewSummary;

use crate::fail::Fail;
use crate::input::read_file;
use crate::report::Outcome;
use crate::validate::report::{REPORT_BYTES_MAX, Report, VERSION};

/// `zreg review`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The report `zreg validate --pr --report-out` wrote.
    #[arg(long, value_name = "FILE")]
    pub report: PathBuf,
}

/// Whether `link` is a GitHub compare or tree link of the shape validation writes.
fn plain_link(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://github.com/") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let name = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    };
    match parts.as_slice() {
        [o, r, "compare", range] => {
            name(o) && name(r) && range.bytes().all(|c| c.is_ascii_hexdigit() || c == b'.')
        }
        [o, r, "tree", rev] => name(o) && name(r) && rev.bytes().all(|c| c.is_ascii_hexdigit()),
        _ => false,
    }
}

/// Drops any link the comment would print unescaped that is not of the expected shape.
fn sanitise(summary: &mut ReviewSummary) {
    for r in &mut summary.releases {
        if r.compare.as_deref().is_some_and(|l| !plain_link(l)) {
            r.compare = None;
        }
    }
}

/// Runs `zreg review`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let bytes = read_file(&args.report, REPORT_BYTES_MAX)?;
    let mut report: Report = serde_json::from_slice(&bytes)
        .map_err(|e| Fail::usage(format!("{}: not a zreg report: {e}", args.report.display())))?;
    if report.report != VERSION {
        return Err(Fail::usage(format!(
            "{}: report version {} is not {VERSION}",
            args.report.display(),
            report.report
        )));
    }
    sanitise(&mut report.summary);
    let comment = report.summary.to_markdown(&report.diagnostics);
    let labels: Vec<&str> = report.summary.labels();
    let mut outcome = Outcome::new();
    for line in comment.trim_end().lines() {
        outcome.line(line);
    }
    outcome.note(format!(
        "labels: {}",
        if labels.is_empty() {
            "(none)".to_owned()
        } else {
            labels.join(",")
        }
    ));
    outcome.field("comment", comment.clone());
    outcome.field("labels", labels.clone());
    outcome.field(
        "passed",
        !zaun_registry::validate::has_errors(&report.diagnostics),
    );
    outcome.field("pull_request", report.pull_request);
    outcome.field("head_sha", report.head_sha.clone());
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::plain_link;

    #[test]
    fn only_plain_github_links_pass() {
        assert!(plain_link(
            "https://github.com/example/zaun-ping/compare/abc123...def456"
        ));
        assert!(plain_link(
            "https://github.com/example/zaun-ping/tree/abc123"
        ));
        assert!(!plain_link(
            "https://github.com/example/zaun-ping/compare/a>[x](javascript:1)"
        ));
        assert!(!plain_link("https://evil.example/a/b/tree/abc"));
        assert!(!plain_link("https://github.com/a/b/tree/abc/extra"));
    }
}
