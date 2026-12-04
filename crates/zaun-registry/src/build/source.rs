//! Where the catalog builder gets each release's package: the registry's own re-hosted
//! copy over the network, or a local directory of artifacts. Either way the package is
//! inspected with the registry's rules before the builder trusts anything in it.

use std::io::Read;
use std::path::PathBuf;

use crate::error::{Diagnostic, ErrorCode};
use crate::fetch::{Fetch, FetchPolicy};
use crate::package::{PackageLimits, VerifiedPackage, inspect};
use crate::spec::{AppId, HttpsUrl, Policy, ReleaseRow};

/// Gives the builder the verified package of one release.
pub trait PackageSource {
    /// The package of `row` of bot `app_id`, whose registry copy is at `url`, inspected
    /// (unsigned packages refused).
    ///
    /// # Errors
    /// When it cannot be had or fails inspection.
    fn package(
        &self,
        app_id: &AppId,
        row: &ReleaseRow,
        url: &HttpsUrl,
    ) -> Result<VerifiedPackage, Diagnostic>;
}

/// Fetches the registry's own copy at its release URL, under the registry's package
/// download rules.
#[derive(Debug, Clone, Copy)]
pub struct FetchSource<'a, F: Fetch + ?Sized> {
    fetch: &'a F,
    policy: &'a Policy,
}

impl<'a, F: Fetch + ?Sized> FetchSource<'a, F> {
    /// Fetches with `fetch` under `policy` (from `registry.toml`).
    #[must_use]
    pub const fn new(fetch: &'a F, policy: &'a Policy) -> Self {
        Self { fetch, policy }
    }
}

impl<F: Fetch + ?Sized> PackageSource for FetchSource<'_, F> {
    fn package(
        &self,
        _: &AppId,
        _: &ReleaseRow,
        url: &HttpsUrl,
    ) -> Result<VerifiedPackage, Diagnostic> {
        let body = self
            .fetch
            .get(url.as_str(), &FetchPolicy::package(self.policy))?;
        inspect(&body.bytes, &PackageLimits::from(self.policy))
    }
}

/// Reads `<dir>/<app_id>-<version>.zbot` (the registry's asset name).
#[derive(Debug, Clone)]
pub struct DirSource {
    dir: PathBuf,
    limits: PackageLimits,
}

impl DirSource {
    /// Reads from `dir`, inspecting with `policy`'s limits.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>, policy: &Policy) -> Self {
        Self {
            dir: dir.into(),
            limits: PackageLimits::from(policy),
        }
    }
}

impl PackageSource for DirSource {
    fn package(
        &self,
        app_id: &AppId,
        row: &ReleaseRow,
        _: &HttpsUrl,
    ) -> Result<VerifiedPackage, Diagnostic> {
        let name = format!("{app_id}-{}.zbot", row.version);
        let path = self.dir.join(&name);
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|f| f.take(self.limits.max_bytes.saturating_add(1)).read_to_end(&mut bytes))
            .map_err(|e| {
                Diagnostic::error(ErrorCode::Fetch, format!("cannot read {}: {e}", path.display()))
                    .with_hint("Put every re-hosted .zbot in the artifact directory, named <app_id>-<version>.zbot.")
            })?;
        inspect(&bytes, &self.limits).map_err(|d| d.in_file(name))
    }
}

/// The registry's own copy of a release: `<asset_base>/<app_id>%40<version>/<app_id>-<version>.zbot`,
/// where `asset_base` is like `https://github.com/<org>/<repo>/releases/download`.
///
/// # Errors
/// `E-ARTIFACT-URL` when the result is not a valid link.
pub fn asset_url(
    asset_base: &HttpsUrl,
    app_id: &AppId,
    row: &ReleaseRow,
) -> Result<HttpsUrl, Diagnostic> {
    let v = &row.version;
    let base = asset_base.as_str().trim_end_matches('/');
    format!("{base}/{app_id}%40{v}/{app_id}-{v}.zbot")
        .parse()
        .map_err(|e: String| {
            Diagnostic::error(
                ErrorCode::ArtifactUrl,
                format!("the asset URL of {app_id} {v} is invalid: {e}"),
            )
        })
}
