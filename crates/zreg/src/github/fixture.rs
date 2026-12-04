//! [`Source`] from a JSON file, for tests and local simulation of a pull request. The file
//! answers every question `--github api` would ask:
//!
//! ```json
//! {
//!   "maintainers": [9],
//!   "accounts": [{"id": 1000001, "login": "example"}],
//!   "repos": [{"name": "example/zaun-ping", "id": 812345678}],
//!   "approvals": [1000001],
//!   "labels": [{"name": "maintainer-override", "actor": 9, "applied_at": 1796400000}],
//!   "changed_files": ["bots/io.github.example.ping/releases.toml"],
//!   "offline": false
//! }
//! ```
//!
//! Every field is optional. Without `labels`, the event payload's label names are used with
//! no actor, so a gating label fails closed. `offline: true` makes every question fail.

use std::path::Path;

use serde::Deserialize;
use zaun_registry::Diagnostic;
use zaun_registry::validate::{GitHub, Label, MockGitHub};

use super::Source;
use crate::fail::Fail;
use crate::input::read_file;
use crate::validate::event::Facts;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    maintainers: Vec<u64>,
    #[serde(default)]
    accounts: Vec<Account>,
    #[serde(default)]
    repos: Vec<Repo>,
    #[serde(default)]
    approvals: Vec<u64>,
    labels: Option<Vec<LabelRow>>,
    changed_files: Option<Vec<String>>,
    #[serde(default)]
    offline: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Account {
    id: u64,
    login: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Repo {
    name: String,
    id: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelRow {
    name: String,
    actor: Option<u64>,
    applied_at: Option<u64>,
}

/// Answers read from a file.
#[derive(Debug)]
pub struct Fixture {
    mock: MockGitHub,
    labels: Vec<Label>,
    changed_files: Option<Vec<String>>,
    offline: bool,
}

impl Fixture {
    /// Reads `path`; labels default to the payload's names in `facts`.
    pub fn read(path: &Path, facts: &Facts) -> Result<Self, Fail> {
        let bytes = read_file(path, 1 << 20)?;
        let file: File = serde_json::from_slice(&bytes).map_err(|e| Fail::io(path.display(), e))?;
        let mut mock = MockGitHub::new();
        for id in &file.maintainers {
            mock = mock.maintainer(*id);
        }
        for a in &file.accounts {
            mock = mock.account(a.id, &a.login);
        }
        for r in &file.repos {
            let (owner, name) = r.name.split_once('/').ok_or_else(|| {
                Fail::usage(format!(
                    "{}: repository {:?} is not owner/name",
                    path.display(),
                    r.name
                ))
            })?;
            mock = mock.repo(owner, name, r.id);
        }
        for id in &file.approvals {
            mock = mock.approval(*id);
        }
        if file.offline {
            mock = mock.offline();
        }
        let labels = match file.labels {
            Some(rows) => rows
                .into_iter()
                .map(|l| Label {
                    name: l.name,
                    actor: l.actor,
                    applied_at: l.applied_at,
                })
                .collect(),
            None => facts
                .label_names
                .iter()
                .map(|n| Label {
                    name: n.clone(),
                    actor: None,
                    applied_at: None,
                })
                .collect(),
        };
        Ok(Self {
            mock,
            labels,
            changed_files: file.changed_files,
            offline: file.offline,
        })
    }

    fn up(&self) -> Result<(), Diagnostic> {
        if self.offline {
            return self.mock.login(0).map(|_| ());
        }
        Ok(())
    }
}

impl GitHub for Fixture {
    fn is_registry_maintainer(&self, github_id: u64) -> Result<bool, Diagnostic> {
        self.mock.is_registry_maintainer(github_id)
    }

    fn login(&self, github_id: u64) -> Result<String, Diagnostic> {
        self.mock.login(github_id)
    }

    fn repo_id(&self, owner: &str, repo: &str) -> Result<u64, Diagnostic> {
        self.mock.repo_id(owner, repo)
    }

    fn approved(&self, github_id: u64) -> Result<bool, Diagnostic> {
        self.mock.approved(github_id)
    }
}

impl Source for Fixture {
    fn labels(&self) -> Result<Vec<Label>, Diagnostic> {
        self.up()?;
        Ok(self.labels.clone())
    }

    fn changed_files(&self) -> Result<Option<Vec<String>>, Diagnostic> {
        self.up()?;
        Ok(self.changed_files.clone())
    }
}
