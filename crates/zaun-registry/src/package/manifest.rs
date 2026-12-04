//! The manifest of a verified package: the host's manifest type and validation, no member
//! the host does not define, the registry's display-text rules and the policy's limits.

use zaun_community_protocol::command::Validate;
use zaun_community_protocol::command::object::Manifest;

use super::PackageLimits;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::JSON_DEPTH_MAX;
use crate::spec::{ReleaseManifest, check_display_text, json_depth};

fn refuse(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(ErrorCode::Manifest, message)
}

/// Checks manifest JSON bytes (already hash-checked against the signed header).
pub(super) fn check(bytes: &[u8], limits: &PackageLimits) -> Result<ReleaseManifest, Diagnostic> {
    let depth = json_depth(bytes);
    if depth > JSON_DEPTH_MAX {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!("the manifest JSON is nested {depth} levels deep; at most {JSON_DEPTH_MAX}"),
        ));
    }
    // Parse as the host does, straight into its type, so a duplicate member (which a JSON
    // value would silently keep the last of) is refused here as it is there.
    serde_json::from_slice::<Manifest>(bytes)
        .map_err(|e| refuse(format!("manifest: the host would refuse it: {e}")))?;
    let json: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| refuse(format!("manifest: not JSON: {e}")))?;
    let manifest = ReleaseManifest::from_json(json)
        .map_err(|e| refuse(format!("manifest: not a bot manifest: {e}")))?;
    let unknown = manifest.unknown_members();
    if !unknown.is_empty() {
        return Err(refuse(format!(
            "manifest: members the host does not define: {}",
            unknown.join(", ")
        ))
        .with_hint("Remove them, or build with the zbot release that matches the host."));
    }
    let parsed = manifest.manifest();
    parsed
        .validate()
        .map_err(|e| refuse(format!("manifest: {e}")))?;
    check_display_text(parsed).map_err(refuse)?;
    let memory = parsed.limits.as_ref().and_then(|l| l.memory_bytes);
    if let (Some(asked), Some(cap)) = (memory, limits.max_memory_bytes)
        && asked > cap
    {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!("manifest: limits.memory_bytes is {asked}; this registry allows at most {cap}"),
        )
        .with_hint("Ask for less memory in zaun-bot.toml, within the registry policy."));
    }
    Ok(manifest)
}
