//! Failing closed while a publisher file on base does not parse: nobody can then tell which
//! keys and namespaces that publisher holds, so a change that could take either waits for
//! a registry maintainer to repair the file.

use super::Ctx;
use crate::error::ErrorCode;

/// Refuses, for an author who is not a registry maintainer, a publisher file that gains a
/// key row or a namespace claim, and new release rows of a bot under a domain namespace,
/// while any publisher file on base is broken.
pub(super) fn check<'a>(
    ctx: &mut Ctx<'_>,
    publishers: impl IntoIterator<Item = &'a String>,
    bots: impl IntoIterator<Item = &'a String>,
) {
    if ctx.auth.maintainer {
        return;
    }
    let Some(first) = ctx.input.base.broken_publishers().first().copied() else {
        return;
    };
    let first = first.to_owned();
    let refuse = |what: String| {
        format!(
            "{what} while {first} does not parse on the base branch, so who holds which key and namespace cannot be known"
        )
    };
    let hint = format!("A registry maintainer repairs {first} first; then run this check again.");
    for handle in publishers {
        let file = format!("publishers/{handle}.toml");
        if ctx.input.base.broken.contains(&file) {
            continue; // the repair itself, which the publisher rules refuse to a non-maintainer
        }
        let Some(head) = ctx.head.publishers.get(handle) else {
            continue;
        };
        let base = ctx.input.base.publishers.get(handle);
        let new_key = head
            .keys
            .iter()
            .any(|k| base.is_none_or(|b| b.keys.iter().all(|o| o.id != k.id)));
        let new_claim = head
            .namespaces
            .iter()
            .any(|c| base.is_none_or(|b| b.namespaces.iter().all(|o| o.name != c.name)));
        if new_key || new_claim {
            let msg = refuse(format!("{file} adds a key or a namespace claim"));
            ctx.push_hinted(ErrorCode::Parse, msg, &file, &hint);
        }
    }
    for app_id in bots {
        if app_id.starts_with("io.github.") {
            continue;
        }
        let count = |s: &crate::repo::RepoState| {
            s.bots
                .get(app_id)
                .and_then(|b| b.releases.as_ref())
                .map_or(0, |r| r.releases.len())
        };
        if count(ctx.head) > count(ctx.input.base) {
            let file = format!("bots/{app_id}/releases.toml");
            let msg = refuse("a release under a domain namespace is added".to_owned());
            ctx.push_hinted(ErrorCode::Parse, msg, &file, &hint);
        }
    }
}
