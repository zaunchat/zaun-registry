//! Action rows and buttons of a preview. Field names and limits are the message wire
//! format's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{BUTTON_LABEL_MAX, COMPONENT_ROW_BUTTONS};

use super::Emoji;
use super::component::PreviewComponent;
use crate::spec::bounded::Bounded;
use crate::spec::link::HttpsUrl;
use crate::spec::list::List;
use crate::spec::names::CustomId;
use crate::spec::text::Text;

/// Type 1: a row of 1–5 buttons or one select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionRow {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The buttons or the select.
    pub components: List<PreviewComponent, 1, COMPONENT_ROW_BUTTONS>,
}

/// Type 2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Button {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// 1 primary, 2 secondary, 3 success, 4 danger, 5 link.
    pub style: Bounded<1, 5>,
    /// The text on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Text<1, BUTTON_LABEL_MAX>>,
    /// A Unicode emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<Emoji>,
    /// Styles 1–4: what a `click` step names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<CustomId>,
    /// Style 5: the link. The preview shows its host and never opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<HttpsUrl>,
    /// Shown but not clickable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}
