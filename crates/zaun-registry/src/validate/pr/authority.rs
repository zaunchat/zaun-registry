//! Who the author is, and which gating labels count (SEC-8, SEC-13).

use super::{KEY_TRANSITION, MAINTAINER_OVERRIDE, PrEvent};
use crate::error::{Diagnostic, ErrorCode};
use crate::validate::GitHub;

/// What the author and the labels allow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Authority {
    /// The author is a registry maintainer.
    pub(crate) maintainer: bool,
    /// `maintainer-override` was applied by a registry maintainer.
    pub(crate) overridden: bool,
    /// `key-transition` was applied by a registry maintainer.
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
        match label
            .actor
            .map(|id| (id, github.is_registry_maintainer(id)))
        {
            None => out.push(refuse("who applied it is not known".to_owned())),
            Some((_, Ok(true))) => *flag = true,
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
