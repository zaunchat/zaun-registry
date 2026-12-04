//! `publishers/<handle>.toml`: who publishes, who may change their bots, and their keys.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::ids::Namespace;
use super::key::KeyId;
use super::limits::{KEYS, MAINTAINERS, NAMESPACES, PUBLISHER_DESCRIPTION_MAX, PUBLISHER_NAME};
use super::link::HttpsUrl;
use super::list::{Distinct, Set};
use super::names::Login;
use super::text::{Name, Text};
use super::value::Date;

/// A publisher file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Publisher {
    /// Display name.
    pub name: Name<{ PUBLISHER_NAME.0 }, { PUBLISHER_NAME.1 }>,
    /// The publisher's own site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<HttpsUrl>,
    /// A short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text<1, PUBLISHER_DESCRIPTION_MAX>>,
    /// GitHub accounts that may change this file and the publisher's bots.
    pub maintainers: Set<Maintainer, { MAINTAINERS.0 }, { MAINTAINERS.1 }>,
    /// App id prefixes the publisher claims.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub namespaces: Set<NamespaceClaim, { NAMESPACES.0 }, { NAMESPACES.1 }>,
    /// Signing keys, oldest first. Rows are never removed.
    pub keys: Set<PublisherKey, { KEYS.0 }, { KEYS.1 }>,
}

/// One maintainer. Ownership checks use `github_id`; registry CI checks through the GitHub
/// API that `login` is that account's current login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Maintainer {
    /// GitHub login when the row was last checked; for display only.
    pub login: Login,
    /// Numeric GitHub account id.
    pub github_id: u64,
}

/// One claimed namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NamespaceClaim {
    /// The namespace.
    pub name: Namespace,
    /// For `io.github.<login>` only, and then required: the numeric id of the account that
    /// claimed it, which was the pull request's author and had that login at the time. It is
    /// one of the maintainers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_id: Option<u64>,
}

/// The state of a publisher key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyStatus {
    /// May sign new releases.
    Active,
    /// Signed past releases; signs no new ones.
    Retired,
    /// Compromised or withdrawn. Once proven, listed in the catalog's `revoked_keys`.
    Revoked,
}

/// One signing key of a publisher. A key is **proven** once a release signed with it has
/// been accepted for this publisher; until then it grants nothing but the right to sign the
/// publisher's next release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublisherKey {
    /// The key id (`PublisherId`) that `zbot keygen` prints.
    pub id: KeyId,
    /// When it was added.
    pub added: Date,
    /// Its state.
    pub status: KeyStatus,
    /// When it was revoked; required exactly when `status = "revoked"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked: Option<Date>,
}

impl Distinct for Maintainer {
    fn distinct_keys(&self) -> Vec<String> {
        vec![
            format!("login {}", self.login.as_str().to_ascii_lowercase()),
            format!("github_id {}", self.github_id),
        ]
    }
}

impl Distinct for NamespaceClaim {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.name.to_string()]
    }
}

impl Distinct for PublisherKey {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.id.to_string()]
    }
}
