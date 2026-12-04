//! [`Api`] on canned answers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use crate::github::Source;
use crate::github::transport::Page;
use zaun_registry::validate::{GitHub, Label};

#[derive(Default)]
struct Canned {
    pages: BTreeMap<String, (u16, String, Option<String>)>,
    asked: RefCell<Vec<String>>,
}

impl Canned {
    fn on(mut self, path: &str, status: u16, body: &str) -> Self {
        self.pages
            .insert(path.to_owned(), (status, body.to_owned(), None));
        self
    }

    fn paged(mut self, path: &str, body: &str, next: &str) -> Self {
        self.pages.insert(
            path.to_owned(),
            (200, body.to_owned(), Some(next.to_owned())),
        );
        self
    }
}

impl Transport for Canned {
    fn get(&self, path: &str) -> Result<Page, Diagnostic> {
        self.asked.borrow_mut().push(path.to_owned());
        let (status, body, next) = self.pages.get(path).cloned().ok_or_else(|| unknown(path))?;
        Ok(Page {
            status,
            body: body.into_bytes(),
            next,
        })
    }
}

fn facts() -> Facts {
    Facts {
        action: "synchronize".into(),
        repository: "zaunchat/community-bots".into(),
        number: 7,
        head_sha: "abc".into(),
        author: zaun_registry::validate::Account {
            github_id: 1,
            login: "alice".into(),
        },
        label_names: Vec::new(),
        head_since: None,
    }
}

const R: &str = "/repos/zaunchat/community-bots";

#[test]
fn maintainers_are_accounts_with_triage_or_more() {
    let t = Canned::default()
        .on("/user/9", 200, r#"{"id":9,"login":"admin"}"#)
        .on("/user/2", 200, r#"{"id":2,"login":"reader"}"#)
        .on("/user/3", 200, r#"{"id":3,"login":"gone"}"#)
        .on(
            &format!("{R}/collaborators/admin/permission"),
            200,
            r#"{"permission":"write","role_name":"triage","user":{"id":9}}"#,
        )
        .on(
            &format!("{R}/collaborators/reader/permission"),
            200,
            r#"{"permission":"read","role_name":"read","user":{"id":2}}"#,
        )
        .on(&format!("{R}/collaborators/gone/permission"), 404, "{}");
    let api = Api::new(t, &facts()).unwrap();
    assert!(api.is_registry_maintainer(9).unwrap());
    assert!(api.is_registry_maintainer(9).unwrap());
    assert!(!api.is_registry_maintainer(2).unwrap());
    assert!(!api.is_registry_maintainer(3).unwrap());
    assert!(
        api.is_registry_maintainer(4).is_err(),
        "an unknown account fails closed"
    );
    assert_eq!(
        api.t
            .asked
            .borrow()
            .iter()
            .filter(|p| p.contains("/admin/"))
            .count(),
        1,
        "answers are cached"
    );
}

#[test]
fn a_login_that_now_names_another_account_fails() {
    let t = Canned::default()
        .on("/user/5", 200, r#"{"id":6,"login":"x"}"#)
        .on("/repos/a/b", 500, "");
    let api = Api::new(t, &facts()).unwrap();
    assert!(api.login(5).is_err());
    assert!(api.repo_id("a", "b").is_err());
    assert!(api.repo_id("a/../x", "b").is_err());
}

#[test]
fn approvals_count_only_on_the_head_commit_and_when_latest() {
    let reviews = format!("{R}/pulls/7/reviews?per_page=100");
    let page2 = format!("{R}/pulls/7/reviews?per_page=100&page=2");
    let t = Canned::default()
        .paged(&reviews, r#"[{"user":{"id":1},"state":"APPROVED","commit_id":"abc"},{"user":{"id":2},"state":"APPROVED","commit_id":"old"}]"#, &page2)
        .on(&page2, 200, r#"[{"user":{"id":3},"state":"APPROVED","commit_id":"abc"},{"user":{"id":3},"state":"CHANGES_REQUESTED","commit_id":"abc"},{"user":{"id":1},"state":"COMMENTED","commit_id":"abc"}]"#);
    let api = Api::new(t, &facts()).unwrap();
    assert!(api.approved(1).unwrap());
    assert!(!api.approved(2).unwrap(), "approved an older commit");
    assert!(
        !api.approved(3).unwrap(),
        "changes requested after approving"
    );
    assert!(!api.approved(4).unwrap());
}

#[test]
fn labels_carry_the_last_labeled_event() {
    let t = Canned::default()
        .on(&format!("{R}/issues/7/labels?per_page=100"), 200, r#"[{"name":"maintainer-override"},{"name":"docs"}]"#)
        .on(&format!("{R}/issues/7/events?per_page=100"), 200, r#"[
            {"event":"labeled","actor":{"id":2},"created_at":"2026-12-01T00:00:00Z","label":{"name":"maintainer-override"}},
            {"event":"unlabeled","actor":{"id":9},"created_at":"2026-12-02T00:00:00Z","label":{"name":"maintainer-override"}},
            {"event":"labeled","actor":{"id":9},"created_at":"2026-12-04T00:00:00Z","label":{"name":"maintainer-override"}},
            {"event":"labeled","actor":{"id":2},"created_at":"2026-12-03T00:00:00Z","label":{"name":"maintainer-override"}},
            {"event":"committed"}]"#)
        .on(&format!("{R}/pulls/7/files?per_page=100"), 200, r#"[{"filename":"bots/a/listing.toml"},{"filename":"bots/b/x","previous_filename":"bots/a/x"}]"#);
    let api = Api::new(t, &facts()).unwrap();
    let labels = api.labels().unwrap();
    assert_eq!(
        labels,
        [
            Label {
                name: "maintainer-override".into(),
                actor: Some(9),
                applied_at: Some(1_796_342_400)
            },
            Label {
                name: "docs".into(),
                actor: None,
                applied_at: None
            },
        ]
    );
    let files = api.changed_files().unwrap().unwrap();
    assert_eq!(files, ["bots/a/listing.toml", "bots/b/x", "bots/a/x"]);
}

#[test]
fn a_bad_repository_name_is_refused() {
    let mut f = facts();
    f.repository = "a/b/c".into();
    assert!(Api::new(Canned::default(), &f).is_err());
}
