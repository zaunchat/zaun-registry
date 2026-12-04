//! Modal-only component kinds of a preview: the label around an input, and choice inputs.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{CHECKBOX_OPTIONS, LABEL_TEXT, RADIO_OPTIONS};

use super::component::PreviewComponent;
use super::select::{Choices, SelectOption};
use crate::spec::list::List;
use crate::spec::names::CustomId;
use crate::spec::text::Text;

/// Type 18: a modal field's label around one input (3, 4, 5–8, 21, 22 or 23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// Unique in the modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The label.
    pub label: Text<1, { LABEL_TEXT.0 }>,
    /// A second line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text<1, { LABEL_TEXT.1 }>>,
    /// The input.
    pub component: Box<PreviewComponent>,
}

/// Type 21: one choice, in a modal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RadioGroup {
    /// Unique in the modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `submit` step names.
    pub custom_id: CustomId,
    /// The choices.
    pub options: List<SelectOption, { RADIO_OPTIONS.0 }, { RADIO_OPTIONS.1 }>,
    /// Default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

/// Type 22: several choices, in a modal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckboxGroup {
    /// Unique in the modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `submit` step names.
    pub custom_id: CustomId,
    /// The choices.
    pub options: List<SelectOption, { CHECKBOX_OPTIONS.0 }, { CHECKBOX_OPTIONS.1 }>,
    /// Fewest choices, default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<Choices>,
    /// Most choices, default all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<Choices>,
    /// Default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

/// Type 23: one yes/no box, in a modal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Checkbox {
    /// Unique in the modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What a `submit` step names.
    pub custom_id: CustomId,
    /// Checked initially.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
}
