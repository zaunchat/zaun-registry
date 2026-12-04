//! The parts of GitHub's answers `zreg` reads.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(super) struct User {
    pub(super) id: u64,
    pub(super) login: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Id {
    pub(super) id: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct Permission {
    pub(super) role_name: String,
    pub(super) user: Option<Id>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Review {
    pub(super) user: Option<Id>,
    pub(super) state: String,
    pub(super) commit_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Name {
    pub(super) name: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Event {
    pub(super) event: String,
    pub(super) actor: Option<Id>,
    pub(super) created_at: Option<String>,
    pub(super) label: Option<Name>,
}

#[derive(Debug, Deserialize)]
pub(super) struct FileEntry {
    pub(super) filename: String,
    pub(super) previous_filename: Option<String>,
}
