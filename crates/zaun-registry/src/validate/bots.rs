//! Rules for one bot directory of a checkout.

use std::collections::BTreeSet;

use super::media;
use super::rows::{check_rows, covering, github_repo, is_reserved};
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::{BotDir, RepoState};
use crate::spec::{HttpsUrl, Listing, Profile, RegistryConfig};

/// `E-LICENSE` unless `text` is a valid SPDX licence expression.
pub(crate) fn check_license(text: &str) -> Result<(), Diagnostic> {
    spdx::Expression::parse(text).map(|_| ()).map_err(|e| {
        Diagnostic::error(
            ErrorCode::License,
            format!("{text:?} is not an SPDX expression: {}", e.reason),
        )
    })
}

/// `E-LINK` unless `repo` is a repository link without a trailing `/` or `.git`, and, on
/// `github.com`, exactly `https://github.com/<owner>/<repo>`.
pub(crate) fn check_source(repo: &HttpsUrl) -> Result<(), Diagnostic> {
    let text = repo.as_str();
    let bad = text.ends_with('/') || text.ends_with(".git") || text.contains(['?', '#']);
    if bad || (repo.host() == "github.com" && github_repo(repo).is_none()) {
        return Err(Diagnostic::error(
            ErrorCode::Link,
            format!("source.repo {text} is not a repository link"),
        )
        .with_hint("Use the repository's own URL, like https://github.com/alice/ping-bot."));
    }
    Ok(())
}

fn missing(
    bot: &BotDir,
    state: &RepoState,
    rel: &str,
    code: ErrorCode,
    out: &mut Vec<Diagnostic>,
) -> bool {
    let path = bot.path(rel);
    if state.has(&path) {
        return false;
    }
    out.push(Diagnostic::error(code, format!("{} has no {rel}", bot.dir())).in_file(path));
    true
}

pub(super) fn check(
    state: &RepoState,
    registry: &RegistryConfig,
    bot: &BotDir,
    official: Option<&BTreeSet<String>>,
    out: &mut Vec<Diagnostic>,
) {
    missing(bot, state, "README.md", ErrorCode::Readme, out);
    let no_releases = missing(bot, state, "releases.toml", ErrorCode::Parse, out);
    if missing(bot, state, "listing.toml", ErrorCode::Parse, out) {
        return;
    }
    let Some(listing) = &bot.listing else { return };
    let file = bot.path("listing.toml");
    let at = |d: Diagnostic| d.in_file(&file);
    if let Err(d) = check_license(listing.license.as_str()) {
        out.push(at(d));
    }
    if let Err(d) = check_source(&listing.source.repo) {
        out.push(at(d));
    }
    namespace(state, registry, bot, listing, official, out);
    media::check(state, bot, listing, out);
    if let (Some(releases), false) = (&bot.releases, no_releases) {
        check_rows(&bot.path("releases.toml"), releases, &registry.policy, out);
    }
}

fn namespace(
    state: &RepoState,
    registry: &RegistryConfig,
    bot: &BotDir,
    listing: &Listing,
    official: Option<&BTreeSet<String>>,
    out: &mut Vec<Diagnostic>,
) {
    let file = bot.path("listing.toml");
    let app_id = &bot.app_id;
    let handle = listing.publisher.as_str();
    match state.publishers.get(handle) {
        Some(p) if covering(p, app_id).is_none() => {
            let msg = format!("{app_id} is not under a namespace of publisher {handle}");
            out.push(Diagnostic::error(ErrorCode::Namespace, msg).in_file(&file));
        }
        Some(_) => {}
        None if state.broken.contains(&format!("publishers/{handle}.toml")) => {}
        None => {
            let msg = format!("publisher {handle} has no file publishers/{handle}.toml");
            out.push(
                Diagnostic::error(ErrorCode::Parse, msg)
                    .in_file(&file)
                    .with_hint(format!("Set `publisher` to the handle of an existing publisher file, or add publishers/{handle}.toml (in its own pull request, merged first).")),
            );
        }
    }
    if registry.profile != Profile::Official && is_reserved(app_id.as_str()) {
        let msg = format!("{app_id} is in a namespace reserved for the official registry");
        out.push(Diagnostic::error(ErrorCode::Reserved, msg).in_file(&file));
    }
    if official.is_some_and(|ids| ids.contains(app_id.as_str())) {
        let msg = format!("{app_id} is listed by the official registry");
        out.push(Diagnostic::error(ErrorCode::OfficialConflict, msg).in_file(&file));
    }
}
