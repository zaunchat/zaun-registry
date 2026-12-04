//! What a listing declares about the bot: its slash commands and why it asks for each
//! permission. The publisher writes these; nothing checks them against the running bot.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::bits::Permissions;

use super::checked::{checked_string, string_schema};
use super::limits::{COMMAND_DESCRIPTION, COMMAND_OPTIONS_MAX};
use super::list::{Distinct, Set};
use super::names::CommandName;
use super::text::Text;

/// A declared command or option description.
pub type Description = Text<{ COMMAND_DESCRIPTION.0 }, { COMMAND_DESCRIPTION.1 }>;

/// A slash command the publisher says the bot registers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclaredCommand {
    /// The name, without `/`.
    pub name: CommandName,
    /// What it does.
    pub description: Description,
    /// Its options, in order.
    #[serde(default, skip_serializing_if = "Set::is_empty")]
    pub options: Set<DeclaredOption, 0, COMMAND_OPTIONS_MAX>,
}

/// One option of a declared command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclaredOption {
    /// The name.
    pub name: CommandName,
    /// What it is for.
    pub description: Description,
    /// Whether the command needs it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
}

impl Distinct for DeclaredCommand {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.name.to_string()]
    }
}

impl Distinct for DeclaredOption {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.name.to_string()]
    }
}

/// The capability names a `why` key may use; permission names (`SEND_MESSAGES`) are the rest.
pub const CAPABILITY_NAMES: [&str; 10] = [
    "message_content",
    "members",
    "presence",
    "timers",
    "attachments",
    "voice",
    "dms",
    "storage_bytes",
    "network",
    "local_network",
];

checked_string!(
    /// A `why` key: a capability name (`network`) or a permission name (`SEND_MESSAGES`).
    WhyKey,
    |t| {
        let ok = CAPABILITY_NAMES.contains(&t) || Permissions::from_name(t).is_some();
        ok.then_some(())
            .ok_or_else(|| "use a capability name or an upper-case permission name".to_owned())
    },
    string_schema("Capability or permission name.", Some("^([a-z_]+|[A-Z_]+)$"), 3, 32)
);

impl PartialOrd for WhyKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for WhyKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}
