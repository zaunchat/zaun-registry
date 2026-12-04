//! [`Source`] over the GitHub REST API. Every question is about the one change under
//! review (repository, number and head commit from the trusted event payload). Any answer
//! that cannot be had is an error, never a pass.
//!
//! - A registry maintainer is an account with the triage, write, maintain or admin role on
//!   the registry repository (`collaborators/<login>/permission`); only maintainers hold
//!   those roles.
//! - An approval counts when it is the account's latest deciding review and was given on
//!   the current head commit.
//! - A label's actor and time come from the change's issue events (the last `labeled` event
//!   for that name).

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use zaun_registry::{Diagnostic, ErrorCode};

use super::transport::Transport;
use crate::fail::Fail;
use crate::validate::event::Facts;

/// The most pages read for one list (100 items each).
const PAGES_MAX: usize = 30;

/// GitHub's answers about one change.
#[derive(Debug)]
pub struct Api<T> {
    t: T,
    repo: String,
    number: u64,
    head_sha: String,
    logins: RefCell<BTreeMap<u64, String>>,
    roles: RefCell<BTreeMap<u64, bool>>,
    /// Who approved the head commit, from one read of the review list.
    approvals: RefCell<Option<BTreeMap<u64, bool>>>,
}

fn unknown(what: impl std::fmt::Display) -> Diagnostic {
    Diagnostic::error(ErrorCode::Fetch, format!("GitHub did not answer: {what}"))
        .with_hint("Retry once GitHub answers; validation never passes without it.")
}

/// Whether `s` is a safe owner or repository name segment.
fn segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        && s != "."
        && s != ".."
}

impl<T: Transport> Api<T> {
    /// Answers about the change `facts` names, through `t`.
    pub fn new(t: T, facts: &Facts) -> Result<Self, Fail> {
        let ok = facts
            .repository
            .split_once('/')
            .is_some_and(|(o, r)| segment(o) && segment(r));
        if !ok {
            return Err(Fail::usage(format!(
                "the event's repository {:?} is not owner/name",
                facts.repository
            )));
        }
        Ok(Self {
            t,
            repo: facts.repository.clone(),
            number: facts.number,
            head_sha: facts.head_sha.clone(),
            logins: RefCell::default(),
            roles: RefCell::default(),
            approvals: RefCell::default(),
        })
    }

    /// `GET path` as JSON; `None` on 404.
    fn json<D: DeserializeOwned>(&self, path: &str) -> Result<Option<D>, Diagnostic> {
        let page = self.t.get(path)?;
        match page.status {
            200 => serde_json::from_slice(&page.body)
                .map(Some)
                .map_err(|e| unknown(format!("{path}: {e}"))),
            404 => Ok(None),
            s => Err(unknown(format!("{path}: status {s}"))),
        }
    }

    /// Every item of a paged list.
    fn all<D: DeserializeOwned>(&self, path: &str) -> Result<Vec<D>, Diagnostic> {
        let mut out = Vec::new();
        let mut next = Some(format!("{path}?per_page=100"));
        for _ in 0..PAGES_MAX {
            let Some(p) = next.take() else { return Ok(out) };
            let page = self.t.get(&p)?;
            if page.status != 200 {
                return Err(unknown(format!("{p}: status {}", page.status)));
            }
            let items: Vec<D> =
                serde_json::from_slice(&page.body).map_err(|e| unknown(format!("{p}: {e}")))?;
            out.extend(items);
            next = page.next;
        }
        match next {
            None => Ok(out),
            Some(_) => Err(unknown(format!("{path}: more than {PAGES_MAX} pages"))),
        }
    }

    fn issue(&self, rest: &str) -> String {
        format!("/repos/{}/issues/{}{rest}", self.repo, self.number)
    }
}

mod answers;
#[cfg(test)]
mod tests;
mod wire;
