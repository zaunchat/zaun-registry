//! Rules for one new release row (spec section 8, "Package rules").

use zaun_community_protocol::command::object::Manifest;

use super::keys::{proof, signing_key};
use super::{Ctx, package, publisher};
use crate::error::ErrorCode;
use crate::spec::{AppId, GitRev, KeyId, Listing, Publisher, ReleaseRow, Version};
use crate::validate::review::ReleaseReview;
use crate::validate::rows::{check_artifact_url, github_repo};
use crate::validate::why;

/// The bot a release belongs to.
pub(super) struct BotCtx<'a> {
    pub(super) app_id: &'a AppId,
    /// The publisher that owns the bot on base (or, for a new bot, that its listing names).
    pub(super) handle: &'a str,
    pub(super) base_pub: &'a Publisher,
    pub(super) head_pub: Option<&'a Publisher>,
    pub(super) listing: &'a Listing,
}

/// What the release before the one being checked had.
#[derive(Default)]
pub(super) struct Previous {
    pub(super) key: Option<KeyId>,
    pub(super) repo_id: Option<u64>,
    pub(super) rev: Option<GitRev>,
    pub(super) manifest: Option<(Version, Manifest)>,
    /// The previous release's version when its file could not be verified.
    pub(super) unverified: Option<Version>,
}

impl Previous {
    pub(super) fn from_rows(rows: &[ReleaseRow]) -> Self {
        let last = rows.last();
        Self {
            key: last.map(|r| r.key),
            repo_id: last.and_then(|r| r.repo_id),
            rev: last.map(|r| r.source_rev.clone()),
            manifest: None,
            unverified: None,
        }
    }
}

pub(super) fn check(ctx: &mut Ctx<'_>, bot: &BotCtx<'_>, row: &ReleaseRow, prev: &mut Previous) {
    let file = format!("bots/{}/releases.toml", bot.app_id);
    if let Err(d) = check_artifact_url(
        &row.url,
        Some(&bot.listing.source.repo),
        &ctx.registry.policy,
    ) {
        return ctx.out.push(d.in_file(&file));
    }
    source_repo(ctx, bot, row, prev, &file);
    let Some(pkg) = package::verified(ctx, bot.app_id, row, &file) else {
        return;
    };
    let key_changed = signing_key(ctx, bot, &pkg, prev.key, &file);
    // A name is checked when it is new: the previous release's name passed (or was
    // overridden) when it merged, and only a verified previous manifest says what it was.
    let name = &pkg.manifest.manifest().name;
    if prev.manifest.as_ref().is_none_or(|(_, m)| &m.name != name) {
        publisher::check_name(ctx, name, bot.handle, &file);
    }
    proof(ctx, bot, &pkg, &file);
    for warning in why::unasked(bot.listing, pkg.manifest.manifest()) {
        ctx.out
            .push(warning.in_file(format!("bots/{}/listing.toml", bot.app_id)));
    }
    let mut review = ReleaseReview::new(
        row,
        &pkg,
        &bot.listing.source.repo,
        prev.rev.as_ref(),
        prev.manifest.as_ref(),
        key_changed,
    );
    review.previous_unverified = prev.unverified.clone();
    ctx.summary.releases.push(review);
    *prev = Previous {
        key: Some(pkg.key),
        repo_id: row.repo_id,
        rev: Some(row.source_rev.clone()),
        manifest: Some((row.version.clone(), pkg.manifest.manifest().clone())),
        unverified: None,
    };
}

/// `repo_id` is set for a GitHub source, equals the repository's id now, and equals the
/// previous release's unless a registry maintainer applied `maintainer-override` (SEC-40).
fn source_repo(ctx: &mut Ctx<'_>, bot: &BotCtx<'_>, row: &ReleaseRow, prev: &Previous, file: &str) {
    let Some((owner, repo)) = github_repo(&bot.listing.source.repo) else {
        return;
    };
    let v = &row.version;
    let Some(id) = row.repo_id else {
        let msg = format!("{v}: set repo_id, the numeric id of {owner}/{repo}");
        return ctx.push(ErrorCode::SourceRepo, msg, file);
    };
    match ctx.input.github.repo_id(owner, repo) {
        Ok(now) if now != id => {
            let msg = format!("{v}: repo_id {id} is not {owner}/{repo}'s id {now}");
            ctx.push(ErrorCode::SourceRepo, msg, file);
        }
        Ok(_) => {}
        Err(d) => ctx.out.push(d.in_file(file)),
    }
    if prev.repo_id.is_some_and(|p| p != id) && !ctx.auth.overridden {
        let msg = format!("{v}: the source repository is not the previous release's");
        ctx.push(ErrorCode::SourceRepo, msg, file);
    }
}
