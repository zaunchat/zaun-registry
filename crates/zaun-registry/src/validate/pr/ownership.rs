//! Ownership changes in a publisher file, for the review comment.

use super::Ctx;
use crate::spec::{KeyStatus, Publisher};

/// What a maintainer reviewing the change should see about who owns what (RG-5).
pub(super) fn summarise(
    ctx: &mut Ctx<'_>,
    handle: &str,
    base: Option<&Publisher>,
    head: &Publisher,
) {
    let mut add = |what: &'static str, value: String| {
        ctx.summary.ownership.push((handle.to_owned(), what, value));
    };
    for c in &head.namespaces {
        if base.is_none_or(|b| !b.namespaces.iter().any(|o| o.name == c.name)) {
            add("claims namespace", c.name.to_string());
        }
    }
    for m in &head.maintainers {
        if base.is_none_or(|b| !b.maintainers.iter().any(|o| o.github_id == m.github_id)) {
            add("adds maintainer", format!("{} ({})", m.login, m.github_id));
        }
    }
    for k in &head.keys {
        match base.and_then(|b| b.keys.iter().find(|o| o.id == k.id)) {
            None => add("adds key", k.id.to_string()),
            Some(o) if o.status != k.status => {
                let to = match k.status {
                    KeyStatus::Active => "active",
                    KeyStatus::Retired => "retired",
                    KeyStatus::Revoked => "revoked",
                };
                add("changes the status of key", format!("{} to {to}", k.id));
            }
            Some(_) => {}
        }
    }
}
