//! Rules across fields of one TOML file.

use std::cmp::Ordering;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::WHY_MAX;
use crate::spec::{
    Advisory, Channel, KeyStatus, Listing, Profile, Publisher, RegistryConfig, ReleasesFile,
};

fn fail(code: ErrorCode, message: impl Into<String>) -> Result<(), Diagnostic> {
    Err(Diagnostic::error(code, message))
}

/// A community registry names the official one; no host is both an artifact and a
/// redirect host.
pub(super) fn registry(r: &RegistryConfig) -> Result<(), Diagnostic> {
    if r.profile == Profile::Community && r.policy.official.is_none() {
        return fail(
            ErrorCode::Parse,
            "a community registry must set [policy.official]",
        );
    }
    let p = &r.policy;
    if p.redirect_hosts
        .iter()
        .any(|h| p.artifact_hosts.contains(h))
    {
        return fail(
            ErrorCode::Parse,
            "a host cannot be both an artifact and a redirect host",
        );
    }
    Ok(())
}

/// GitHub namespaces name a maintainer's id, domains name none; namespaces do not overlap;
/// `revoked` is set exactly for revoked keys and not before `added`.
pub(super) fn publisher(p: &Publisher) -> Result<(), Diagnostic> {
    for claim in &p.namespaces {
        let github = claim.name.github_login().is_some();
        let by_maintainer = claim
            .github_id
            .is_some_and(|id| p.maintainers.iter().any(|m| m.github_id == id));
        if github != claim.github_id.is_some() || (github && !by_maintainer) {
            let msg = format!(
                "{}: set github_id exactly for io.github.<login>, to a maintainer's id",
                claim.name
            );
            return fail(ErrorCode::Namespace, msg);
        }
    }
    for (i, a) in p.namespaces.iter().enumerate() {
        if p.namespaces
            .iter()
            .skip(i + 1)
            .any(|b| a.name.overlaps(&b.name))
        {
            return fail(
                ErrorCode::Namespace,
                format!("{} overlaps another namespace", a.name),
            );
        }
    }
    for key in &p.keys {
        let revoked = key.status == KeyStatus::Revoked;
        let dated = key
            .revoked
            .as_ref()
            .is_some_and(|d| d.as_str() >= key.added.as_str());
        if revoked != key.revoked.is_some() || (revoked && !dated) {
            return fail(
                ErrorCode::Parse,
                format!(
                    "key {}: set `revoked` exactly when revoked, not before `added`",
                    key.id
                ),
            );
        }
    }
    Ok(())
}

/// At most 64 `why` entries.
pub(super) fn listing(l: &Listing) -> Result<(), Diagnostic> {
    if l.why.len() > WHY_MAX {
        return fail(
            ErrorCode::Limit,
            format!("use at most {WHY_MAX} `why` entries"),
        );
    }
    Ok(())
}

/// Every row's channel is the version's, and each version beats every earlier version of its
/// channel and every earlier stable version.
pub(super) fn releases(file: &ReleasesFile) -> Result<(), Diagnostic> {
    for (i, row) in file.releases.iter().enumerate() {
        if row.channel != row.version.channel() {
            return fail(
                ErrorCode::Channel,
                format!("{}: the channel does not match", row.version),
            );
        }
        let beaten = file.releases[..i].iter().all(|earlier| {
            let matters = earlier.channel == Channel::Stable || earlier.channel == row.channel;
            !matters || row.version.precedence(&earlier.version) == Ordering::Greater
        });
        if !beaten {
            return fail(
                ErrorCode::VersionOrder,
                format!("{} is not higher than an earlier release", row.version),
            );
        }
    }
    Ok(())
}

/// Ranges are non-empty, dates are in order, and the advisory affects something.
pub(super) fn advisory(a: &Advisory) -> Result<(), Diagnostic> {
    if a.affected.is_empty() && a.revoked_keys.is_empty() {
        return fail(ErrorCode::Parse, "list affected bots or revoked keys");
    }
    for entry in &a.affected {
        if let (Some(from), Some(to)) = (&entry.introduced, &entry.fixed)
            && from.precedence(to) != Ordering::Less
        {
            let msg = format!("{}: `introduced` must be below `fixed`", entry.app_id);
            return fail(ErrorCode::Parse, msg);
        }
    }
    let after = |d: &Option<crate::spec::Date>| {
        d.as_ref()
            .is_none_or(|d| d.as_str() >= a.published.as_str())
    };
    if !after(&a.updated) || !after(&a.withdrawn) {
        return fail(
            ErrorCode::Parse,
            "`updated` and `withdrawn` cannot be before `published`",
        );
    }
    Ok(())
}
