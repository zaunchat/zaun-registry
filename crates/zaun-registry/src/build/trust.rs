//! Deriving a release's trust signals from a verified catalog (`spec/trust-signals.md`).
//! Only facts the registry or the client checked count: which pinned key signed the
//! catalog, verified namespaces, verified provenance, the signing key's registration. No
//! listing, manifest or README field sets any signal.

use crate::spec::{Catalog, CatalogBot, CatalogRelease, Origin, TrustSignals};

/// The signals of `release` of `bot` in `catalog`.
///
/// - `origin` is decided by the caller from the pinned key that verified `catalog` (never
///   from `catalog.registry.profile`).
/// - `integrity` is whether the client checked the downloaded file's size and `SHA3-256`
///   against the release; a page that has not downloaded the file passes `false`.
#[must_use]
pub fn trust_signals(
    origin: Origin,
    catalog: &Catalog,
    bot: &CatalogBot,
    release: &CatalogRelease,
    integrity: bool,
) -> TrustSignals {
    let direct = origin == Origin::Direct;
    let publisher = catalog
        .publishers
        .iter()
        .find(|p| p.handle == bot.listing.publisher);
    let registered =
        publisher.is_some_and(|p| p.publisher.keys.iter().any(|k| k.id == release.key));
    let revoked = catalog.revoked_keys.iter().any(|k| k.id == release.key);
    TrustSignals {
        origin,
        registry: (!direct).then_some(catalog.registry.id),
        integrity,
        publisher_signature: !direct && registered && !revoked,
        github_linked: publisher
            .map(|p| {
                p.publisher
                    .maintainers
                    .iter()
                    .map(|m| m.login.clone())
                    .collect()
            })
            .unwrap_or_default(),
        namespace_verified: !direct
            && publisher.is_some_and(|p| {
                p.verified_namespaces
                    .iter()
                    .any(|n| n.namespace.contains(&bot.app_id))
            }),
        build_provenance: !direct && release.provenance.is_some(),
        source_available: true,
    }
}
