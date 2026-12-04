//! The trust signals of one release, derived only from the verified catalog, as
//! `spec/trust-signals.md` defines them. Each stays separate; nothing here merges or scores
//! them. Integrity is left out (only the host can check the file it downloads), and so is
//! Reproducible build (reserved). Official and Community follow from `origin` alone.

use serde::Serialize;
use zaun_registry::spec::{CatalogPublisher, CatalogRelease, KeyId, Origin};

/// The signals of the release a row shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trust {
    /// Gives the Official, Community or "From key ⟨8⟩ · “⟨registry name⟩”" mark.
    pub origin: Origin,
    /// The registry id that signed the catalog.
    pub registry_id: KeyId,
    /// Publisher signature: "Signed by ⟨publisher⟩ · key ⟨8⟩".
    pub signature: Signature,
    /// GitHub-linked publisher: the maintainers' last-known logins.
    pub github: Vec<GitHubAccount>,
    /// Namespace verified, when the app id sits under a proved namespace.
    pub namespace: Option<NamespaceProof>,
    /// Build provenance, when registry CI verified an attestation.
    pub provenance: Option<BuildProvenance>,
    /// Source available: the repository and commit the release names.
    pub source: SourceInfo,
}

/// The publisher signature.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    /// The publisher's display name.
    pub publisher: String,
    /// The signing key's id.
    pub key: KeyId,
    /// Signed with a new key after a maintainer-approved key transition.
    pub key_changed: bool,
}

/// A maintainer account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubAccount {
    /// The last-known login.
    pub login: String,
    /// The numeric account id CI checks.
    pub github_id: u64,
}

/// A proved namespace.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamespaceProof {
    /// The namespace (`io.github.alice`, `org.example`).
    pub namespace: String,
    /// For a GitHub namespace: the account that claimed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_id: Option<u64>,
    /// For a GitHub namespace: its login (`alice`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    /// For a domain namespace: the domain holding the proof (`example.org`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
}

/// A verified build attestation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildProvenance {
    /// The repository whose workflow built it.
    pub repo: String,
    /// The workflow, `<path>@<ref>`.
    pub workflow: String,
    /// The attestation's subject.
    pub subject_sha256: String,
}

/// The source a release names.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    /// The repository.
    pub repo: String,
    /// The full commit id.
    pub rev: String,
    /// A link to the commit, for a GitHub repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_url: Option<String>,
}

/// The signals of `release` of `app_id`, published by `publisher` in a catalog of `origin`.
pub fn signals(
    origin: Origin,
    registry_id: KeyId,
    publisher: &CatalogPublisher,
    app_id: &zaun_registry::spec::AppId,
    release: &CatalogRelease,
) -> Trust {
    let p = &publisher.publisher;
    let namespace = publisher
        .verified_namespaces
        .iter()
        .find(|v| v.namespace.contains(app_id))
        .map(|v| NamespaceProof {
            namespace: v.namespace.to_string(),
            github_id: v.github_id,
            login: v.namespace.github_login().map(str::to_owned),
            domain: v.namespace.domain(),
        });
    let repo = release
        .source
        .repo
        .as_str()
        .trim_end_matches('/')
        .to_owned();
    let commit_url = repo
        .starts_with("https://github.com/")
        .then(|| format!("{repo}/commit/{}", release.source.rev));
    Trust {
        origin,
        registry_id,
        signature: Signature {
            publisher: p.name.to_string(),
            key: release.key,
            key_changed: release.key_changed,
        },
        github: p
            .maintainers
            .iter()
            .map(|m| GitHubAccount {
                login: m.login.to_string(),
                github_id: m.github_id,
            })
            .collect(),
        namespace,
        provenance: release.provenance.as_ref().map(|v| BuildProvenance {
            repo: v.repo.to_string(),
            workflow: v.workflow.to_string(),
            subject_sha256: v.subject_sha256.to_string(),
        }),
        source: SourceInfo {
            repo,
            rev: release.source.rev.to_string(),
            commit_url,
        },
    }
}
