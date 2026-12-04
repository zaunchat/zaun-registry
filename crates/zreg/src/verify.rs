//! `zreg verify --key KEY <catalog>`: checks a catalog as a client does: the signature under
//! the pinned key over the exact bytes, the format, registry id, lifetime, clock and, with
//! `--seen`, that the serial never goes back. An expired catalog is refused. With
//! `--histories`, every `history/<app_id>.json` next to the catalog is checked against its
//! hash too.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use zaun_registry::Diagnostic;
use zaun_registry::signing::{
    FileSeenStore, SIGNATURE_TEXT_BYTES_MAX, VerifiedCatalog, verify_catalog,
    verify_catalog_and_record, verify_history,
};
use zaun_registry::spec::HistoryRef;
use zaun_registry::spec::limits::{CATALOG_BYTES_MAX, HISTORY_BYTES_MAX};

use crate::fail::Fail;
use crate::input::Source;
use crate::keyarg::registry_key;
use crate::report::Outcome;
use crate::{clock, input};

/// `zreg verify`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The pinned registry key: a .pub file or base64url.
    #[arg(long, value_name = "B64_OR_PUB")]
    pub key: String,
    /// The catalog.json (path or https URL).
    pub catalog: String,
    /// Its signature (default: <catalog>.sig).
    #[arg(long, value_name = "FILE_OR_URL")]
    pub sig: Option<String>,
    /// A file that keeps the highest serial seen per registry; a lower one is refused.
    #[arg(long, value_name = "FILE")]
    pub seen: Option<PathBuf>,
    /// Also check every history file next to the catalog.
    #[arg(long)]
    pub histories: bool,
    /// Testing only: the time, Unix seconds.
    #[arg(long, value_name = "UNIX", hide = true)]
    pub now: Option<u64>,
}

/// Runs `zreg verify`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let now = clock::or_now(args.now)?;
    let mut outcome = Outcome::new();
    let key = match registry_key(&args.key) {
        Ok(k) => k,
        Err(d) => {
            outcome.extend([d]);
            return Ok(outcome);
        }
    };
    let net = input::network();
    let source = Source::parse(&args.catalog)?;
    let sig_source = match &args.sig {
        Some(s) => Source::parse(s)?,
        None => source.with_suffix(".sig"),
    };
    let read = |s: &Source, max| s.read(max, &net);
    let (bytes, sig) = match (
        read(&source, CATALOG_BYTES_MAX)?,
        read(&sig_source, SIGNATURE_TEXT_BYTES_MAX)?,
    ) {
        (Ok(b), Ok(s)) => (b, s),
        (Err(d), _) | (_, Err(d)) => {
            outcome.extend([d]);
            return Ok(outcome);
        }
    };
    let sig = String::from_utf8_lossy(&sig);
    let verified = match &args.seen {
        Some(path) => {
            verify_catalog_and_record(&mut FileSeenStore::new(path), &key, &bytes, &sig, now)
        }
        None => verify_catalog(&key, &bytes, &sig, now, None),
    };
    let v = match verified {
        Ok(v) => v,
        Err(d) => {
            outcome.extend([d]);
            return Ok(outcome);
        }
    };
    if let Err(d) = v.installable() {
        outcome.extend([d]);
    }
    if args.histories {
        outcome.extend(histories(&source, &v, &net)?);
    }
    let c = &v.catalog;
    outcome.line(format!(
        "{}: registry {} ({}), serial {}, issued {}, expires {}, {}: {}",
        source,
        v.registry,
        c.registry.name,
        c.serial,
        c.issued_at,
        c.expires,
        crate::report::count(c.bots.len(), "bot", "bots"),
        if outcome.ok() { "ok" } else { "refused" }
    ));
    outcome.field("registry_id", v.registry.to_string());
    outcome.field("serial", c.serial);
    outcome.field("expires", c.expires);
    outcome.field("sha3", v.sha3.to_string());
    Ok(outcome)
}

fn histories(
    source: &Source,
    v: &VerifiedCatalog,
    net: &dyn zaun_registry::fetch::Fetch,
) -> Result<Vec<Diagnostic>, Fail> {
    let mut found = Vec::new();
    for bot in &v.catalog.bots {
        let rel = HistoryRef::path(&bot.app_id);
        match source.sibling(&rel)?.read(HISTORY_BYTES_MAX, net)? {
            Ok(bytes) => {
                if let Err(d) = verify_history(v, bot.app_id.as_str(), &bytes) {
                    found.push(d);
                }
            }
            Err(d) => found.push(d.in_file(rel)),
        }
    }
    Ok(found)
}
