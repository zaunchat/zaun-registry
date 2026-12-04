//! Client verification of a history file against a verified catalog (SEC-19).

use zaun_community_protocol::crypto::content_hash;

use super::catalog::VerifiedCatalog;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::HISTORY_BYTES_MAX;
use crate::spec::{History, HistoryRef, Sha3Hex, read};

/// Verifies `history/<app_id>.json`: its size, then its `SHA3-256` against the hash the
/// verified catalog lists for the bot, then its format and its agreement with the catalog.
/// A client trusts a history file only through this check; mirrors and caches may change it.
///
/// # Errors
/// `E-CATALOG-INVALID` when the catalog does not list `app_id`, `E-LIMIT` for a file over
/// the cap, `E-HISTORY-HASH` when the hash differs, or the error of the format check.
pub fn verify_history(
    catalog: &VerifiedCatalog,
    app_id: &str,
    bytes: &[u8],
) -> Result<History, Diagnostic> {
    let Some(bot) = catalog
        .catalog
        .bots
        .iter()
        .find(|b| b.app_id.as_str() == app_id)
    else {
        let msg = format!("{app_id} is not in the verified catalog, so it has no history to check");
        return Err(Diagnostic::error(ErrorCode::CatalogInvalid, msg));
    };
    let path = HistoryRef::path(&bot.app_id);
    if bytes.len() > HISTORY_BYTES_MAX {
        let msg = format!("{path} is {} bytes, over {HISTORY_BYTES_MAX}", bytes.len());
        return Err(Diagnostic::error(ErrorCode::Limit, msg).in_file(path));
    }
    if Sha3Hex::from_bytes(&content_hash(bytes)) != bot.history.sha3 {
        let msg = format!("{path} does not match the hash the signed catalog lists for it");
        return Err(Diagnostic::error(ErrorCode::HistoryHash, msg).in_file(path));
    }
    let history = read::<History>(&path, bytes)?;
    history.check(bot)?;
    Ok(history)
}
