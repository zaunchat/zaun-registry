//! The `--source` and `--kind` arguments of `zreg aggregate`: which catalogs to read, the key
//! each is pinned to, and what the operator says each one is.

use std::collections::BTreeMap;

use zaun_registry::spec::{Origin, RegistryKey};

use crate::fail::Fail;
use crate::input::Source;
use crate::keyarg::registry_key;

/// One `--source NAME=CATALOG#KEY`, with its `--kind` label.
#[derive(Debug)]
pub struct SourceArg {
    /// The operator's short name for it (`official`, `community`, `acme`).
    pub name: String,
    /// Where `catalog.json` is; its signature, histories and files sit next to it.
    pub catalog: Source,
    /// The pinned registry key.
    pub key: RegistryKey,
    /// What the operator labelled it: official, community or (by default) third party.
    pub label: Origin,
}

/// Whether `name` is a source name: 1–32 of `a-z`, `0-9` and `-`, starting with a letter or
/// digit. Names become parts of page slugs, so they stay plain.
fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn split_named<'a>(text: &'a str, flag: &str, form: &str) -> Result<(&'a str, &'a str), Fail> {
    let (name, rest) = text
        .split_once('=')
        .ok_or_else(|| Fail::usage(format!("{flag} {text:?}: use {form}")))?;
    if !valid_name(name) {
        return Err(Fail::usage(format!(
            "{flag} {text:?}: the name must be 1-32 of a-z, 0-9 and -"
        )));
    }
    Ok((name, rest))
}

fn parse_label(text: &str) -> Result<(String, Origin), Fail> {
    let (name, kind) = split_named(text, "--kind", "NAME=official|community|third_party")?;
    let label = match kind {
        "official" => Origin::Official,
        "community" => Origin::Community,
        "third_party" | "third-party" => Origin::ThirdParty,
        _ => {
            return Err(Fail::usage(format!(
                "--kind {text:?}: the kind must be official, community or third_party"
            )));
        }
    };
    Ok((name.to_owned(), label))
}

/// Reads every `--source` and `--kind`. A source without `--kind` is third party.
///
/// # Errors
/// A usage error for a malformed argument, a repeated name, a `--kind` naming no source, two
/// sources labelled official (or community), two sources pinned to the same key, or a key
/// that cannot be read.
pub fn parse(sources: &[String], kinds: &[String]) -> Result<Vec<SourceArg>, Fail> {
    let mut labels = BTreeMap::new();
    for text in kinds {
        let (name, label) = parse_label(text)?;
        if labels.insert(name.clone(), label).is_some() {
            return Err(Fail::usage(format!("--kind {name} is given twice")));
        }
    }
    let mut out: Vec<SourceArg> = Vec::new();
    for text in sources {
        let (name, rest) = split_named(text, "--source", "NAME=CATALOG#KEY")?;
        let (catalog, key) = rest.rsplit_once('#').ok_or_else(|| {
            Fail::usage(format!(
                "--source {name}: add the pinned key after #, like {name}=catalog.json#registry.key.pub"
            ))
        })?;
        if out.iter().any(|s| s.name == name) {
            return Err(Fail::usage(format!("--source {name} is given twice")));
        }
        let key = registry_key(key)
            .map_err(|d| Fail::usage(format!("--source {name}: {}; {}", d.message, d.hint)))?;
        if let Some(other) = out.iter().find(|s| s.key.id() == key.id()) {
            return Err(Fail::usage(format!(
                "--source {name} and --source {} are pinned to the same key; each registry has its own key",
                other.name
            )));
        }
        out.push(SourceArg {
            name: name.to_owned(),
            catalog: Source::parse(catalog)?,
            key,
            label: labels.remove(name).unwrap_or(Origin::ThirdParty),
        });
    }
    if let Some(name) = labels.keys().next() {
        return Err(Fail::usage(format!("--kind {name} names no --source")));
    }
    for one in [Origin::Official, Origin::Community] {
        if out.iter().filter(|s| s.label == one).count() > 1 {
            return Err(Fail::usage(format!(
                "only one source may be labelled {}",
                kind_name(one)
            )));
        }
    }
    Ok(out)
}

/// `official`, `community`, `third_party` or `direct`.
pub const fn kind_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Official => "official",
        Origin::Community => "community",
        Origin::ThirdParty => "third_party",
        Origin::Direct => "direct",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[test]
    fn names_are_plain() {
        assert!(valid_name("official"));
        assert!(valid_name("acme-2"));
        for bad in ["", "-x", "Acme", "a/b", "a.b", &"x".repeat(33)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn labels_are_checked() {
        assert!(parse_label("official=official").is_ok());
        assert!(parse_label("x=verified").is_err());
        assert!(parse_label("noequals").is_err());
        let err = parse(&[], &["ghost=official".to_owned()]).unwrap_err();
        assert!(err.0.contains("names no --source"), "{err}");
        let err = parse(&["x=catalog.json".to_owned()], &[]).unwrap_err();
        assert!(err.0.contains("add the pinned key"), "{err}");
    }
}
