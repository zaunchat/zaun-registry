//! Selects and text inputs of a preview. Field names and limits are the message wire
//! format's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{
    SELECT_OPTION_TEXT, SELECT_OPTIONS, SELECT_PLACEHOLDER_MAX, TEXT_INPUT_MAX,
    TEXT_INPUT_PLACEHOLDER_MAX,
};

use super::Emoji;
use crate::spec::bounded::Bounded;
use crate::spec::list::List;
use crate::spec::names::CustomId;
use crate::spec::text::{Markdown, Text};

/// How many choices a select allows, 0–25.
pub type Choices = Bounded<0, 25>;
/// A text input's length bound, 0–4000.
pub type InputLength = Bounded<0, { TEXT_INPUT_MAX as u64 }>;
/// Text of a select option.
type OptionText = Text<1, SELECT_OPTION_TEXT>;

/// One option of a string select, radio group or checkbox group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SelectOption {
    /// What the reader sees.
    pub label: OptionText,
    /// What the bot receives; what a `select` step names.
    pub value: OptionText,
    /// A second line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<OptionText>,
    /// A Unicode emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<Emoji>,
    /// Selected initially.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
}

/// Type 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StringSelect {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `select` step names.
    pub custom_id: CustomId,
    /// The choices.
    pub options: List<SelectOption, 1, SELECT_OPTIONS>,
    /// Shown while nothing is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Text<1, SELECT_PLACEHOLDER_MAX>>,
    /// Fewest choices, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<Choices>,
    /// Most choices, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<Choices>,
    /// Modal only; default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Shown but not usable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

/// Types 5–8: user, role, mentionable and channel selects. A preview shows only the
/// placeholder; it has no members, roles or channels to offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntitySelect {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `select` step names.
    pub custom_id: CustomId,
    /// Shown while nothing is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Text<1, SELECT_PLACEHOLDER_MAX>>,
    /// Fewest choices, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<Choices>,
    /// Most choices, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<Choices>,
    /// Modal only; default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Shown but not usable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

/// Type 4: modal only, inside a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextInput {
    /// Unique in the modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `submit` step names.
    pub custom_id: CustomId,
    /// 1 one line, 2 several lines.
    pub style: Bounded<1, 2>,
    /// Fewest characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<InputLength>,
    /// Most characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<InputLength>,
    /// Default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Prefilled text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Markdown<0, { TEXT_INPUT_MAX as usize }>>,
    /// Shown while empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Text<1, TEXT_INPUT_PLACEHOLDER_MAX>>,
}
