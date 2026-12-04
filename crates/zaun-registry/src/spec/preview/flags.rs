//! Message flags a preview may set.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};

/// Message flag: only you can see it.
pub const FLAG_EPHEMERAL: u32 = 64;
/// Message flag: components are the whole message (layout kinds allowed).
pub const FLAG_COMPONENTS_V2: u32 = 32_768;

/// Message flags: any combination of [`FLAG_EPHEMERAL`] and [`FLAG_COMPONENTS_V2`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct MessageFlags(u32);

impl MessageFlags {
    /// Whether a flag is set.
    #[must_use]
    pub const fn has(self, flag: u32) -> bool {
        self.0 & flag == flag
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.0 == 0
    }
}

impl TryFrom<u32> for MessageFlags {
    type Error = String;
    fn try_from(n: u32) -> Result<Self, String> {
        if n & !(FLAG_EPHEMERAL | FLAG_COMPONENTS_V2) == 0 {
            Ok(Self(n))
        } else {
            Err("a preview may only set flags 64 and 32768".to_owned())
        }
    }
}

impl From<MessageFlags> for u32 {
    fn from(flags: MessageFlags) -> Self {
        flags.0
    }
}

impl JsonSchema for MessageFlags {
    fn schema_name() -> Cow<'static, str> {
        "MessageFlags".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "enum": [0, 64, 32768, 32832] })
    }
}
