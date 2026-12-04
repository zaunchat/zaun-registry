//! The whole-tree check: loading rules plus every repository rule, with the official
//! catalog for a community registry. With `--previous`, a README the last published
//! catalog lists unchanged gets warnings instead of errors.

use zaun_registry::validate::{RepoContext, check_repo, readme};

use super::Args;
use crate::fail::Fail;
use crate::report::{Outcome, count as plural};
use crate::{clock, input, official, previous, tree};

/// Runs `zreg validate` without `--pr`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let loaded = tree::load(&args.repo)?;
    let state = &loaded.state;
    let mut outcome = Outcome::new();
    outcome.extend(loaded.diagnostics.iter().cloned());
    let net = input::network();
    let (official, published) = match &state.registry {
        Some(registry) => {
            let (official, found) = official::load(registry, &args.official, now, &net)?;
            outcome.extend(found);
            let published = match &args.previous {
                Some(text) => match previous::catalog(text, &registry.key, now, &net)? {
                    Ok(c) => Some(c),
                    Err(d) => {
                        outcome.extend([d]);
                        None
                    }
                },
                None => None,
            };
            (official, published)
        }
        None => (None, None),
    };
    let mut found = check_repo(
        state,
        &RepoContext {
            official: official.as_ref(),
        },
    );
    found.extend(match &published {
        Some(catalog) => readme::check_all_since(state, catalog),
        None => readme::check_all(state),
    });
    official::explain_frozen(&mut found);
    for d in found {
        if !outcome.diagnostics.contains(&d) {
            outcome.extend([d]);
        }
    }
    let errors = outcome
        .diagnostics
        .iter()
        .filter(|d| d.severity == zaun_registry::Severity::Error)
        .count();
    let warnings = outcome.diagnostics.len() - errors;
    let name = tree::registry_name(state).unwrap_or_else(|| "registry".to_owned());
    let count = |n: usize, one: &str| plural(n, one, &format!("{one}s"));
    outcome.line(format!(
        "{name}: {}, {}: {}",
        count(state.bots.len(), "bot"),
        count(state.publishers.len(), "publisher"),
        if errors == 0 {
            format!("ok ({})", count(warnings, "warning"))
        } else {
            format!("{}, {}", count(errors, "error"), count(warnings, "warning"))
        }
    ));
    outcome.field("bots", state.bots.len());
    outcome.field("publishers", state.publishers.len());
    Ok(outcome)
}
