//! Site-wide slugs. Handles and collection slugs are unique only within one registry, so a
//! later registry's clashing name gets its source name added.

use std::collections::{BTreeMap, BTreeSet};

use super::Shown;
use super::model::PublisherRef;

/// `want`, or `want-<source>`, or that with a number: the first that is free.
pub fn unique(taken: &mut BTreeSet<String>, want: &str, source: &str) -> String {
    let mut slug = want.to_owned();
    let mut n = 1;
    while taken.contains(&slug) {
        slug = if n == 1 {
            format!("{want}-{source}")
        } else {
            format!("{want}-{source}-{n}")
        };
        n += 1;
    }
    taken.insert(slug.clone());
    slug
}

/// The site-wide publisher of each `(source index, handle)` with a shown bot. `shown` is in
/// precedence order, so official publishers keep their bare handles.
pub fn publisher_refs(shown: &[Shown<'_>]) -> BTreeMap<(usize, String), PublisherRef> {
    let mut taken = BTreeSet::new();
    let mut out = BTreeMap::new();
    for (i, s) in shown.iter().enumerate() {
        for p in &s.src.verified.catalog.publishers {
            let handle = p.handle.as_str();
            let has_bot = s.src.verified.catalog.bots.iter().any(|b| {
                b.listing.publisher.as_str() == handle && s.kept.contains(b.app_id.as_str())
            });
            if has_bot {
                let slug = unique(&mut taken, handle, &s.src.arg.name);
                let name = p.publisher.name.to_string();
                let r = PublisherRef {
                    handle: handle.to_owned(),
                    name,
                    slug,
                };
                out.insert((i, handle.to_owned()), r);
            }
        }
    }
    out
}
