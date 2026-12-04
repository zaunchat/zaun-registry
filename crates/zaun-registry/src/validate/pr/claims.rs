//! Namespace claims in a changed publisher file (SEC-9).

use super::Ctx;
use crate::error::ErrorCode;
use crate::spec::Publisher;

pub(super) fn namespaces(
    ctx: &mut Ctx<'_>,
    handle: &str,
    base: Option<&Publisher>,
    head: &Publisher,
    file: &str,
) {
    let base_claims = base.map(|b| b.namespaces.to_vec()).unwrap_or_default();
    for old in &base_claims {
        let kept = head.namespaces.iter().find(|c| c.name == old.name);
        let in_use = ctx.input.base.bots.values().any(|b| {
            b.listing
                .as_ref()
                .is_some_and(|l| l.publisher.as_str() == handle)
                && old.name.contains(&b.app_id)
        });
        match kept {
            None if in_use && !ctx.auth.maintainer && !ctx.auth.overridden => {
                let msg = format!(
                    "removing {} needs a registry maintainer while a bot sits under it",
                    old.name
                );
                ctx.push(ErrorCode::Ownership, msg, file);
            }
            Some(new) if new.github_id != old.github_id => {
                ctx.push(
                    ErrorCode::Namespace,
                    format!("{}: github_id never changes", old.name),
                    file,
                );
            }
            _ => {}
        }
    }
    // The file exists on base but did not parse there, so what it claimed is unknown.
    let unreadable = base.is_none() && ctx.input.base.has(file);
    for claim in head
        .namespaces
        .iter()
        .filter(|c| !base_claims.iter().any(|b| b.name == c.name))
    {
        // A registry maintainer may move a held claim, unchanged, to another publisher
        // (a transfer). A fresh claim always needs its own account as the author.
        let moved = ctx
            .input
            .base
            .publishers
            .iter()
            .any(|(h, p)| h != handle && p.namespaces.iter().any(|c| c == claim));
        if moved && ctx.auth.overridden {
            continue;
        }
        if let Some(other) = ctx.input.base.held_elsewhere(handle, claim.name.as_str()) {
            let msg = format!(
                "{} overlaps a namespace publisher {other} holds; the first publisher to hold a namespace keeps it",
                claim.name
            );
            ctx.push(ErrorCode::NamespaceTaken, msg, file);
            continue;
        }
        let Some(login) = claim.name.github_login() else {
            continue;
        };
        // Repairing an unreadable file under the override: the claim stands when GitHub
        // says its recorded account has that login now.
        if unreadable && ctx.auth.overridden {
            let id = claim.github_id.unwrap_or_default();
            match ctx.input.github.login(id) {
                Ok(now) if now.eq_ignore_ascii_case(login) => continue,
                Ok(_) => {}
                Err(d) => {
                    ctx.out.push(d.in_file(file));
                    continue;
                }
            }
        }
        let author = ctx.author();
        let current = ctx.input.github.login(author);
        let ok = claim.github_id == Some(author)
            && current
                .as_ref()
                .is_ok_and(|l| l.eq_ignore_ascii_case(login));
        if let Err(d) = current {
            ctx.out.push(d.in_file(file));
        } else if !ok {
            let msg = format!(
                "{} can only be claimed by the account whose login is {login}, as the change's author",
                claim.name
            );
            ctx.push(ErrorCode::Namespace, msg, file);
        }
    }
}
