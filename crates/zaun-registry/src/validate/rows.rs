//! Release rows and the URLs they name.

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{
    AppId, HttpsUrl, Namespace, Policy, Publisher, RESERVED_NAMESPACES, ReleasesFile,
};

/// `(owner, repo)` of a `https://github.com/<owner>/<repo>` link, with nothing after it.
#[must_use]
pub fn github_repo(url: &HttpsUrl) -> Option<(&str, &str)> {
    if url.host() != "github.com" {
        return None;
    }
    let path = url.path().strip_prefix('/')?;
    let (owner, repo) = path.split_once('/')?;
    let name = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    (name(owner) && name(repo) && !repo.ends_with(".git")).then_some((owner, repo))
}

/// Whether `name` (an app id or namespace) is a reserved namespace or sits under one.
#[must_use]
pub fn is_reserved(name: &str) -> bool {
    RESERVED_NAMESPACES.iter().any(|r| {
        name == *r
            || name
                .strip_prefix(r)
                .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// Checks a release `url` against the policy: its host is an artifact host, and on
/// `github.com` it is `/<owner>/<repo>/releases/download/<tag>/<file>`, of `source` when
/// given (a new row). A merged row is checked without `source`, since the listing's
/// repository may have moved since.
///
/// # Errors
/// `E-ARTIFACT-URL`.
pub fn check_artifact_url(
    url: &HttpsUrl,
    source: Option<&HttpsUrl>,
    policy: &Policy,
) -> Result<(), Diagnostic> {
    let refuse = |why: String| {
        Err(Diagnostic::error(
            ErrorCode::ArtifactUrl,
            format!("{url}: {why}"),
        ))
    };
    if !policy
        .artifact_hosts
        .iter()
        .any(|h| h.as_str() == url.host())
    {
        return refuse(format!(
            "{} is not an artifact host of this registry",
            url.host()
        ));
    }
    if url.host() != "github.com" {
        return Ok(());
    }
    let expected = match source {
        None => None,
        Some(source) => match github_repo(source) {
            Some(found) => Some(found),
            None => {
                return refuse("the listing's source.repo is not a GitHub repository".to_owned());
            }
        },
    };
    let same = |a: &str, b: Option<&str>| b.is_none_or(|b| a.eq_ignore_ascii_case(b));
    let parts: Vec<&str> = url.path().split('/').collect();
    let ok = matches!(
        parts.as_slice(),
        ["", o, r, "releases", "download", tag, file]
            if same(o, expected.map(|e| e.0)) && same(r, expected.map(|e| e.1))
                && !o.is_empty() && !r.is_empty() && !tag.is_empty() && !file.is_empty()
    ) && !url.path().contains(['?', '#']);
    if !ok {
        let (owner, repo) = expected.unwrap_or(("<owner>", "<repo>"));
        return refuse(format!(
            "use https://github.com/{owner}/{repo}/releases/download/<tag>/<file>"
        ));
    }
    Ok(())
}

/// The publisher's claimed namespace that covers `app_id`, if any.
#[must_use]
pub fn covering<'p>(publisher: &'p Publisher, app_id: &AppId) -> Option<&'p Namespace> {
    publisher
        .namespaces
        .iter()
        .map(|c| &c.name)
        .find(|n| n.contains(app_id))
}

/// Rules every merged row keeps: an artifact URL of the policy's shape. Rules that depend
/// on the listing or publisher at release time (repository, key) are checked on new rows only.
pub(super) fn check_rows(
    file: &str,
    releases: &ReleasesFile,
    policy: &Policy,
    out: &mut Vec<Diagnostic>,
) {
    for row in &releases.releases {
        if let Err(d) = check_artifact_url(&row.url, None, policy) {
            out.push(d.in_file(file));
        }
    }
}
