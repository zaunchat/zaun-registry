//! What a manifest asks for, in plain names.

use zaun_community_protocol::command::object::Manifest;

use crate::delta::capability_flags;

/// The wire name of a capability, like `message_content`.
pub(crate) fn flag_name(flag: &crate::spec::CapabilityFlag) -> String {
    serde_json::to_value(flag)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// What a manifest asks for, in plain names: permission names, capabilities, hosts.
pub(super) fn requested(m: &Manifest) -> Vec<String> {
    let mut out: Vec<String> = m
        .permissions
        .iter_names()
        .map(|(n, _)| n.to_owned())
        .collect();
    out.extend(capability_flags(&m.capabilities).iter().map(flag_name));
    if m.capabilities.storage_bytes > 0 {
        out.push(format!("storage {} bytes", m.capabilities.storage_bytes));
    }
    out.extend(
        m.capabilities
            .local_network
            .iter()
            .map(|a| format!("local network {a}")),
    );
    out
}
