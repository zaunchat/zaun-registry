//! One preview component: a JSON object whose numeric `type` selects its kind, as on the
//! message wire. Files (13) and file uploads (19) are not available in previews.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::{DeserializeOwned, Error as _};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use super::kinds::{ActionRow, Button};
use super::layout::{Container, MediaGallery, Section, Separator, TextDisplay, Thumbnail};
use super::modal::{Checkbox, CheckboxGroup, Label, RadioGroup};
use super::select::{EntitySelect, StringSelect, TextInput};

/// Declares the enum, its `type` numbers and its JSON in one place.
macro_rules! components {
    ($($(#[$doc:meta])* $variant:ident($kind:ty) = $n:literal,)*) => {
        /// A component of a preview message or modal.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum PreviewComponent {
            $($(#[$doc])* $variant($kind),)*
        }

        impl PreviewComponent {
            /// The wire `type` number.
            #[must_use]
            pub const fn kind(&self) -> u8 {
                match self {
                    $(Self::$variant(_) => $n,)*
                }
            }

            fn fields(&self) -> Result<Value, serde_json::Error> {
                match self {
                    $(Self::$variant(c) => serde_json::to_value(c),)*
                }
            }

            fn from_fields<E: serde::de::Error>(n: u64, value: Value) -> Result<Self, E> {
                match n {
                    $($n => Ok(Self::$variant(kind(value)?)),)*
                    other => Err(E::custom(format!(
                        "component type {other} is not available in previews"
                    ))),
                }
            }

            fn variant_schemas(generator: &mut SchemaGenerator) -> Vec<Value> {
                vec![$(tagged(<$kind>::json_schema(generator), $n),)*]
            }
        }
    };
}

components! {
    /// 1.
    ActionRow(ActionRow) = 1,
    /// 2.
    Button(Button) = 2,
    /// 3.
    StringSelect(StringSelect) = 3,
    /// 4: modal only.
    TextInput(TextInput) = 4,
    /// 5.
    UserSelect(EntitySelect) = 5,
    /// 6.
    RoleSelect(EntitySelect) = 6,
    /// 7.
    MentionableSelect(EntitySelect) = 7,
    /// 8.
    ChannelSelect(EntitySelect) = 8,
    /// 9.
    Section(Section) = 9,
    /// 10.
    TextDisplay(TextDisplay) = 10,
    /// 11.
    Thumbnail(Thumbnail) = 11,
    /// 12.
    MediaGallery(MediaGallery) = 12,
    /// 14.
    Separator(Separator) = 14,
    /// 17.
    Container(Container) = 17,
    /// 18: modal only.
    Label(Label) = 18,
    /// 21: modal only.
    RadioGroup(RadioGroup) = 21,
    /// 22: modal only.
    CheckboxGroup(CheckboxGroup) = 22,
    /// 23: modal only.
    Checkbox(Checkbox) = 23,
}

fn kind<T: DeserializeOwned, E: serde::de::Error>(value: Value) -> Result<T, E> {
    serde_json::from_value(value).map_err(E::custom)
}

/// A kind's object schema with `type: {const: n}` added to its properties and required list.
fn tagged(schema: Schema, n: u8) -> Value {
    let mut value = schema.to_value();
    if let Some(map) = value.as_object_mut() {
        let props = map
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(props) = props.as_object_mut() {
            props.insert("type".to_owned(), serde_json::json!({ "const": n }));
        }
        let required = map
            .entry("required")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(required) = required.as_array_mut() {
            required.insert(0, Value::from("type"));
        }
    }
    value
}

impl Serialize for PreviewComponent {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Value::Object(fields) = self.fields().map_err(S::Error::custom)? else {
            return Err(S::Error::custom("a component is an object"));
        };
        let mut out = Map::with_capacity(fields.len() + 1);
        out.insert("type".to_owned(), Value::from(self.kind()));
        out.extend(fields);
        out.serialize(s)
    }
}

impl<'de> Deserialize<'de> for PreviewComponent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut value = Value::deserialize(d)?;
        let Some(fields) = value.as_object_mut() else {
            return Err(D::Error::custom("a component is an object"));
        };
        let n = fields
            .remove("type")
            .and_then(|t| t.as_u64())
            .ok_or_else(|| D::Error::custom("a component needs a numeric type"))?;
        Self::from_fields(n, value)
    }
}

impl JsonSchema for PreviewComponent {
    fn schema_name() -> Cow<'static, str> {
        "PreviewComponent".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "description": "A component, selected by its numeric `type`.",
            "oneOf": Self::variant_schemas(generator),
        })
    }
}
