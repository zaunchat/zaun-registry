//! Reserved words and look-alike names in what a change introduces (SEC-11, SEC-30).

use super::Ctx;
use crate::confusable::{confusable_with, reserved_word};
use crate::error::ErrorCode;

/// Names a new name must not look like: other publishers' names and handles on base, and
/// the publishers and bot names of the known catalogs, except those of `handle` itself.
fn known_names(ctx: &Ctx<'_>, handle: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (h, p) in ctx
        .input
        .base
        .publishers
        .iter()
        .filter(|(h, _)| *h != handle)
    {
        names.extend([h.clone(), p.name.to_string()]);
    }
    for catalog in ctx.input.known {
        for p in catalog
            .publishers
            .iter()
            .filter(|p| p.handle.as_str() != handle)
        {
            names.extend([p.handle.to_string(), p.publisher.name.to_string()]);
        }
        for bot in catalog
            .bots
            .iter()
            .filter(|b| b.listing.publisher.as_str() != handle)
        {
            let latest = [&bot.latest.stable, &bot.latest.prerelease];
            names.extend(
                latest
                    .into_iter()
                    .flatten()
                    .map(|r| r.manifest.manifest().name.clone()),
            );
        }
    }
    names
}

/// `E-RESERVED-WORD` and `E-CONFUSABLE` for a new name of publisher `handle`, unless a
/// registry maintainer applied `maintainer-override`.
pub(super) fn check_name(ctx: &mut Ctx<'_>, name: &str, handle: &str, file: &str) {
    if ctx.auth.overridden {
        return;
    }
    if let Some(word) = reserved_word(name) {
        ctx.push(
            ErrorCode::ReservedWord,
            format!("{name:?} contains the reserved word {word:?}"),
            file,
        );
    }
    let known = known_names(ctx, handle);
    if let Some(other) = confusable_with(name, known.iter().map(String::as_str)) {
        let msg = format!("{name:?} looks like {other:?}, which another publisher already uses");
        ctx.push(ErrorCode::Confusable, msg, file);
    }
}
