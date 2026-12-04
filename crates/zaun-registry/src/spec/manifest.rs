//! A release's manifest as a catalog carries it: the JSON exactly as the registry read it
//! from the package, plus the host's manifest type parsed from it. Keeping the JSON means a
//! member this build does not know is never silently dropped.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use zaun_community_protocol::command::object::Manifest;
use zaun_community_protocol::limits::{BOT_DESCRIPTION_MAX, DISPLAY_NAME};

use super::text::{Markdown, Name};

/// Checks the text a client displays from a manifest: `name` is a [`Name`] of the host's
/// display-name length and `description` restricted [`Markdown`]. The host's manifest
/// validation checks only their lengths.
///
/// # Errors
/// What is wrong with which field.
pub fn check_display_text(manifest: &Manifest) -> Result<(), String> {
    Name::<{ DISPLAY_NAME.0 }, { DISPLAY_NAME.1 }>::try_from(manifest.name.clone())
        .map_err(|e| format!("manifest.name: {e}"))?;
    if let Some(d) = &manifest.description {
        Markdown::<0, BOT_DESCRIPTION_MAX>::try_from(d.clone())
            .map_err(|e| format!("manifest.description: {e}"))?;
    }
    Ok(())
}

/// A manifest with its original JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseManifest {
    json: Value,
    parsed: Manifest,
}

impl ReleaseManifest {
    /// Parses manifest JSON with the host's manifest type, keeping the JSON.
    ///
    /// # Errors
    /// When the JSON is not an object of the manifest's shape.
    pub fn from_json(json: Value) -> Result<Self, String> {
        let parsed = serde_json::from_value(json.clone()).map_err(|e| e.to_string())?;
        Ok(Self { json, parsed })
    }

    /// The parsed manifest.
    #[must_use]
    pub const fn manifest(&self) -> &Manifest {
        &self.parsed
    }

    /// The JSON as read.
    #[must_use]
    pub const fn json(&self) -> &Value {
        &self.json
    }

    /// Members of the JSON that the host's manifest type does not define, as dotted paths
    /// (`capabilities.new_cap`). Registry CI refuses a package whose manifest has any; a
    /// client does not offer a release whose manifest has any.
    #[must_use]
    pub fn unknown_members(&self) -> Vec<String> {
        let known = serde_json::to_value(&self.parsed).unwrap_or(Value::Null);
        let mut out = Vec::new();
        unknown(&self.json, &known, "", &mut out);
        out
    }
}

/// Paths in `original` that `known` lacks. Objects are compared as key subsets, so the
/// defaults the manifest type writes back never count.
fn unknown(original: &Value, known: &Value, at: &str, out: &mut Vec<String>) {
    let (Value::Object(have), Value::Object(knows)) = (original, known) else {
        return;
    };
    for (key, value) in have {
        let path = if at.is_empty() {
            key.clone()
        } else {
            format!("{at}.{key}")
        };
        match knows.get(key) {
            Some(inner) => unknown(value, inner, &path, out),
            None => out.push(path),
        }
    }
}

impl Serialize for ReleaseManifest {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.json.serialize(s)
    }
}

impl<'de> Deserialize<'de> for ReleaseManifest {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::from_json(Value::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for ReleaseManifest {
    fn schema_name() -> Cow<'static, str> {
        "ReleaseManifest".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "type": "object",
            "required": ["app_id", "version", "name"],
            "description": "The verified bot manifest JSON, as the registry read it from the package. The host's manifest rules apply."
        })
    }
}
