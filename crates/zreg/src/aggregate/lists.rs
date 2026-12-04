//! The site-wide lists: registries, publishers, categories, collections and advisories.
//! Handles and collection slugs are per registry, so each gets a site-wide slug; advisories
//! apply only to bots of the registry that published them.

use std::collections::{BTreeMap, BTreeSet};

use zaun_registry::spec::Category;

use super::Shown;
use super::model::{
    AdvisoryRow, CategoryRow, CollectionRow, PublisherRef, PublisherRow, RegistryRow,
};
use super::row::BotRow;
use super::slugs::unique;

/// `registries.json`, in `--source` order.
pub fn registries(shown: &[Shown<'_>]) -> Vec<RegistryRow> {
    let mut rows: Vec<(usize, RegistryRow)> = shown
        .iter()
        .map(|s| {
            let c = &s.src.verified.catalog;
            let row = RegistryRow {
                registry: s.registry.clone(),
                label: s.src.arg.label,
                profile: c.registry.profile,
                catalog_url: c.registry.catalog_url.to_string(),
                key: s.src.arg.key.clone(),
                homepage: c.registry.homepage.as_ref().map(ToString::to_string),
                serial: c.serial,
                issued_at: c.issued_at,
                expires: c.expires,
                expired: s.src.verified.installable().is_err(),
                bots: s.kept.len(),
                revoked_keys: c.revoked_keys.clone(),
            };
            (s.index, row)
        })
        .collect();
    rows.sort_by_key(|(i, _)| *i);
    rows.into_iter().map(|(_, r)| r).collect()
}

/// `publishers.json`, ordered by slug.
pub fn publishers(
    shown: &[Shown<'_>],
    refs: &BTreeMap<(usize, String), PublisherRef>,
    rows: &[BotRow],
) -> Vec<PublisherRow> {
    let mut out: Vec<PublisherRow> = Vec::new();
    for ((i, handle), r) in refs {
        let Some(s) = shown.get(*i) else { continue };
        let Some(p) = s
            .src
            .verified
            .catalog
            .publishers
            .iter()
            .find(|p| p.handle.as_str() == handle)
        else {
            continue;
        };
        out.push(PublisherRow {
            id: r.clone(),
            registry: s.registry.clone(),
            publisher: p.clone(),
            bots: rows
                .iter()
                .filter(|b| b.publisher.slug == r.slug)
                .map(|b| b.app_id.clone())
                .collect(),
        });
    }
    out.sort_by(|a, b| a.id.slug.cmp(&b.id.slug));
    out
}

/// `categories.json`: categories with at least one bot, in the specification's order.
pub fn categories(rows: &[BotRow]) -> Vec<CategoryRow> {
    let mut by: BTreeMap<Category, Vec<String>> = BTreeMap::new();
    for b in rows {
        for c in &b.categories {
            by.entry(*c).or_default().push(b.app_id.clone());
        }
    }
    by.into_iter()
        .map(|(slug, bots)| CategoryRow { slug, bots })
        .collect()
}

/// `collections.json`: every collection with a shown bot, in precedence order.
pub fn collections(shown: &[Shown<'_>]) -> Vec<CollectionRow> {
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for s in shown {
        for c in &s.src.verified.catalog.collections {
            let bots: Vec<String> = c
                .collection
                .bots
                .iter()
                .map(ToString::to_string)
                .filter(|id| s.kept.contains(id))
                .collect();
            if bots.is_empty() {
                continue;
            }
            out.push(CollectionRow {
                slug: unique(&mut taken, c.slug.as_str(), &s.src.arg.name),
                registry: s.registry.clone(),
                title: c.collection.title.to_string(),
                description: c.collection.description.as_ref().map(ToString::to_string),
                bots,
            });
        }
    }
    out
}

/// `advisories.json`: every advisory of every source, in precedence order, then by id.
pub fn advisories(shown: &[Shown<'_>]) -> Vec<AdvisoryRow> {
    let mut out = Vec::new();
    for s in shown {
        for a in &s.src.verified.catalog.advisories {
            let bots: BTreeSet<String> = a
                .affected
                .iter()
                .map(|x| x.app_id.to_string())
                .filter(|id| s.kept.contains(id))
                .collect();
            out.push(AdvisoryRow {
                registry: s.registry.clone(),
                advisory: a.clone(),
                bots: bots.into_iter().collect(),
            });
        }
    }
    out
}
