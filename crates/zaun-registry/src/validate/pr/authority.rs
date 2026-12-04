//! Who the author is, and which gating labels count (SEC-8, SEC-13): applied by a registry
//! maintainer other than the author, who also approved the commit under review, and
//! strictly after the last push when that time is known. The approval is what ties a label to one commit: GitHub's
//! review records the commit it approved, so a label given for earlier commits stops
//! counting as soon as new ones are pushed, whatever event runs validation.

use super::{KEY_TRANSITION, MAINTAINER_OVERRIDE, PrEvent};
use crate::error::{Diagnostic, ErrorCode};
use crate::validate::GitHub;

/// What the author and the labels allow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Authority {
    /// The author is a registry maintainer.
    pub(crate) maintainer: bool,
    /// `maintainer-override` counts: a registry maintainer other than the author applied
    /// it after the last push and approved the current commit.
    pub(crate) overridden: bool,
    /// `key-transition` counts, under the same rules.
    pub(crate) key_transition: bool,
}

/// Asks GitHub about the author and each gating label's actor. Any failure counts as "no",
/// and is reported (fail closed).
pub(crate) fn resolve(
    github: &dyn GitHub,
    event: &PrEvent,
    out: &mut Vec<Diagnostic>,
) -> Authority {
    let mut auth = Authority::default();
    match github.is_registry_maintainer(event.author.github_id) {
        Ok(yes) => auth.maintainer = yes,
        Err(d) => {
            out.push(d.with_hint("Retry once GitHub answers; validation never passes without it."))
        }
    }
    for label in &event.labels {
        let flag = match label.name.as_str() {
            MAINTAINER_OVERRIDE => &mut auth.overridden,
            KEY_TRANSITION => &mut auth.key_transition,
            _ => continue,
        };
        let refuse = |why: String| {
            Diagnostic::error(
                ErrorCode::LabelActor,
                format!("label {}: {why}", label.name),
            )
        };
        if let Some(since) = event.head_since
            && label.applied_at.is_none_or(|at| at <= since)
        {
            out.push(
                refuse("it was applied before the last push to the change".to_owned()).with_hint(
                    "A registry maintainer reviews the new commits and applies the label again.",
                ),
            );
            continue;
        }
        // GitHub never counts an author's approval of their own change, so a label the
        // author applied could never be bound to a commit: another maintainer applies it.
        if label.actor == Some(event.author.github_id) {
            out.push(
                refuse("the change's author applied it".to_owned()).with_hint(
                    "Another registry maintainer reviews the change, approves it, then applies the label.",
                ),
            );
            continue;
        }
        match label
            .actor
            .map(|id| (id, github.is_registry_maintainer(id)))
        {
            None => out.push(refuse("who applied it is not known".to_owned())),
            Some((id, Ok(true))) => match github.approved(id) {
                Ok(true) => *flag = true,
                Ok(false) => out.push(
                    refuse(format!(
                        "account {id} who applied it has not approved the change's current commit"
                    ))
                    .with_hint(
                        "The registry maintainer approves the change as it is now, then applies the label again.",
                    ),
                ),
                Err(d) => out.push(refuse(format!(
                    "its actor's approval could not be checked: {}",
                    d.message
                ))),
            },
            Some((id, Ok(false))) => {
                out.push(refuse(format!(
                    "account {id} who applied it is not a registry maintainer"
                )));
            }
            Some((_, Err(d))) => out.push(refuse(format!(
                "its actor could not be checked: {}",
                d.message
            ))),
        }
    }
    auth
}
