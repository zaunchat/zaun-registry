//! Fetching a release's package and matching it with its row (SEC-1, SEC-4, SEC-5).

use zaun_community_protocol::crypto::content_hash;

use super::Ctx;
use crate::error::{Diagnostic, ErrorCode};
use crate::fetch::{Fetch, FetchPolicy};
use crate::package::{PackageLimits, VerifiedPackage, inspect};
use crate::spec::{AppId, HttpsUrl, Policy, ReleaseRow, Sha3Hex};
use crate::validate::package_mismatches;

/// Fetches `url` under the base policy and inspects the package (unsigned refused).
pub(crate) fn fetch_package(
    fetch: &dyn Fetch,
    policy: &Policy,
    url: &HttpsUrl,
) -> Result<(Vec<u8>, VerifiedPackage), Diagnostic> {
    let body = fetch.get(url.as_str(), &FetchPolicy::package(policy))?;
    let pkg = inspect(&body.bytes, &PackageLimits::from(policy))?;
    Ok((body.bytes, pkg))
}

/// The verified package of a new row, or `None` after reporting why not.
pub(super) fn verified(
    ctx: &mut Ctx<'_>,
    app_id: &AppId,
    row: &ReleaseRow,
    file: &str,
) -> Option<VerifiedPackage> {
    let fetch = ctx.input.fetch;
    let policy = &ctx.registry.policy;
    let body = match fetch.get(row.url.as_str(), &FetchPolicy::package(policy)) {
        Ok(body) => body,
        Err(d) => {
            ctx.out.push(d.in_file(file));
            return None;
        }
    };
    let sha3 = Sha3Hex::from_bytes(&content_hash(&body.bytes));
    let size = u64::try_from(body.bytes.len()).unwrap_or(u64::MAX);
    if size != row.size || sha3 != row.sha3 {
        let msg = format!(
            "{}: the file at its url is {size} bytes with SHA3 {sha3}; the row says {} bytes, {}",
            row.version, row.size, row.sha3
        );
        ctx.push(ErrorCode::Digest, msg, file);
        return None;
    }
    let pkg = match inspect(&body.bytes, &PackageLimits::from(policy)) {
        Ok(pkg) => pkg,
        Err(d) => {
            ctx.out.push(d.in_file(file));
            return None;
        }
    };
    let wrong = package_mismatches(app_id, row, &pkg);
    let ok = wrong.is_empty();
    ctx.out.extend(wrong.into_iter().map(|d| d.in_file(file)));
    ok.then_some(pkg)
}
