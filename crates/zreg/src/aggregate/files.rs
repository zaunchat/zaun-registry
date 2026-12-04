//! A shown bot's history file and listing files, each checked against the verified catalog
//! before anything is kept: the history by `verify_history`, every file by its size and
//! `SHA3-256`. Pictures are also sniffed and previews parsed, so a registry that published a
//! bad file is refused here too. Verified files are copied under `media/`, pictures without
//! their metadata (`strip`).

use std::path::Path;

use zaun_community_protocol::crypto::content_hash;
use zaun_registry::fetch::Fetch;
use zaun_registry::media::{ImageFormat, MediaRole, inspect_image};
use zaun_registry::signing::verify_history;
use zaun_registry::spec::limits::HISTORY_BYTES_MAX;
use zaun_registry::spec::{
    CatalogBot, FileRef, History, HistoryRef, KeyId, Preview, Sha3Hex, read,
};
use zaun_registry::{Diagnostic, ErrorCode};

use super::load::Loaded;
use super::strip::strip_metadata;
use crate::fail::Fail;
use crate::publish::write_under;

/// What a bot's files gave.
#[derive(Debug)]
pub struct BotFiles {
    /// Every release, highest version first.
    pub history: History,
    /// The README text.
    pub readme: Option<String>,
    /// Each preview script, by path.
    pub previews: Vec<(String, Preview)>,
    /// The paths of the files that verified (all of them, or the source is refused).
    pub paths: Vec<String>,
}

/// Where the site keeps a verified file: `media/<registry id>/<app_id>/<path>`.
pub fn media_path(registry: &KeyId, app_id: &str, path: &str) -> String {
    format!("media/{registry}/{app_id}/{path}")
}

/// Checks `bot`'s history and files and copies the files under `stage`. `Ok(Err(d))` refuses
/// the source.
///
/// # Errors
/// A [`Fail`] when a local file cannot be read or the copy cannot be written.
pub fn verify_bot(
    src: &Loaded,
    bot: &CatalogBot,
    stage: &Path,
    net: &dyn Fetch,
) -> Result<Result<BotFiles, Diagnostic>, Fail> {
    let app_id = bot.app_id.as_str();
    let rel = HistoryRef::path(&bot.app_id);
    let bytes = match src
        .arg
        .catalog
        .sibling(&rel)?
        .read(HISTORY_BYTES_MAX, net)?
    {
        Ok(b) => b,
        Err(d) => return Ok(Err(d.in_file(rel))),
    };
    let history = match verify_history(&src.verified, app_id, &bytes) {
        Ok(h) => h,
        Err(d) => return Ok(Err(d)),
    };
    let mut out = BotFiles {
        history,
        readme: None,
        previews: Vec::new(),
        paths: Vec::new(),
    };
    for file in &bot.files {
        let at = format!("bots/{app_id}/{}", file.path);
        let bytes = match read_file(src, &at, file, net)? {
            Ok(b) => b,
            Err(d) => return Ok(Err(d.in_file(at))),
        };
        let picture = match check_content(bot, file, &bytes, &mut out) {
            Ok(p) => p,
            Err(d) => return Ok(Err(d.in_file(at))),
        };
        // The site serves its own copy of a picture, without metadata (EXIF, text, XMP).
        let served = match picture {
            None => bytes,
            Some(format) => match strip_metadata(format, &bytes) {
                Some(b) => b,
                None => {
                    let msg =
                        "the picture's chunks do not parse, so its metadata cannot be removed";
                    return Ok(Err(Diagnostic::error(ErrorCode::Media, msg).in_file(at)));
                }
            },
        };
        let media = media_path(&src.verified.registry, app_id, file.path.as_str());
        write_under(stage, &media, &served)?;
        out.paths.push(file.path.as_str().to_owned());
    }
    // In the listing's order, not the file list's.
    let order = |p: &str| bot.listing.previews.iter().position(|x| x.as_str() == p);
    out.previews.sort_by_key(|(p, _)| order(p));
    Ok(Ok(out))
}

fn read_file(
    src: &Loaded,
    at: &str,
    file: &FileRef,
    net: &dyn Fetch,
) -> Result<Result<Vec<u8>, Diagnostic>, Fail> {
    let cap = usize::try_from(file.size).unwrap_or(usize::MAX);
    let bytes = match src.arg.catalog.sibling(at)?.read(cap, net)? {
        Ok(b) => b,
        Err(d) => return Ok(Err(d)),
    };
    let size_ok = u64::try_from(bytes.len()).is_ok_and(|n| n == file.size);
    if !size_ok || Sha3Hex::from_bytes(&content_hash(&bytes)) != file.sha3 {
        let msg = "the file does not match the size and SHA3-256 the signed catalog lists for it";
        return Ok(Err(Diagnostic::error(ErrorCode::Digest, msg).with_hint(
            "Fetch the registry's files again from the same place as the catalog; a mirror or cache may have changed them.",
        )));
    }
    Ok(Ok(bytes))
}

/// Checks one listing file by kind. A picture gives its format.
fn check_content(
    bot: &CatalogBot,
    file: &FileRef,
    bytes: &[u8],
    out: &mut BotFiles,
) -> Result<Option<ImageFormat>, Diagnostic> {
    let path = file.path.as_str();
    if path == "README.md" {
        let text = String::from_utf8(bytes.to_vec())
            .map_err(|_| Diagnostic::error(ErrorCode::Readme, "the README is not UTF-8"))?;
        out.readme = Some(text);
        Ok(None)
    } else if path.ends_with(".json") {
        out.previews
            .push((path.to_owned(), read::<Preview>(path, bytes)?));
        Ok(None)
    } else {
        let icon = bot
            .listing
            .icon
            .as_ref()
            .is_some_and(|i| i.as_str() == path);
        let role = if icon {
            MediaRole::Icon
        } else {
            MediaRole::Picture
        };
        Ok(Some(inspect_image(path, bytes, role)?.format))
    }
}
