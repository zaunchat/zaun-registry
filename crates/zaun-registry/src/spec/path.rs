//! Paths relative to a bot's directory. They are never URLs and never leave the directory.

use super::checked::{checked_string, string_schema};
use super::limits::MEDIA_PATH_BYTES_MAX;

/// Segments of `[a-z0-9][a-z0-9._-]*` joined by `/`, ending in one of `exts`.
fn relative(text: &str, max: usize, exts: &[&str]) -> Result<(), String> {
    let segment = |s: &str| {
        s.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && s.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            })
    };
    let ok = text.len() <= max
        && text.split('/').all(segment)
        && exts.iter().any(|ext| text.ends_with(ext));
    ok.then_some(()).ok_or_else(|| {
        format!(
            "use a path inside the bot's directory (lowercase, no ..), ending {}",
            exts.join(" or ")
        )
    })
}

fn media(text: &str) -> Result<(), String> {
    if text.to_ascii_lowercase().ends_with(".svg") {
        return Err(
            "SVG is not accepted, because it can hold script; use a .png or .webp picture"
                .to_owned(),
        );
    }
    relative(text, MEDIA_PATH_BYTES_MAX, &[".webp", ".png"])
}

fn preview(text: &str) -> Result<(), String> {
    relative(text, 96, &[".json"])?;
    let name = text.strip_prefix("previews/").unwrap_or_default();
    (!name.is_empty() && !name.contains('/'))
        .then_some(())
        .ok_or_else(|| "use previews/<name>.json".to_owned())
}

checked_string!(
    /// A picture of the listing: a path relative to `bots/<app_id>/`, ending `.webp` or
    /// `.png`. Never a URL, so nothing remote is loaded for it.
    MediaPath,
    media,
    string_schema(
        "Listing-relative picture path (.webp or .png).",
        Some(r"^[a-z0-9][a-z0-9._-]*(/[a-z0-9][a-z0-9._-]*)*\.(webp|png)$"),
        5,
        MEDIA_PATH_BYTES_MAX
    )
);

checked_string!(
    /// A preview script: `previews/<name>.json`, relative to `bots/<app_id>/`.
    PreviewPath,
    preview,
    string_schema(
        "Preview script path.",
        Some(r"^previews/[a-z0-9][a-z0-9._-]*\.json$"),
        15,
        96
    )
);

checked_string!(
    /// A file of a listing that a catalog publishes next to itself: `README.md`, a picture
    /// or a preview script, relative to `bots/<app_id>/`.
    BotFile,
    |t| {
        if t == "README.md" || media(t).is_ok() || preview(t).is_ok() {
            Ok(())
        } else {
            Err("use README.md, a picture path or a preview path".to_owned())
        }
    },
    string_schema(
        "README.md, a picture path or a preview path.",
        Some(r"^(README\.md|[a-z0-9][a-z0-9._-]*(/[a-z0-9][a-z0-9._-]*)*\.(webp|png|json))$"),
        5,
        MEDIA_PATH_BYTES_MAX
    )
);
