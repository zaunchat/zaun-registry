//! The facts `validate --pr` takes from the trusted `pull_request_target` event payload
//! (`$GITHUB_EVENT_PATH`): never from the change itself.
//!
//! The author is `pull_request.user.id`. For the `opened`, `synchronize` and `reopened`
//! actions (the head may have moved while a change was closed), `pull_request.updated_at` is
//! GitHub's own time of that event: a gating label applied before it does not count for the
//! commits now under review. For other actions that time is not known from the payload.

use std::path::Path;

use serde::Deserialize;
use zaun_registry::validate::Account;

use crate::fail::Fail;
use crate::github::time;
use crate::input::read_file;

/// The largest event payload read (GitHub caps payloads at 25 MB).
const EVENT_BYTES_MAX: usize = 25 << 20;

/// What the payload says about the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The event's action (`opened`, `synchronize`, `labeled`, …).
    pub action: String,
    /// `owner/name` of the registry repository.
    pub repository: String,
    /// The pull request number.
    pub number: u64,
    /// The head commit under review.
    pub head_sha: String,
    /// The author.
    pub author: Account,
    /// The labels the payload lists.
    pub label_names: Vec<String>,
    /// When the head commit became the head, if the action says so.
    pub head_since: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Payload {
    #[serde(default)]
    action: String,
    pull_request: PullRequest,
    repository: Repository,
}

#[derive(Debug, Deserialize)]
struct PullRequest {
    number: u64,
    user: User,
    head: Head,
    updated_at: Option<String>,
    #[serde(default)]
    labels: Vec<Named>,
}

#[derive(Debug, Deserialize)]
struct User {
    id: u64,
    login: String,
}

#[derive(Debug, Deserialize)]
struct Head {
    sha: String,
}

#[derive(Debug, Deserialize)]
struct Repository {
    full_name: String,
}

#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

/// Reads the payload at `path`.
pub fn read(path: &Path) -> Result<Facts, Fail> {
    let bytes = read_file(path, EVENT_BYTES_MAX)?;
    let p: Payload = serde_json::from_slice(&bytes).map_err(|e| {
        Fail::usage(format!(
            "{}: not a pull request event payload: {e}",
            path.display()
        ))
    })?;
    let head_since = match p.action.as_str() {
        "opened" | "synchronize" | "reopened" => {
            let text = p.pull_request.updated_at.as_deref().unwrap_or_default();
            Some(time::parse(text).ok_or_else(|| {
                Fail::usage(format!(
                    "{}: pull_request.updated_at {text:?} is not a time",
                    path.display()
                ))
            })?)
        }
        _ => None,
    };
    let sha_ok = p.pull_request.head.sha.len() == 40
        && p.pull_request
            .head
            .sha
            .bytes()
            .all(|c| c.is_ascii_hexdigit());
    if !sha_ok {
        return Err(Fail::usage(format!(
            "{}: pull_request.head.sha is not a commit id",
            path.display()
        )));
    }
    Ok(Facts {
        action: p.action,
        repository: p.repository.full_name,
        number: p.pull_request.number,
        head_sha: p.pull_request.head.sha,
        author: Account {
            github_id: p.pull_request.user.id,
            login: p.pull_request.user.login,
        },
        label_names: p.pull_request.labels.into_iter().map(|l| l.name).collect(),
        head_since,
    })
}
