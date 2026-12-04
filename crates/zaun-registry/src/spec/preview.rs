//! `bots/<app_id>/previews/<name>.json`: a scripted conversation that shows what a bot does.
//! The publisher writes it; the marketplace plays it back and labels it as scripted. Nothing
//! runs the bot, and nothing a preview names is ever fetched or opened.

mod component;
mod flags;
mod kinds;
mod layout;
mod message;
mod modal;
mod select;

pub use component::PreviewComponent;
pub use flags::{FLAG_COMPONENTS_V2, FLAG_EPHEMERAL, MessageFlags};
pub use kinds::{ActionRow, Button};
pub use layout::{Container, MediaGallery, MediaItem, Section, Separator, TextDisplay, Thumbnail};
pub use message::{
    Color, PreviewEmbed, PreviewEmbedAuthor, PreviewEmbedField, PreviewEmbedFooter, PreviewMessage,
};
pub use modal::{Checkbox, CheckboxGroup, Label, RadioGroup};
pub use select::{EntitySelect, SelectOption, StringSelect, TextInput};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use zaun_community_protocol::limits::{
    MODAL_ITEMS, MODAL_TITLE, SELECT_OPTION_TEXT, SELECT_OPTIONS,
};

use super::bounded::SpecVersion;
use super::limits::{PREVIEW_INPUT_MAX, PREVIEW_STEPS, PREVIEW_TITLE};
use super::list::List;
use super::names::{CommandName, CustomId};
use super::text::{Markdown, Text};

/// A Unicode emoji, 1–16 characters.
pub type Emoji = Text<1, 16>;

/// A preview file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    /// Specification version; `1`.
    pub spec: SpecVersion,
    /// What the preview shows.
    pub title: Text<{ PREVIEW_TITLE.0 }, { PREVIEW_TITLE.1 }>,
    /// The steps, played in order.
    pub steps: List<Step, { PREVIEW_STEPS.0 }, { PREVIEW_STEPS.1 }>,
}

/// One step. "You" are the person trying the bot; the bot's name and picture come from its
/// manifest and listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// You run a slash command.
    Invoke {
        /// The command, without `/`.
        command: CommandName,
        /// The options you fill in, in order.
        #[serde(default, skip_serializing_if = "List::is_empty")]
        options: List<InvokeOption, 0, 25>,
    },
    /// You send a message.
    UserMessage {
        /// The text.
        content: Markdown<1, PREVIEW_INPUT_MAX>,
    },
    /// The bot sends a message, or updates its last one.
    BotMessage {
        /// The message.
        message: PreviewMessage,
        /// Replace the bot's last message instead of sending a new one.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        replace: bool,
    },
    /// You click a button of the bot's last message.
    Click {
        /// The button's `custom_id`.
        custom_id: CustomId,
    },
    /// You choose in a select of the bot's last message.
    Select {
        /// The select's `custom_id`.
        custom_id: CustomId,
        /// The chosen option values (for entity selects, the names shown).
        values: List<Text<1, SELECT_OPTION_TEXT>, 1, SELECT_OPTIONS>,
    },
    /// The bot opens a modal.
    Modal {
        /// The modal.
        modal: PreviewModal,
    },
    /// You submit the open modal.
    Submit {
        /// What you entered, by input `custom_id`.
        #[serde(default, skip_serializing_if = "List::is_empty")]
        values: List<SubmittedValue, 0, { MODAL_ITEMS.1 }>,
    },
}

/// One option of an `invoke` step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InvokeOption {
    /// The option name.
    pub name: CommandName,
    /// The value as shown.
    pub value: Text<1, PREVIEW_INPUT_MAX>,
}

/// A modal the bot opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewModal {
    /// The modal's id.
    pub custom_id: CustomId,
    /// Its title.
    pub title: Text<{ MODAL_TITLE.0 }, { MODAL_TITLE.1 }>,
    /// Labels and text displays.
    pub components: List<PreviewComponent, { MODAL_ITEMS.0 }, { MODAL_ITEMS.1 }>,
}

/// One input of a `submit` step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubmittedValue {
    /// The input's `custom_id`.
    pub custom_id: CustomId,
    /// What you entered, as shown.
    pub value: Markdown<0, PREVIEW_INPUT_MAX>,
}
