//! A bot message in a preview: content, embeds and components in the message wire shapes,
//! with pictures as listing-relative paths. Links are shown, never opened or fetched.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{
    COMPONENTS_TOTAL, EMBED_AUTHOR_NAME, EMBED_DESCRIPTION, EMBED_FIELD_NAME, EMBED_FIELD_VALUE,
    EMBED_FIELDS, EMBED_FOOTER_TEXT, EMBED_TITLE, EMBEDS_PER_MESSAGE, MESSAGE_CONTENT,
};

use super::component::PreviewComponent;
use super::flags::MessageFlags;
use crate::spec::bounded::Bounded;
use crate::spec::link::HttpsUrl;
use crate::spec::list::List;
use crate::spec::path::MediaPath;
use crate::spec::text::{Markdown, Text};

/// A colour, `0x000000`–`0xFFFFFF`.
pub type Color = Bounded<0, 0x00ff_ffff>;

/// A message the bot sends.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewMessage {
    /// Restricted Markdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Markdown<{ MESSAGE_CONTENT.0 }, { MESSAGE_CONTENT.1 }>>,
    /// Embeds.
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub embeds: List<PreviewEmbed, 0, EMBEDS_PER_MESSAGE>,
    /// Components (at most 40 counting nested ones).
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub components: List<PreviewComponent, 0, COMPONENTS_TOTAL>,
    /// Only [`super::FLAG_EPHEMERAL`] and [`super::FLAG_COMPONENTS_V2`].
    #[serde(default, skip_serializing_if = "MessageFlags::is_empty")]
    pub flags: MessageFlags,
}

/// An embed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewEmbed {
    /// The title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Text<{ EMBED_TITLE.0 }, { EMBED_TITLE.1 }>>,
    /// Restricted Markdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Markdown<{ EMBED_DESCRIPTION.0 }, { EMBED_DESCRIPTION.1 }>>,
    /// The title's link; needs a title. Shown, never opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<HttpsUrl>,
    /// The side colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// A time it shows, ms since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<u64>,
    /// The author line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<PreviewEmbedAuthor>,
    /// The footer line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<PreviewEmbedFooter>,
    /// The large picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<MediaPath>,
    /// The small picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<MediaPath>,
    /// Fields, in order.
    #[serde(default, skip_serializing_if = "List::is_empty")]
    pub fields: List<PreviewEmbedField, 0, EMBED_FIELDS>,
}

/// `author` of an embed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewEmbedAuthor {
    /// The name.
    pub name: Text<{ EMBED_AUTHOR_NAME.0 }, { EMBED_AUTHOR_NAME.1 }>,
    /// The name's link. Shown, never opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<HttpsUrl>,
    /// A small picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<MediaPath>,
}

/// `footer` of an embed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewEmbedFooter {
    /// The text.
    pub text: Text<{ EMBED_FOOTER_TEXT.0 }, { EMBED_FOOTER_TEXT.1 }>,
    /// A small picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<MediaPath>,
}

/// One field of an embed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewEmbedField {
    /// The name.
    pub name: Text<{ EMBED_FIELD_NAME.0 }, { EMBED_FIELD_NAME.1 }>,
    /// Restricted Markdown.
    pub value: Markdown<{ EMBED_FIELD_VALUE.0 }, { EMBED_FIELD_VALUE.1 }>,
    /// Shown beside neighbouring inline fields.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline: bool,
}
