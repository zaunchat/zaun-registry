//! Which registry the site shows each app id from. The site has one page per app id, so when
//! several verified catalogs list it, one wins: official first, then community, then third
//! party in `--source` order. Every bot that loses is dropped with a warning.

use std::collections::{BTreeMap, BTreeSet};

use zaun_registry::spec::Origin;
use zaun_registry::{Diagnostic, ErrorCode};

use super::load::{Loaded, tag};
use super::sources::kind_name;

/// Precedence: official, community, third party.
pub const fn rank(origin: Origin) -> u8 {
    match origin {
        Origin::Official => 0,
        Origin::Community => 1,
        Origin::ThirdParty => 2,
        Origin::Direct => 3,
    }
}

/// For each source (by index), the app ids it shows.
pub fn choose(sources: &[Loaded], found: &mut Vec<Diagnostic>) -> Vec<BTreeSet<String>> {
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|&i| (rank(sources[i].origin), i));
    let mut owner: BTreeMap<String, usize> = BTreeMap::new();
    let mut kept = vec![BTreeSet::new(); sources.len()];
    for i in order {
        let s = &sources[i];
        for bot in &s.verified.catalog.bots {
            let id = bot.app_id.as_str().to_owned();
            // The owner is recorded first: an official bot with nothing to install still
            // keeps its app id from every other registry.
            if let Some(&winner) = owner.get(&id) {
                found.push(tag(&s.arg.name, dropped(&id, s, &sources[winner])));
                continue;
            }
            owner.insert(id.clone(), i);
            if bot.latest.stable.is_none() && bot.latest.prerelease.is_none() {
                let msg = format!("{id} has no release that can be installed, so it is not shown");
                found.push(tag(
                    &s.arg.name,
                    Diagnostic::warning(ErrorCode::Yanked, msg).with_hint(
                        "Nothing to do here; the registry lists it only for its history.",
                    ),
                ));
                continue;
            }
            if let Some(set) = kept.get_mut(i) {
                set.insert(id);
            }
        }
    }
    kept
}

fn dropped(id: &str, loser: &Loaded, winner: &Loaded) -> Diagnostic {
    let msg = format!(
        "{id} is also in {} ({}), which the site shows instead",
        winner.arg.name,
        kind_name(winner.origin)
    );
    let code = if winner.origin == Origin::Official && loser.origin == Origin::Community {
        ErrorCode::OfficialConflict
    } else {
        ErrorCode::CatalogInvalid
    };
    Diagnostic::warning(code, msg).with_hint(
        "One app id has one page: official bots come first, then community, then other registries in --source order.",
    )
}
