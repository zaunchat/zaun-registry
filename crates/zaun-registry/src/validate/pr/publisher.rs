//! Rules for a changed publisher file (spec section 24, "Publishers").

use super::Ctx;
use super::claims::namespaces;
pub(super) use super::names::check_name;
use crate::error::ErrorCode;
use crate::spec::{KeyStatus, Publisher};

fn forward(from: KeyStatus, to: KeyStatus) -> bool {
    from == to
        || from == KeyStatus::Active
        || (from, to) == (KeyStatus::Retired, KeyStatus::Revoked)
}

/// Why a change to a file that exists on base but does not parse there is refused: who
/// may change it cannot be known, so nothing is assumed (fail closed).
pub(super) fn unreadable_base(file: &str) -> String {
    format!(
        "{file} exists on the base branch but does not parse there; only a registry maintainer may change it until base is fixed"
    )
}

pub(super) fn check(ctx: &mut Ctx<'_>, handle: &str) {
    let file = format!("publishers/{handle}.toml");
    let Some(head) = ctx.head.publishers.get(handle) else {
        return;
    };
    let base = ctx.input.base.publishers.get(handle);
    // A file that does not parse on base: only a registry maintainer may repair it, and
    // the repair is checked like a new file in every other way (fail closed). The override
    // label is not enough: base cannot say who owns the file, and the repair may add
    // maintainers without their approval.
    let unreadable = base.is_none() && ctx.input.base.has(&file);
    if unreadable && !ctx.auth.maintainer {
        return ctx.push(ErrorCode::Parse, unreadable_base(&file), &file);
    }
    let author = ctx.author();
    match base {
        None if unreadable => {}
        None if !head.maintainers.iter().any(|m| m.github_id == author) => {
            ctx.push(
                ErrorCode::Ownership,
                "a new publisher file must list its author as a maintainer".to_owned(),
                &file,
            );
        }
        Some(_) if !ctx.maintains(handle) && !ctx.auth.overridden => {
            ctx.push(
                ErrorCode::Ownership,
                format!("only a maintainer of {handle} on base may change it"),
                &file,
            );
        }
        _ => {}
    }
    super::ownership::summarise(ctx, handle, base, head);
    maintainers(ctx, base, head, &file);
    if let Some(base) = base {
        keys(ctx, handle, base, head, &file);
    }
    namespaces(ctx, handle, base, head, &file);
    if base.is_none_or(|b| b.name != head.name) {
        check_name(ctx, head.name.as_str(), handle, &file);
    }
    if base.is_none() {
        check_name(ctx, handle, handle, &file);
    }
}

fn maintainers(ctx: &mut Ctx<'_>, base: Option<&Publisher>, head: &Publisher, file: &str) {
    let github = ctx.input.github;
    for m in &head.maintainers {
        if base.is_some_and(|b| b.maintainers.contains(m)) {
            continue;
        }
        match github.login(m.github_id) {
            Ok(login) if login.eq_ignore_ascii_case(m.login.as_str()) => {}
            Ok(login) => ctx.push(
                ErrorCode::Maintainer,
                format!("account {} is now {login}, not {}", m.github_id, m.login),
                file,
            ),
            Err(d) => ctx.out.push(d.in_file(file)),
        }
        let added = !base.is_some_and(|b| b.maintainers.iter().any(|x| x.github_id == m.github_id));
        if added && m.github_id != ctx.author() && !ctx.auth.overridden {
            match github.approved(m.github_id) {
                Ok(true) => {}
                Ok(false) => ctx.push(
                    ErrorCode::Maintainer,
                    format!("{} was added without approving the change", m.login),
                    file,
                ),
                Err(d) => ctx.out.push(d.in_file(file)),
            }
        }
    }
}

fn keys(ctx: &mut Ctx<'_>, handle: &str, base: &Publisher, head: &Publisher, file: &str) {
    // A registry maintainer may remove a row of a key that is not this publisher's proven
    // key, to settle a duplicate (spec section 5).
    let may_remove =
        (ctx.auth.maintainer || ctx.auth.overridden).then(|| ctx.input.base.proven_keys(handle));
    for old in &base.keys {
        let msg = match head.keys.iter().find(|k| k.id == old.id) {
            None if may_remove.as_ref().is_some_and(|p| !p.contains(&old.id)) => continue,
            None => format!("key {} was removed; key rows are never removed", old.id),
            Some(new)
                if new.added != old.added
                    || (old.revoked.is_some() && new.revoked != old.revoked) =>
            {
                format!("key {}: only its status may change", old.id)
            }
            Some(new) if !forward(old.status, new.status) => {
                format!(
                    "key {}: a status only moves forward (active, retired, revoked)",
                    old.id
                )
            }
            Some(_) => continue,
        };
        ctx.push_hinted(
            ErrorCode::AppendOnly,
            msg,
            file,
            "Key rows stay in the file for good; only `status` may move forward (active, retired, revoked). Add a new [[keys]] row for a new key.",
        );
    }
}
