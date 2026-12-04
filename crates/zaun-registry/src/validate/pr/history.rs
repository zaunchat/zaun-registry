//! A bot's merged release rows: append-only, and the previous release for the delta.

use zaun_community_protocol::command::object::Manifest;

use super::Ctx;
use super::package::fetch_package;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{AppId, ReleaseRow, ReleasesFile, Version};
use crate::validate::package_mismatches;

/// Every base row is in head, in order, unchanged except for a newly set `yanked`.
pub(super) fn append_only(ctx: &mut Ctx<'_>, base: &[ReleaseRow], head: &ReleasesFile, file: &str) {
    for (i, old) in base.iter().enumerate() {
        let msg = match head.releases.get(i) {
            None => format!(
                "release {} was removed; release rows are append-only",
                old.version
            ),
            Some(new) if new.version != old.version => {
                format!(
                    "release {} was moved or removed; add new rows at the end",
                    old.version
                )
            }
            Some(new) if old.yanked.is_some() && new.yanked != old.yanked => {
                format!(
                    "release {}: a yank is never changed or cleared",
                    old.version
                )
            }
            Some(new)
                if (ReleaseRow {
                    yanked: old.yanked.clone(),
                    ..new.clone()
                }) != *old =>
            {
                format!(
                    "release {} was edited; only `yanked` may be set on a merged row",
                    old.version
                )
            }
            Some(_) => continue,
        };
        ctx.push(ErrorCode::AppendOnly, msg, file);
    }
}

/// The manifest of the highest base release that is not yanked, for the review's delta and
/// the name check. The file at the row's url is the publisher's and may have been replaced
/// or deleted since, so it counts only when it is the merged file: same size, SHA3, header
/// hash, key, app id and version. Otherwise the previous release is unverified (a warning):
/// the delta is unknown, the change is labelled as widening, and the name is checked anew.
pub(super) fn previous_manifest(
    ctx: &mut Ctx<'_>,
    app_id: &AppId,
    base: &[ReleaseRow],
    file: &str,
) -> Before {
    let Some(row) = base
        .iter()
        .filter(|r| r.yanked.is_none())
        .max_by(|a, b| a.version.precedence(&b.version))
    else {
        return Before::default();
    };
    let found =
        fetch_package(ctx.input.fetch, &ctx.registry.policy, &row.url).and_then(|(_, pkg)| {
            match package_mismatches(app_id, row, &pkg).into_iter().next() {
                None => Ok(pkg),
                Some(d) => Err(d),
            }
        });
    match found {
        Ok(pkg) => Before {
            manifest: Some((row.version.clone(), pkg.manifest.manifest().clone())),
            unverified: None,
        },
        Err(d) => {
            let msg = format!(
                "release {} at its url could not be verified as the merged file, so the permission delta is unknown: {}",
                row.version, d.message
            );
            let hint = "Maintainers: review every permission of the new release; restore the original file at the release url to get a delta.";
            ctx.out.push(
                Diagnostic::warning(d.code, msg)
                    .in_file(file)
                    .with_hint(hint),
            );
            Before {
                manifest: None,
                unverified: Some(row.version.clone()),
            }
        }
    }
}

/// What is known about the release before the new ones.
#[derive(Default)]
pub(super) struct Before {
    /// The verified manifest of the previous release, with its version.
    pub(super) manifest: Option<(Version, Manifest)>,
    /// The previous release's version when its file could not be verified.
    pub(super) unverified: Option<Version>,
}
