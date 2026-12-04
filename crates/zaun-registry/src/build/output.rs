//! Canonical JSON, and the checks every output passes before it is returned: the size cap
//! and warning, and reading the catalog and each history back as a client would.

use std::collections::BTreeMap;

use serde::Serialize;
use zaun_community_protocol::crypto::content_hash;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::{CATALOG_BYTES_MAX, CATALOG_WARN_BYTES};
use crate::spec::{Catalog, History, HistoryRef, Sha3Hex, read};

/// `value` as compact JSON with every object's keys sorted and no trailing newline. The
/// same value always gives the same bytes.
///
/// # Errors
/// `E-PARSE` when the value cannot be written as JSON.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, Diagnostic> {
    let fail = |e: serde_json::Error| {
        Diagnostic::error(ErrorCode::Parse, format!("cannot write JSON: {e}"))
    };
    // A `serde_json::Value` keeps object keys in a sorted map, so this sorts every object.
    let tree = serde_json::to_value(value).map_err(fail)?;
    serde_json::to_vec(&tree).map_err(fail)
}

/// `SHA3-256` of `bytes`.
pub(super) fn sha3(bytes: &[u8]) -> Sha3Hex {
    Sha3Hex::from_bytes(&content_hash(bytes))
}

/// Refuses a catalog over 16 MiB and warns over 8 MiB; then reads the catalog and every
/// history back with the client rules and checks each against its catalog entry and hash.
pub(super) fn check(
    catalog_json: &[u8],
    histories: &BTreeMap<String, Vec<u8>>,
    out: &mut Vec<Diagnostic>,
) -> Result<(), Diagnostic> {
    let len = catalog_json.len();
    if len > CATALOG_BYTES_MAX {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!("catalog.json is {len} bytes; clients read at most {CATALOG_BYTES_MAX}"),
        )
        .in_file("catalog.json")
        .with_hint("The catalog must be split into parts (sharding) before it can grow further."));
    }
    if len > CATALOG_WARN_BYTES {
        out.push(
            Diagnostic::warning(
                ErrorCode::Limit,
                format!("catalog.json is {len} bytes, over {CATALOG_WARN_BYTES}; clients refuse it above {CATALOG_BYTES_MAX}"),
            )
            .in_file("catalog.json")
            .with_hint("Plan to shard the catalog (the growth path of spec version 2) before it reaches 16 MiB."),
        );
    }
    let catalog = read::<Catalog>("catalog.json", catalog_json)?;
    for bot in &catalog.bots {
        let path = HistoryRef::path(&bot.app_id);
        let bytes = histories.get(&path).ok_or_else(|| {
            Diagnostic::error(ErrorCode::CatalogInvalid, format!("{path} was not written"))
        })?;
        if sha3(bytes) != bot.history.sha3 {
            return Err(Diagnostic::error(
                ErrorCode::HistoryHash,
                format!("{path} does not match its hash"),
            ));
        }
        read::<History>(&path, bytes)?.check(bot)?;
    }
    Ok(())
}
