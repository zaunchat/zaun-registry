//! `zreg sign [--key PATH] <catalog.json>`: signs the exact catalog bytes with the registry
//! key (from `--key`, else `ZREG_SIGNING_KEY`) and writes `<catalog.json>.sig`. It refuses a
//! catalog of another registry and checks the result as a client would before writing it.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::{sign_catalog, verify_catalog};
use zaun_registry::spec::limits::CATALOG_BYTES_MAX;
use zaun_registry::spec::{Catalog, RegistryKey, read};
use zaun_registry::{Diagnostic, ErrorCode};

use crate::clock;
use crate::fail::Fail;
use crate::input::read_capped;
use crate::report::Outcome;

/// `zreg sign`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The registry secret key file (default: the ZREG_SIGNING_KEY environment variable).
    #[arg(long, value_name = "PATH")]
    pub key: Option<PathBuf>,
    /// The catalog.json to sign.
    pub catalog: PathBuf,
    /// Testing only: the time, Unix seconds.
    #[arg(long, value_name = "UNIX", hide = true)]
    pub now: Option<u64>,
}

/// Runs `zreg sign`.
pub fn run(args: &Args) -> Result<Outcome, Fail> {
    let mut outcome = Outcome::new();
    let refuse = |mut o: Outcome, d: Diagnostic| {
        o.extend([d]);
        Ok(o)
    };
    let key = match SecretKeyFile::load(args.key.as_deref(), KeyKind::Registry) {
        Ok(k) => k,
        Err(d) => return refuse(outcome, d),
    };
    let bytes = match read_capped(&args.catalog, CATALOG_BYTES_MAX)? {
        Ok(b) => b,
        Err(d) => return refuse(outcome, d),
    };
    let catalog = match read::<Catalog>("catalog.json", &bytes) {
        Ok(c) => c,
        Err(d) => return refuse(outcome, d),
    };
    if catalog.registry.id != key.id() {
        let msg = format!(
            "the catalog is for registry {}, but this key is {}",
            catalog.registry.id,
            key.id()
        );
        return refuse(
            outcome,
            Diagnostic::error(ErrorCode::CatalogRegistry, msg).in_file("catalog.json"),
        );
    }
    let sig = match sign_catalog(&key, &bytes) {
        Ok(s) => s,
        Err(d) => return refuse(outcome, d),
    };
    let pinned = RegistryKey(key.public().key);
    let checked = verify_catalog(&pinned, &bytes, &sig, clock::or_now(args.now)?, None)
        .and_then(|v| v.installable().map(|()| v));
    if let Err(d) = checked {
        let d = Diagnostic {
            message: format!("the signed catalog would be refused: {}", d.message),
            ..d
        };
        return refuse(
            outcome,
            d.with_hint("Build the catalog again now, then sign it."),
        );
    }
    let mut path = args.catalog.clone().into_os_string();
    path.push(".sig");
    let path = PathBuf::from(path);
    let tmp = path.with_extension("sig.tmp");
    std::fs::write(&tmp, format!("{sig}\n")).map_err(|e| Fail::io(tmp.display(), e))?;
    std::fs::rename(&tmp, &path).map_err(|e| Fail::io(path.display(), e))?;
    outcome.line(format!(
        "signed {} (registry {}, serial {}); wrote {}",
        args.catalog.display(),
        key.id(),
        catalog.serial,
        path.display()
    ));
    outcome.field("signature_file", path.display().to_string());
    outcome.field("serial", catalog.serial);
    Ok(outcome)
}
