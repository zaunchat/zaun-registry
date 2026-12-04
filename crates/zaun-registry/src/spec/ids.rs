//! App ids, namespaces and versions, with the host's own rules.

use std::cmp::Ordering;

use zaun_community_protocol::signed::{compare_versions, valid_app_id, valid_version};

use super::checked::{checked_string, string_schema};
use super::names::slug;
use super::release::Channel;

const REVERSE_DNS: &str = r"^[a-z0-9-]+(\.[a-z0-9-]+)+$";

/// Namespaces that are public suffixes: many unrelated people own names under them, so no one
/// publisher may hold one. This short list is the only check: the full Public Suffix List is
/// not consulted (a known limitation).
pub const PUBLIC_SUFFIX_NAMESPACES: [&str; 12] = [
    "io.github",
    "com.github",
    "io.gitlab",
    "com.gitlab",
    "page.codeberg",
    "app.netlify",
    "app.vercel",
    "dev.pages",
    "com.herokuapp",
    "com.appspot",
    "com.blogspot",
    "io.readthedocs",
];

fn reverse_dns(text: &str) -> Result<(), String> {
    if valid_app_id(text) {
        Ok(())
    } else {
        Err("use lowercase reverse-DNS, 3-64 bytes, like io.github.alice.ping".to_owned())
    }
}

fn namespace(text: &str) -> Result<(), String> {
    reverse_dns(text)?;
    if PUBLIC_SUFFIX_NAMESPACES.contains(&text) {
        return Err(format!("{text} is a public suffix; claim a name under it"));
    }
    if let Some(login) = text.strip_prefix("io.github.") {
        slug(login, 1, 39)
            .map_err(|_| "use io.github.<login> with your GitHub login".to_owned())?;
    }
    Ok(())
}

checked_string!(
    /// A bot's id: lowercase reverse-DNS, 3–64 bytes, the same rule as the package header.
    AppId,
    reverse_dns,
    string_schema("Lowercase reverse-DNS bot id.", Some(REVERSE_DNS), 3, 64)
);

checked_string!(
    /// A publisher namespace: a reverse-DNS prefix of app ids, like `io.github.alice`. It is
    /// never a public suffix such as `io.github`, and a GitHub namespace is exactly
    /// `io.github.<login>`.
    Namespace,
    namespace,
    string_schema("Reverse-DNS namespace prefix.", Some(REVERSE_DNS), 3, 64)
);

impl Namespace {
    /// Whether `app_id` is this namespace or sits under it.
    #[must_use]
    pub fn contains(&self, app_id: &AppId) -> bool {
        let id = app_id.as_str();
        id == self.as_str()
            || id
                .strip_prefix(self.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
    }

    /// Whether this namespace and `other` overlap: one equals or sits under the other.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        let under =
            |a: &str, b: &str| a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with('.'));
        under(self.as_str(), other.as_str()) || under(other.as_str(), self.as_str())
    }

    /// For `io.github.<login>`, the login; `None` for a domain namespace.
    #[must_use]
    pub fn github_login(&self) -> Option<&str> {
        self.as_str().strip_prefix("io.github.")
    }

    /// For a domain namespace, the domain its proof lives on: `org.example.bots` gives
    /// `bots.example.org`. `None` for a GitHub namespace.
    #[must_use]
    pub fn domain(&self) -> Option<String> {
        if self.github_login().is_some() {
            return None;
        }
        Some(self.as_str().split('.').rev().collect::<Vec<_>>().join("."))
    }
}

checked_string!(
    /// Semantic Versioning 2.0.0 without build metadata, at most 64 bytes.
    Version,
    |v| valid_version(v)
        .then_some(())
        .ok_or_else(|| "use MAJOR.MINOR.PATCH[-PRERELEASE], no build metadata".to_owned()),
    string_schema(
        "SemVer 2.0.0 without build metadata.",
        Some(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$"),
        5,
        64
    )
);

impl Version {
    /// `prerelease` when the version has a pre-release part, else `stable`.
    #[must_use]
    pub fn channel(&self) -> Channel {
        if self.0.contains('-') {
            Channel::Prerelease
        } else {
            Channel::Stable
        }
    }

    /// SemVer precedence (never string order).
    #[must_use]
    pub fn precedence(&self, other: &Self) -> Ordering {
        compare_versions(&self.0, &other.0).unwrap_or(Ordering::Equal)
    }
}
