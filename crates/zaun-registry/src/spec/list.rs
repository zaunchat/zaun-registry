//! Lists with a count range, checked while parsing. [`Set`] also refuses two entries that
//! name the same thing (the same key id twice, once active and once revoked, for example).

use std::borrow::Cow;
use std::collections::HashSet;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize};

/// What makes an entry of a [`Set`] the same as another: each returned key must be unique
/// across the list.
pub trait Distinct {
    /// The identifying keys of this entry.
    fn distinct_keys(&self) -> Vec<String>;
}

/// Declares a list newtype over `Vec<T>` with `MIN..=MAX` entries.
macro_rules! list_type {
    ($(#[$doc:meta])* $name:ident, [$($bound:tt)*], $check:expr, $unique:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
        #[serde(transparent)]
        pub struct $name<T, const MIN: usize, const MAX: usize>(Vec<T>);

        impl<T, const MIN: usize, const MAX: usize> $name<T, MIN, MAX> {
            /// Whether the list is empty (for `skip_serializing_if`).
            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }

            /// The entries.
            #[must_use]
            pub fn into_vec(self) -> Vec<T> {
                self.0
            }
        }

        impl<T, const MIN: usize, const MAX: usize> Default for $name<T, MIN, MAX> {
            /// The empty list; only valid where `MIN` is 0.
            fn default() -> Self {
                Self(Vec::new())
            }
        }

        impl<T: $($bound +)* Sized, const MIN: usize, const MAX: usize> TryFrom<Vec<T>> for $name<T, MIN, MAX> {
            type Error = String;
            fn try_from(items: Vec<T>) -> Result<Self, String> {
                if !(MIN..=MAX).contains(&items.len()) {
                    return Err(format!("use {MIN}-{MAX} entries (this has {})", items.len()));
                }
                let check: fn(&[T]) -> Result<(), String> = $check;
                check(&items)?;
                Ok(Self(items))
            }
        }

        impl<'de, T: Deserialize<'de> + $($bound +)* Sized, const MIN: usize, const MAX: usize> Deserialize<'de>
            for $name<T, MIN, MAX>
        {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Self::try_from(Vec::<T>::deserialize(d)?).map_err(serde::de::Error::custom)
            }
        }

        impl<T, const MIN: usize, const MAX: usize> std::ops::Deref for $name<T, MIN, MAX> {
            type Target = [T];
            fn deref(&self) -> &[T] {
                &self.0
            }
        }

        impl<'a, T, const MIN: usize, const MAX: usize> IntoIterator for &'a $name<T, MIN, MAX> {
            type Item = &'a T;
            type IntoIter = std::slice::Iter<'a, T>;
            fn into_iter(self) -> Self::IntoIter {
                self.0.iter()
            }
        }

        impl<T: JsonSchema, const MIN: usize, const MAX: usize> JsonSchema for $name<T, MIN, MAX> {
            fn inline_schema() -> bool {
                true
            }
            fn schema_name() -> Cow<'static, str> {
                format!("{}{MIN}to{MAX}_{}", stringify!($name), T::schema_name()).into()
            }
            fn json_schema(generator: &mut SchemaGenerator) -> Schema {
                let mut schema = schemars::json_schema!({
                    "type": "array",
                    "items": generator.subschema_for::<T>(),
                    "minItems": MIN,
                    "maxItems": MAX,
                });
                if $unique {
                    schema.insert("uniqueItems".to_owned(), true.into());
                }
                schema
            }
        }
    };
}

list_type!(
    /// A list of `MIN..=MAX` entries.
    List,
    [],
    |_| Ok(()),
    false
);

list_type!(
    /// A list of `MIN..=MAX` entries, no two sharing a [`Distinct`] key.
    Set,
    [Distinct],
    unique,
    true
);

fn unique<T: Distinct>(items: &[T]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for key in items.iter().flat_map(Distinct::distinct_keys) {
        if !seen.insert(key.clone()) {
            return Err(format!("`{key}` appears twice"));
        }
    }
    Ok(())
}

/// Implements [`Distinct`] for types whose `Display` text is their identity.
macro_rules! distinct_by_display {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::spec::Distinct for $ty {
            fn distinct_keys(&self) -> Vec<String> {
                vec![self.to_string()]
            }
        })*
    };
}

pub(crate) use distinct_by_display;
