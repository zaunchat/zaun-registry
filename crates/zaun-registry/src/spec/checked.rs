//! A macro for string newtypes that check their text when they are made or parsed.

/// Declares `pub struct $name(String)` that only holds text accepted by `$check`
/// (`fn(&str) -> Result<(), String>`), with serde (as a string), `Display`, `FromStr`,
/// `as_str` and a JSON Schema built by `$schema` (a `serde_json::Value`).
macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $check:expr, $schema:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// The text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = String;
            fn try_from(text: String) -> Result<Self, String> {
                let check: fn(&str) -> Result<(), String> = $check;
                check(&text).map_err(|why| format!("invalid {}: {why}", stringify!($name)))?;
                Ok(Self(text))
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, String> {
                Self::try_from(text.to_owned())
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }
            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                let value: serde_json::Value = $schema;
                schemars::Schema::try_from(value).unwrap_or_default()
            }
        }
    };
}

pub(crate) use checked_string;

/// `{"type": "string", "pattern": …, "minLength": …, "maxLength": …, "description": …}`.
pub(crate) fn string_schema(
    description: &str,
    pattern: Option<&str>,
    min: usize,
    max: usize,
) -> serde_json::Value {
    let mut schema = serde_json::json!({
        "type": "string",
        "description": description,
        "minLength": min,
        "maxLength": max,
    });
    if let (Some(pattern), Some(map)) = (pattern, schema.as_object_mut()) {
        map.insert("pattern".to_owned(), pattern.into());
    }
    schema
}
