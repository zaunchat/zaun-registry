//! The key that signs a new release (SEC-2, SEC-3, SEC-12) and the domain proof of its
//! namespace (SEC-10).

use std::collections::BTreeSet;

use super::Ctx;
use super::release::BotCtx;
use crate::error::ErrorCode;
use crate::package::VerifiedPackage;
use crate::spec::{KeyId, KeyStatus};
use crate::validate::check_proof;
use crate::validate::rows::covering;

/// The signing key is active on base, unchanged in this change, not revoked, and the
/// previous release's unless a key transition was approved. Returns whether it changed.
pub(super) fn signing_key(
    ctx: &mut Ctx<'_>,
    bot: &BotCtx<'_>,
    pkg: &VerifiedPackage,
    prev: Option<KeyId>,
    file: &str,
) -> bool {
    let key = pkg.key;
    let base_row = bot.base_pub.keys.iter().find(|k| k.id == key);
    let head_row = bot
        .head_pub
        .and_then(|p| p.keys.iter().find(|k| k.id == key));
    let revoked_by_advisory = ctx
        .input
        .base
        .advisories
        .values()
        .any(|a| a.withdrawn.is_none() && a.revoked_keys.contains(&key));
    let problem = match base_row {
        None => Some((
            ErrorCode::KeyUnknown,
            "is not a key of the publisher on base; add it in an earlier change",
        )),
        Some(k) if k.status == KeyStatus::Revoked => Some((ErrorCode::KeyRevoked, "is revoked")),
        Some(k) if k.status == KeyStatus::Retired => Some((ErrorCode::KeyUnknown, "is retired")),
        Some(k) if head_row != Some(k) => Some((
            ErrorCode::KeyUnknown,
            "is changed in this change, so it cannot sign it",
        )),
        Some(_) if revoked_by_advisory => {
            Some((ErrorCode::KeyRevoked, "is revoked by an advisory"))
        }
        Some(_) => None,
    };
    if let Some((code, why)) = problem {
        ctx.push(code, format!("signing key {key} {why}"), file);
    }
    let changed = prev.is_some_and(|p| p != key);
    if changed && !(ctx.auth.key_transition && ctx.maintains(bot.handle)) {
        let msg = format!(
            "the package is signed by {key}, not the key of the previous release; hosts would refuse the update"
        );
        ctx.push(ErrorCode::KeyChanged, msg, file);
    }
    changed
}

/// A release under a domain namespace needs a proof listing a proven key or this key.
pub(super) fn proof(ctx: &mut Ctx<'_>, bot: &BotCtx<'_>, pkg: &VerifiedPackage, file: &str) {
    let ns = covering(bot.base_pub, bot.app_id)
        .or_else(|| bot.head_pub.and_then(|p| covering(p, bot.app_id)));
    let Some(ns) = ns.filter(|n| n.github_login().is_none()) else {
        return;
    };
    let mut accepted: BTreeSet<KeyId> = ctx.input.base.proven_keys(bot.handle);
    accepted.insert(pkg.key);
    if let Err(d) = check_proof(ctx.input.fetch, ns, &accepted)
        && !ctx.auth.overridden
    {
        ctx.out.push(d.in_file(file));
    }
}
