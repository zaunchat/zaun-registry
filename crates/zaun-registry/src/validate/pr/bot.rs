//! Rules for a changed bot directory: ownership, transfer, namespace, append-only rows.

use super::Ctx;
use super::history::{append_only, previous_manifest};
use super::publisher::unreadable_base;
use super::release::{self, BotCtx, Previous};
use crate::error::ErrorCode;
use crate::spec::ReleaseRow;
use crate::validate::rows::covering;

pub(super) fn check(ctx: &mut Ctx<'_>, app_id: &str) {
    let base_bot = ctx.input.base.bots.get(app_id);
    let Some(head_bot) = ctx.head.bots.get(app_id) else {
        return;
    };
    let Some(listing) = &head_bot.listing else {
        return;
    };
    let file = head_bot.path("listing.toml");
    // A base file that does not parse: only a registry maintainer may repair it, and the
    // repair is checked as if that file were absent on base (fail closed): every row is new.
    // The override label is not enough, as for a publisher file: base cannot say who owns
    // the bot, and the head listing (the change itself) would name its publisher.
    if let Some(b) = base_bot.filter(|_| !ctx.auth.maintainer) {
        let unread = [
            ("listing.toml", b.listing.is_none()),
            ("releases.toml", b.releases.is_none()),
        ];
        for (rel, missing) in unread {
            let path = b.path(rel);
            if missing && ctx.input.base.has(&path) {
                // Refused; nothing else about this bot can be judged.
                return ctx.push(ErrorCode::Parse, unreadable_base(&path), &path);
            }
        }
    }
    let base_listing = base_bot.and_then(|b| b.listing.as_ref());
    let handle = base_listing
        .map_or(&listing.publisher, |l| &l.publisher)
        .to_string();
    if ctx.summary.app_id.is_none() {
        ctx.summary.app_id = Some(head_bot.app_id.clone());
        ctx.summary.publisher = Some(listing.publisher.to_string());
        // New means no directory on base at all: a repaired listing is not a new bot.
        ctx.summary.new_bot = base_bot.is_none();
    }
    let Some(base_pub) = ctx.input.base.publishers.get(&handle) else {
        let msg = format!(
            "publisher {handle} is not on the base branch; merge its file in an earlier change"
        );
        let hint = format!(
            "Open a pull request with only publishers/{handle}.toml first; after it merges, open this one again with bots/{app_id}/ only."
        );
        return ctx.push_hinted(ErrorCode::Ownership, msg, &file, &hint);
    };
    if !ctx.maintains(&handle) && !ctx.auth.overridden {
        ctx.push(
            ErrorCode::Ownership,
            format!("only a maintainer of {handle} on base may change {app_id}"),
            &file,
        );
    }
    let transfer = base_listing.is_some_and(|l| l.publisher != listing.publisher);
    if transfer && !ctx.auth.maintainer && !ctx.auth.overridden {
        ctx.push(
            ErrorCode::Ownership,
            "changing `publisher` is a transfer; only registry maintainers approve it".to_owned(),
            &file,
        );
    }
    let base_rows: Vec<ReleaseRow> = base_bot
        .and_then(|b| b.releases.as_ref())
        .map(|r| r.releases.to_vec())
        .unwrap_or_default();
    let Some(head_rows) = &head_bot.releases else {
        return;
    };
    let rows_file = head_bot.path("releases.toml");
    append_only(ctx, &base_rows, head_rows, &rows_file);
    let new_rows = head_rows
        .releases
        .get(base_rows.len()..)
        .unwrap_or_default();
    let head_pub = ctx.head.publishers.get(&handle);
    let held = base_pub
        .namespaces
        .iter()
        .any(|c| c.name.contains(&head_bot.app_id) && ctx.input.base.holds(&handle, c));
    let claimed = head_pub.and_then(|p| covering(p, &head_bot.app_id));
    if base_listing.is_none()
        && !held
        && new_rows.is_empty()
        && claimed.is_some_and(|n| n.github_login().is_none())
    {
        ctx.push(
            ErrorCode::Namespace,
            format!(
                "{app_id} needs a held namespace; prove the domain with a release in this change"
            ),
            &file,
        );
    }
    let taken = ctx
        .input
        .base
        .held_elsewhere(&handle, head_bot.app_id.as_str());
    if let (None, Some(other)) = (base_listing, taken) {
        let msg = format!("{app_id} sits under a namespace publisher {other} holds");
        ctx.push(ErrorCode::NamespaceTaken, msg, &file);
    }
    if new_rows.is_empty() {
        return;
    }
    let mut prev = Previous::from_rows(&base_rows);
    let before = previous_manifest(ctx, &head_bot.app_id, &base_rows, &rows_file);
    (prev.manifest, prev.unverified) = (before.manifest, before.unverified);
    let bot = BotCtx {
        app_id: &head_bot.app_id,
        handle: &handle,
        base_pub,
        head_pub,
        listing,
    };
    for row in new_rows {
        release::check(ctx, &bot, row, &mut prev);
    }
}
