//! `why` entries of a listing that name nothing the release asks for (a warning).

use zaun_community_protocol::bits::Permissions;
use zaun_community_protocol::command::object::Manifest;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::Listing;

/// Whether `manifest` asks for the capability or permission `name`.
fn asks(manifest: &Manifest, name: &str) -> bool {
    let c = &manifest.capabilities;
    match name {
        "message_content" => c.message_content,
        "members" => c.members,
        "presence" => c.presence,
        "timers" => c.timers,
        "attachments" => c.attachments,
        "voice" => c.voice,
        "dms" => c.dms,
        "storage_bytes" => c.storage_bytes > 0,
        "network" => !c.network.is_empty(),
        "local_network" => !c.local_network.is_empty(),
        permission => {
            Permissions::from_name(permission).is_some_and(|p| manifest.permissions.contains(p))
        }
    }
}

/// One warning per `why` key the manifest does not ask for.
#[must_use]
pub(crate) fn unasked(listing: &Listing, manifest: &Manifest) -> Vec<Diagnostic> {
    listing
        .why
        .keys()
        .filter(|k| !asks(manifest, k.as_str()))
        .map(|k| {
            Diagnostic::warning(
                ErrorCode::Manifest,
                format!("`why` explains {k}, which the release does not ask for"),
            )
            .with_hint("Remove the `why` entry, or ask for it in the bot's manifest.")
        })
        .collect()
}
