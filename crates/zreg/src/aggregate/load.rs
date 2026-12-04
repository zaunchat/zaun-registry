//! One source's catalog: fetched, verified under its pinned key as a client verifies it, and
//! given its origin. Every finding names the source it is about.

use zaun_registry::fetch::Fetch;
use zaun_registry::signing::{
    FileSeenStore, SIGNATURE_TEXT_BYTES_MAX, VerifiedCatalog, verify_catalog,
    verify_catalog_and_record,
};
use zaun_registry::spec::limits::CATALOG_BYTES_MAX;
use zaun_registry::spec::{Origin, Profile};
use zaun_registry::{Diagnostic, ErrorCode, Severity};

use super::sources::{SourceArg, kind_name};
use crate::fail::Fail;

/// A source whose catalog verified.
#[derive(Debug)]
pub struct Loaded {
    /// The argument it came from.
    pub arg: SourceArg,
    /// The verified catalog.
    pub verified: VerifiedCatalog,
    /// What the site shows it as.
    pub origin: Origin,
}

/// `d` with its file prefixed by the source's name (`community: catalog.json`).
pub fn tag(name: &str, mut d: Diagnostic) -> Diagnostic {
    d.file = Some(match d.file.take() {
        Some(file) => format!("{name}: {file}"),
        None => format!("{name}: catalog.json"),
    });
    d
}

const fn profile_kind(profile: Profile) -> Origin {
    match profile {
        Profile::Official => Origin::Official,
        Profile::Community => Origin::Community,
        Profile::Private => Origin::ThirdParty,
    }
}

/// The origin: official or community only when the operator's label and the catalog's own
/// profile agree; otherwise third party, with a warning when they disagree.
pub fn decide(label: Origin, profile: Profile) -> (Origin, Option<String>) {
    let claimed = profile_kind(profile);
    if label == claimed {
        return (label, None);
    }
    let why = match label {
        Origin::Official | Origin::Community => format!(
            "is labelled {} but its catalog says profile {}; it is shown as a third-party registry",
            kind_name(label),
            kind_name(claimed)
        ),
        _ => format!(
            "says profile {} but is not labelled {0}; it is shown as a third-party registry",
            kind_name(claimed)
        ),
    };
    (Origin::ThirdParty, Some(why))
}

/// Fetches and verifies the catalog of `arg`. `Ok(Err(..))` holds the findings that refused
/// it; warnings are pushed to `found`.
///
/// # Errors
/// A [`Fail`] when a local file cannot be read.
pub fn load(
    arg: SourceArg,
    now: u64,
    seen: Option<&mut FileSeenStore>,
    allow_expired: bool,
    net: &dyn Fetch,
    found: &mut Vec<Diagnostic>,
) -> Result<Option<Loaded>, Fail> {
    let name = arg.name.clone();
    let mut refuse = |d: Diagnostic| {
        found.push(tag(&name, d));
        Ok(None)
    };
    let bytes = match arg.catalog.read(CATALOG_BYTES_MAX, net)? {
        Ok(b) => b,
        Err(d) => return refuse(d),
    };
    let sig = match arg
        .catalog
        .with_suffix(".sig")
        .read(SIGNATURE_TEXT_BYTES_MAX, net)?
    {
        Ok(s) => String::from_utf8_lossy(&s).into_owned(),
        Err(d) => return refuse(d.in_file("catalog.json.sig")),
    };
    let verified = match seen {
        Some(store) => verify_catalog_and_record(store, &arg.key, &bytes, &sig, now),
        None => verify_catalog(&arg.key, &bytes, &sig, now, None),
    };
    let verified = match verified {
        Ok(v) => v,
        Err(d) => return refuse(d),
    };
    if let Err(mut d) = verified.installable() {
        d = d.with_hint(
            "The registry must re-sign its catalog before the site shows it. For the demo data, run scripts/demo-registry.sh again; --allow-expired is for development only.",
        );
        if !allow_expired {
            return refuse(d);
        }
        d.severity = Severity::Warning;
        found.push(tag(&name, d));
    }
    let (origin, why) = decide(arg.label, verified.catalog.registry.profile);
    if let Some(why) = why {
        let d = Diagnostic::warning(ErrorCode::CatalogRegistry, format!("{name} {why}"))
            .with_hint("Label each source with --kind only when you pin the registry's real key, and check the catalog's registry.toml profile.");
        found.push(tag(&name, d));
    }
    Ok(Some(Loaded {
        arg,
        verified,
        origin,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_needs_label_and_profile() {
        use Origin::{Community, Official, ThirdParty};
        assert_eq!(decide(Official, Profile::Official), (Official, None));
        assert_eq!(decide(Community, Profile::Community), (Community, None));
        assert_eq!(decide(ThirdParty, Profile::Private), (ThirdParty, None));
        for (label, profile) in [
            (Official, Profile::Community),
            (Official, Profile::Private),
            (Community, Profile::Official),
            (ThirdParty, Profile::Official),
            (ThirdParty, Profile::Community),
        ] {
            let (origin, why) = decide(label, profile);
            assert_eq!(origin, ThirdParty);
            assert!(why.is_some());
        }
    }
}
