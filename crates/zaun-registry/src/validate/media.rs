//! A bot's pictures and previews: every file the listing or a preview names exists in the
//! bot's own directory and passes its checks.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::error::{Diagnostic, ErrorCode};
use crate::media::{MediaRole, inspect_image};
use crate::repo::{BotDir, RepoState};
use crate::spec::{Listing, MediaPath, Preview};

/// Picture paths a preview shows (embed images and icons, thumbnails, gallery items).
#[must_use]
pub(crate) fn preview_pictures(preview: &Preview) -> BTreeSet<String> {
    fn walk(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::Object(map) => {
                for (key, value) in map {
                    match value {
                        Value::String(s)
                            if matches!(key.as_str(), "image" | "thumbnail" | "icon" | "media")
                                && s.parse::<MediaPath>().is_ok() =>
                        {
                            out.insert(s.clone());
                        }
                        other => walk(other, out),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk(
        &serde_json::to_value(preview).unwrap_or(Value::Null),
        &mut out,
    );
    out
}

/// Every file of the bot a catalog publishes, relative to its directory: `README.md`, the
/// icon, screenshots, listed previews and the pictures those previews show.
#[must_use]
pub fn published_files(bot: &BotDir, listing: &Listing) -> BTreeSet<String> {
    let mut out = BTreeSet::from(["README.md".to_owned()]);
    out.extend(listing.icon.iter().map(ToString::to_string));
    out.extend(listing.screenshots.iter().map(|s| s.path.to_string()));
    for path in &listing.previews {
        out.insert(path.to_string());
        if let Some(p) = bot.previews.get(path.as_str()) {
            out.extend(preview_pictures(p));
        }
    }
    out
}

fn picture(state: &RepoState, bot: &BotDir, rel: &str, role: MediaRole, out: &mut Vec<Diagnostic>) {
    let path = bot.path(rel);
    match state.files.get(&path) {
        Some(bytes) => {
            if let Err(d) = inspect_image(&path, bytes, role) {
                out.push(d.in_file(&path));
            }
        }
        None if state.broken.contains(&path) => {}
        None => {
            let msg = format!("{rel} is named but missing from {}", bot.dir());
            out.push(Diagnostic::error(ErrorCode::Media, msg).in_file(bot.path("listing.toml")));
        }
    }
}

pub(super) fn check(state: &RepoState, bot: &BotDir, listing: &Listing, out: &mut Vec<Diagnostic>) {
    if let Some(icon) = &listing.icon {
        picture(state, bot, icon.as_str(), MediaRole::Icon, out);
    }
    let mut pictures: BTreeSet<String> = listing
        .screenshots
        .iter()
        .map(|s| s.path.to_string())
        .collect();
    for path in &listing.previews {
        let file = bot.path(path.as_str());
        match bot.previews.get(path.as_str()) {
            Some(preview) => pictures.extend(preview_pictures(preview)),
            None if state.broken.contains(&file) => {}
            None => {
                let msg = format!("{path} is listed but missing");
                out.push(
                    Diagnostic::error(ErrorCode::Preview, msg).in_file(bot.path("listing.toml")),
                );
            }
        }
    }
    for rel in &pictures {
        picture(state, bot, rel, MediaRole::Picture, out);
    }
    let published = published_files(bot, listing);
    let prefix = format!("{}/", bot.dir());
    for path in state.files.keys().filter(|p| p.starts_with(&prefix)) {
        let rel = path.get(prefix.len()..).unwrap_or_default();
        let data = matches!(rel, "listing.toml" | "releases.toml");
        if !data && !published.contains(rel) {
            let msg = format!(
                "{rel} is not named by the listing or a listed preview; it is not published"
            );
            out.push(Diagnostic::warning(ErrorCode::Media, msg).in_file(path));
        }
    }
}
