//! The answers: maintainers, logins, repository ids, approvals, labels and changed files.

use zaun_registry::Diagnostic;
use zaun_registry::validate::{GitHub, Label};

use super::wire::{Event, FileEntry, Id, Name, Permission, Review, User};
use super::{Api, segment, unknown};
use crate::github::transport::Transport;
use crate::github::{Source, time};

impl<T: Transport> GitHub for Api<T> {
    fn is_registry_maintainer(&self, github_id: u64) -> Result<bool, Diagnostic> {
        if let Some(known) = self.roles.borrow().get(&github_id) {
            return Ok(*known);
        }
        let login = self.login(github_id)?;
        let path = format!("/repos/{}/collaborators/{login}/permission", self.repo);
        let yes = match self.json::<Permission>(&path)? {
            None => false,
            Some(p) => {
                if p.user.is_some_and(|u| u.id != github_id) {
                    return Err(unknown(format!("{login} is no longer account {github_id}")));
                }
                matches!(
                    p.role_name.as_str(),
                    "admin" | "maintain" | "write" | "triage"
                )
            }
        };
        self.roles.borrow_mut().insert(github_id, yes);
        Ok(yes)
    }

    fn login(&self, github_id: u64) -> Result<String, Diagnostic> {
        if let Some(known) = self.logins.borrow().get(&github_id) {
            return Ok(known.clone());
        }
        let user: User = self
            .json(&format!("/user/{github_id}"))?
            .ok_or_else(|| unknown(format!("no account {github_id}")))?;
        if user.id != github_id || !segment(&user.login) {
            return Err(unknown(format!(
                "account {github_id} answered as another account"
            )));
        }
        self.logins
            .borrow_mut()
            .insert(github_id, user.login.clone());
        Ok(user.login)
    }

    fn repo_id(&self, owner: &str, repo: &str) -> Result<u64, Diagnostic> {
        if !segment(owner) || !segment(repo) {
            return Err(unknown(format!("{owner}/{repo} is not a repository name")));
        }
        let found: Option<Id> = self.json(&format!("/repos/{owner}/{repo}"))?;
        found
            .map(|r| r.id)
            .ok_or_else(|| unknown(format!("no repository {owner}/{repo}")))
    }

    fn approved(&self, github_id: u64) -> Result<bool, Diagnostic> {
        if let Some(known) = self.approvals.borrow().as_ref() {
            return Ok(known.get(&github_id).copied().unwrap_or(false));
        }
        let reviews: Vec<Review> = self.all(&format!(
            "/repos/{}/pulls/{}/reviews",
            self.repo, self.number
        ))?;
        // Each account's latest deciding review, in list order; it counts when it approves
        // the head commit.
        let mut last = std::collections::BTreeMap::new();
        for r in &reviews {
            let deciding = matches!(
                r.state.as_str(),
                "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
            );
            if let (Some(user), true) = (&r.user, deciding) {
                let yes =
                    r.state == "APPROVED" && r.commit_id.as_deref() == Some(self.head_sha.as_str());
                last.insert(user.id, yes);
            }
        }
        let answer = last.get(&github_id).copied().unwrap_or(false);
        *self.approvals.borrow_mut() = Some(last);
        Ok(answer)
    }
}

impl<T: Transport> Source for Api<T> {
    fn labels(&self) -> Result<Vec<Label>, Diagnostic> {
        let current: Vec<Name> = self.all(&self.issue("/labels"))?;
        let events: Vec<Event> = self.all(&self.issue("/events"))?;
        Ok(current
            .into_iter()
            .map(|l| {
                // The latest `labeled` event by GitHub's time, whatever order the list has.
                let last = events
                    .iter()
                    .filter(|e| {
                        e.event == "labeled" && e.label.as_ref().is_some_and(|n| n.name == l.name)
                    })
                    .max_by_key(|e| e.created_at.as_deref().and_then(time::parse));
                Label {
                    actor: last.and_then(|e| e.actor.as_ref()).map(|a| a.id),
                    applied_at: last
                        .and_then(|e| e.created_at.as_deref())
                        .and_then(time::parse),
                    name: l.name,
                }
            })
            .collect())
    }

    fn changed_files(&self) -> Result<Option<Vec<String>>, Diagnostic> {
        let files: Vec<FileEntry> =
            self.all(&format!("/repos/{}/pulls/{}/files", self.repo, self.number))?;
        Ok(Some(
            files
                .into_iter()
                .flat_map(|f| std::iter::once(f.filename).chain(f.previous_filename))
                .collect(),
        ))
    }
}
