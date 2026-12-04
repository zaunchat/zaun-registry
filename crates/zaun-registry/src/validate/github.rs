//! Facts only the GitHub API knows. The CLI implements [`GitHub`] over the API; tests use
//! [`MockGitHub`]. Every method fails closed: an error is a failed check, never a pass.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Diagnostic, ErrorCode};

/// What registry CI asks GitHub while it validates one change.
pub trait GitHub {
    /// Whether the account is a member of the registry's maintainers team.
    ///
    /// # Errors
    /// When the answer cannot be had (`E-FETCH`).
    fn is_registry_maintainer(&self, github_id: u64) -> Result<bool, Diagnostic>;

    /// The account's current login.
    ///
    /// # Errors
    /// When the answer cannot be had (`E-FETCH`).
    fn login(&self, github_id: u64) -> Result<String, Diagnostic>;

    /// The numeric id of the repository `owner/repo` now.
    ///
    /// # Errors
    /// When the answer cannot be had (`E-FETCH`).
    fn repo_id(&self, owner: &str, repo: &str) -> Result<u64, Diagnostic>;

    /// Whether the account approved the change under review with a GitHub review.
    ///
    /// # Errors
    /// When the answer cannot be had (`E-FETCH`).
    fn approved(&self, github_id: u64) -> Result<bool, Diagnostic>;
}

/// Scripted answers for tests. A question it has no answer for fails, so nothing passes by
/// accident.
#[derive(Debug, Clone, Default)]
pub struct MockGitHub {
    maintainers: BTreeSet<u64>,
    logins: BTreeMap<u64, String>,
    repos: BTreeMap<String, u64>,
    approvals: BTreeSet<u64>,
    offline: bool,
}

fn unknown(what: String) -> Diagnostic {
    Diagnostic::error(ErrorCode::Fetch, format!("GitHub did not answer: {what}"))
}

impl MockGitHub {
    /// No answers.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `github_id` is a registry maintainer.
    #[must_use]
    pub fn maintainer(mut self, github_id: u64) -> Self {
        self.maintainers.insert(github_id);
        self
    }

    /// `github_id`'s current login is `login`.
    #[must_use]
    pub fn account(mut self, github_id: u64, login: &str) -> Self {
        self.logins.insert(github_id, login.to_owned());
        self
    }

    /// `owner/repo` has the id `id`.
    #[must_use]
    pub fn repo(mut self, owner: &str, repo: &str, id: u64) -> Self {
        self.repos
            .insert(format!("{owner}/{repo}").to_ascii_lowercase(), id);
        self
    }

    /// `github_id` approved the change.
    #[must_use]
    pub fn approval(mut self, github_id: u64) -> Self {
        self.approvals.insert(github_id);
        self
    }

    /// Every question fails, as when the API is down.
    #[must_use]
    pub fn offline(mut self) -> Self {
        self.offline = true;
        self
    }

    fn up(&self) -> Result<(), Diagnostic> {
        if self.offline {
            return Err(unknown("the API is unavailable".to_owned()));
        }
        Ok(())
    }
}

impl GitHub for MockGitHub {
    fn is_registry_maintainer(&self, github_id: u64) -> Result<bool, Diagnostic> {
        self.up()?;
        Ok(self.maintainers.contains(&github_id))
    }

    fn login(&self, github_id: u64) -> Result<String, Diagnostic> {
        self.up()?;
        self.logins
            .get(&github_id)
            .cloned()
            .ok_or_else(|| unknown(format!("no account {github_id}")))
    }

    fn repo_id(&self, owner: &str, repo: &str) -> Result<u64, Diagnostic> {
        self.up()?;
        let key = format!("{owner}/{repo}").to_ascii_lowercase();
        self.repos
            .get(&key)
            .copied()
            .ok_or_else(|| unknown(format!("no repository {owner}/{repo}")))
    }

    fn approved(&self, github_id: u64) -> Result<bool, Diagnostic> {
        self.up()?;
        Ok(self.approvals.contains(&github_id))
    }
}
