//! Domain namespace proofs: `https://<domain>/.well-known/zaun-publisher.txt` lists key ids.

use std::collections::BTreeSet;

use crate::error::{Diagnostic, ErrorCode};
use crate::fetch::{Fetch, FetchPolicy};
use crate::spec::{HostName, KeyId, Namespace};

/// The key ids a proof file lists: one per line, spaces around a line trimmed, blank lines
/// and lines starting with `#` ignored. Lines that are not key ids are skipped.
#[must_use]
pub fn parse_proof(bytes: &[u8]) -> Vec<KeyId> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.parse::<KeyId>().ok())
        .collect()
}

/// Fetches the proof of the domain namespace `namespace` and returns the first key id it
/// lists that is in `accepted` (the publisher's proven keys, plus the key signing the
/// release under review).
///
/// # Errors
/// `E-NAMESPACE-PROOF` when the namespace is not a domain, the fetch fails in any way, or no
/// listed key is accepted.
pub fn check_proof(
    fetch: &dyn Fetch,
    namespace: &Namespace,
    accepted: &BTreeSet<KeyId>,
) -> Result<KeyId, Diagnostic> {
    let fail = |why: String| {
        Diagnostic::error(
            ErrorCode::NamespaceProof,
            format!("namespace {namespace}: {why}"),
        )
    };
    let domain = namespace
        .domain()
        .ok_or_else(|| fail("a GitHub namespace has no domain proof".to_owned()))?;
    let host = domain
        .parse::<HostName>()
        .map_err(|e| fail(format!("{domain} is not a host name: {e}")))?;
    let url = format!("https://{domain}/.well-known/zaun-publisher.txt");
    let body = fetch
        .get(&url, &FetchPolicy::proof(host))
        .map_err(|d| fail(format!("{url} could not be fetched: {}", d.message)))?;
    parse_proof(&body.bytes)
        .into_iter()
        .find(|id| accepted.contains(id))
        .ok_or_else(|| {
            fail(format!(
                "{url} lists no proven key of the publisher, nor the key signing this release"
            ))
        })
}
