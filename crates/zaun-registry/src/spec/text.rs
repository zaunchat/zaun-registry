//! Bounded publisher text. Every free-text field uses one of these types, so a file that
//! parses already has NFC text of the right length with no control, bidirectional or
//! invisible characters.

mod rules;

use rules::{Class, check};

/// Declares a text newtype with `MIN..=MAX` scalars checked against `$class`.
macro_rules! text_type {
    ($(#[$doc:meta])* $name:ident, $class:expr, $what:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name<const MIN: usize, const MAX: usize>(String);

        impl<const MIN: usize, const MAX: usize> $name<MIN, MAX> {
            /// The text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl<const MIN: usize, const MAX: usize> TryFrom<String> for $name<MIN, MAX> {
            type Error = String;
            fn try_from(text: String) -> Result<Self, String> {
                check(&text, $class, MIN, MAX)?;
                Ok(Self(text))
            }
        }

        impl<const MIN: usize, const MAX: usize> std::str::FromStr for $name<MIN, MAX> {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, String> {
                Self::try_from(text.to_owned())
            }
        }

        impl<const MIN: usize, const MAX: usize> From<$name<MIN, MAX>> for String {
            fn from(value: $name<MIN, MAX>) -> Self {
                value.0
            }
        }

        impl<const MIN: usize, const MAX: usize> std::ops::Deref for $name<MIN, MAX> {
            type Target = str;
            fn deref(&self) -> &str {
                &self.0
            }
        }

        impl<const MIN: usize, const MAX: usize> std::fmt::Display for $name<MIN, MAX> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl<const MIN: usize, const MAX: usize> schemars::JsonSchema for $name<MIN, MAX> {
            fn inline_schema() -> bool {
                true
            }
            fn schema_name() -> std::borrow::Cow<'static, str> {
                format!("{}{MIN}to{MAX}", stringify!($name)).into()
            }
            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "string",
                    "minLength": MIN,
                    "maxLength": MAX,
                    "description": $what,
                })
            }
        }
    };
}

text_type!(
    /// A name or title: one line, NFC, no control, bidirectional or invisible characters, no
    /// leading or trailing space.
    Name,
    Class::Name,
    "Name: one line, NFC, no control, bidirectional or invisible characters."
);

text_type!(
    /// One line of prose. As [`Name`], but ZWNJ, ZWJ and variation selectors are allowed,
    /// because some scripts and emoji need them.
    Text,
    Class::Line,
    "One line of text: NFC, no control, bidirectional or invisible characters."
);

text_type!(
    /// Several lines: as [`Text`], plus line breaks and tabs. Clients render it with the
    /// restricted Markdown profile of the specification.
    Markdown,
    Class::Lines,
    "Restricted Markdown: NFC, no bidirectional or invisible characters."
);
