//! Layout component kinds of a preview. Pictures are listing-relative paths where the wire
//! format names attachments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{
    COMPONENTS_TOTAL, MEDIA_GALLERY_ITEMS, SECTION_TEXTS, TEXT_DISPLAY_TOTAL,
};

use super::component::PreviewComponent;
use super::message::Color;
use crate::spec::bounded::Bounded;
use crate::spec::list::List;
use crate::spec::path::MediaPath;
use crate::spec::text::{Markdown, Text};

/// Alt text of a picture.
type AltText = Text<1, 1024>;

/// Type 9: 1–3 text displays with a button or thumbnail beside them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The text displays.
    pub components: List<PreviewComponent, { SECTION_TEXTS.0 }, { SECTION_TEXTS.1 }>,
    /// A button or a thumbnail.
    pub accessory: Box<PreviewComponent>,
}

/// Type 10: Markdown text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextDisplay {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// Restricted Markdown.
    pub content: Markdown<1, TEXT_DISPLAY_TOTAL>,
}

/// Type 11: a small picture, only as a section's accessory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Thumbnail {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The picture.
    pub media: MediaPath,
    /// Alt text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<AltText>,
    /// Blurred until clicked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoiler: bool,
}

/// One picture of a media gallery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MediaItem {
    /// The picture.
    pub media: MediaPath,
    /// Alt text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<AltText>,
    /// Blurred until clicked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoiler: bool,
}

/// Type 12: 1–10 pictures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MediaGallery {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The pictures.
    pub items: List<MediaItem, { MEDIA_GALLERY_ITEMS.0 }, { MEDIA_GALLERY_ITEMS.1 }>,
}

/// Type 14: space or a line between components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Separator {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// Draws a line; default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<bool>,
    /// 1 small, 2 large.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<Bounded<1, 2>>,
}

/// Type 17: a box around types 1, 9, 10, 12 and 14.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Container {
    /// Unique in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// What it holds.
    pub components: List<PreviewComponent, 1, COMPONENTS_TOTAL>,
    /// The side colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<Color>,
    /// Blurred until clicked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoiler: bool,
}
