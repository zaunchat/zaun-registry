//! Consistency checks of a parsed catalog and history file. The signature says who made
//! them; these say they are well formed. Clients refuse a catalog that fails them.

use std::collections::HashSet;

use zaun_community_protocol::command::Validate;

use super::{Catalog, CatalogBot};
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::history::CatalogRelease;
use crate::spec::ids::AppId;
use crate::spec::manifest::check_display_text;
use crate::spec::release::Channel;

pub(crate) fn invalid(message: String) -> Diagnostic {
    Diagnostic::error(ErrorCode::CatalogInvalid, message)
}

/// `Err` naming the first entry that is not strictly after the one before.
fn ordered<T, K: Ord>(items: &[T], key: impl Fn(&T) -> K, what: &str) -> Result<(), Diagnostic> {
    match items.windows(2).position(|w| key(&w[0]) >= key(&w[1])) {
        Some(i) => Err(invalid(format!(
            "{what} entry {} is duplicated or out of order",
            i + 2
        ))),
        None => Ok(()),
    }
}

/// The rules every catalog release of `app_id` meets.
pub(crate) fn release(app_id: &AppId, r: &CatalogRelease) -> Result<(), Diagnostic> {
    let m = r.manifest.manifest();
    let at = format!("{app_id} {}", r.version);
    if m.app_id != app_id.as_str() || m.version != r.version.as_str() {
        return Err(invalid(format!(
            "{at}: the manifest names another bot or version"
        )));
    }
    if r.channel != r.version.channel() {
        return Err(invalid(format!(
            "{at}: the channel does not match the version"
        )));
    }
    m.validate()
        .map_err(|e| invalid(format!("{at}: the manifest is invalid: {e}")))?;
    check_display_text(m).map_err(|e| invalid(format!("{at}: {e}")))
}

impl Catalog {
    /// Checks order, uniqueness and the consistency of every bot's latest releases.
    ///
    /// # Errors
    /// The first problem, as `E-CATALOG-INVALID`.
    pub fn check(&self) -> Result<(), Diagnostic> {
        ordered(&self.bots, |b| b.app_id.as_str().to_owned(), "bots")?;
        ordered(
            &self.publishers,
            |p| p.handle.as_str().to_owned(),
            "publishers",
        )?;
        ordered(&self.advisories, |a| a.id.as_str().to_owned(), "advisories")?;
        ordered(
            &self.collections,
            |c| c.slug.as_str().to_owned(),
            "collections",
        )?;
        let mut revoked = HashSet::new();
        if !self.revoked_keys.iter().all(|k| revoked.insert(k.id)) {
            return Err(invalid("a revoked key is listed twice".to_owned()));
        }
        let handles: HashSet<&str> = self.publishers.iter().map(|p| p.handle.as_str()).collect();
        for bot in &self.bots {
            if !handles.contains(bot.listing.publisher.as_str()) {
                return Err(invalid(format!(
                    "{}: its publisher is not listed",
                    bot.app_id
                )));
            }
            self.check_bot(bot, &revoked)?;
        }
        Ok(())
    }

    fn check_bot(
        &self,
        bot: &CatalogBot,
        revoked: &HashSet<crate::spec::KeyId>,
    ) -> Result<(), Diagnostic> {
        let mut paths = HashSet::new();
        if !bot.files.iter().all(|f| paths.insert(f.path.as_str())) {
            return Err(invalid(format!("{}: a file is listed twice", bot.app_id)));
        }
        let latest = [
            (&bot.latest.stable, Channel::Stable),
            (&bot.latest.prerelease, Channel::Prerelease),
        ];
        for (r, channel) in latest {
            let Some(r) = r else { continue };
            release(&bot.app_id, r)?;
            let usable = r.channel == channel && r.yanked.is_none() && !revoked.contains(&r.key);
            let hosted = self
                .registry
                .artifact_hosts
                .iter()
                .any(|h| h.as_str() == r.url.host());
            if !usable || !hosted {
                return Err(invalid(format!(
                    "{} {}: not a valid latest release",
                    bot.app_id, r.version
                )));
            }
        }
        if let (Some(s), Some(p)) = (&bot.latest.stable, &bot.latest.prerelease)
            && p.version.precedence(&s.version).is_le()
        {
            return Err(invalid(format!(
                "{}: the pre-release is not newer",
                bot.app_id
            )));
        }
        Ok(())
    }
}
