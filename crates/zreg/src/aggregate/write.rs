//! Writes the shown bots (verifying each one's files first) and the site-wide lists.

use zaun_registry::Diagnostic;
use zaun_registry::fetch::Fetch;

use super::Shown;
use super::detail;
use super::files::verify_bot;
use super::lists;
use super::load::tag;
use super::model::SourceSerial;
use super::row::BotRow;
use super::slugs;
use super::stage::Stage;
use crate::fail::Fail;
use crate::report::Outcome;

/// Verifies and writes every shown bot: its files under `media/` and its
/// `bots/<app_id>.json`, then `bots.json` ordered by app id. Returns the rows, and the
/// findings that refused a source (then nothing else is written).
///
/// # Errors
/// A file that cannot be read or written.
pub fn bots(
    shown: &[Shown<'_>],
    stage: &Stage,
    net: &dyn Fetch,
) -> Result<(Vec<BotRow>, Vec<Diagnostic>), Fail> {
    let refs = slugs::publisher_refs(shown);
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (i, s) in shown.iter().enumerate() {
        let catalog = &s.src.verified.catalog;
        for bot in catalog
            .bots
            .iter()
            .filter(|b| s.kept.contains(b.app_id.as_str()))
        {
            let files = match verify_bot(s.src, bot, &stage.dir, net)? {
                Ok(f) => f,
                Err(d) => {
                    errors.push(tag(&s.src.arg.name, d));
                    break;
                }
            };
            let handle = bot.listing.publisher.as_str();
            let publisher = catalog
                .publishers
                .iter()
                .find(|p| p.handle.as_str() == handle);
            let pref = refs.get(&(i, handle.to_owned()));
            let (Some(publisher), Some(pref)) = (publisher, pref) else {
                continue;
            };
            let built = detail::build(s.src, &s.registry, bot, (publisher, pref.clone()), files);
            if let Some((row, detail)) = built {
                stage.json(&format!("bots/{}.json", row.app_id), &detail)?;
                rows.push(row);
            }
        }
    }
    rows.sort_by(|a, b| a.app_id.cmp(&b.app_id));
    if errors.is_empty() {
        stage.json("bots.json", &rows)?;
    }
    Ok((rows, errors))
}

/// Writes `registries.json`, `publishers.json`, `categories.json`, `collections.json` and
/// `advisories.json`.
///
/// # Errors
/// A file that cannot be written.
pub fn lists(shown: &[Shown<'_>], rows: &[BotRow], stage: &Stage) -> Result<(), Fail> {
    let refs = slugs::publisher_refs(shown);
    stage.json("registries.json", &lists::registries(shown))?;
    stage.json("publishers.json", &lists::publishers(shown, &refs, rows))?;
    stage.json("categories.json", &lists::categories(rows))?;
    stage.json("collections.json", &lists::collections(shown))?;
    stage.json("advisories.json", &lists::advisories(shown))
}

/// `found` as a refusal: nothing was written.
pub fn refused(mut outcome: Outcome, found: Vec<Diagnostic>) -> Outcome {
    outcome.extend(found);
    outcome.note("refused: nothing was written; fix the sources above and run again");
    outcome
}

/// Each shown source's serial, in `--source` order.
pub fn serials(shown: &[Shown<'_>]) -> Vec<SourceSerial> {
    let mut out: Vec<(usize, SourceSerial)> = shown
        .iter()
        .map(|s| {
            let serial = SourceSerial {
                source: s.src.arg.name.clone(),
                registry_id: s.src.verified.registry,
                serial: s.src.verified.catalog.serial,
                sha3: s.src.verified.sha3.to_string(),
            };
            (s.index, serial)
        })
        .collect();
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, s)| s).collect()
}
