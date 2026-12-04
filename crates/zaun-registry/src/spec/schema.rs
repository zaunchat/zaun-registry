//! JSON Schemas (draft 2020-12) of every file format, as published in `schemas/`.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};

use super::{
    Advisory, Catalog, Collection, History, Listing, Preview, Publisher, RegistryConfig,
    ReleasesFile,
};

/// Where the schemas are published; each schema's `$id` is this plus its file name.
pub const SCHEMA_BASE: &str =
    "https://raw.githubusercontent.com/zaunchat/zaun-registry/main/schemas/";

fn root<T: JsonSchema>(file: &str) -> Schema {
    let mut schema = SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>();
    schema.insert("$id".to_owned(), format!("{SCHEMA_BASE}{file}").into());
    schema
}

/// Every schema with its file name under `schemas/`.
#[must_use]
pub fn schemas() -> Vec<(&'static str, Schema)> {
    vec![
        (
            "registry.schema.json",
            root::<RegistryConfig>("registry.schema.json"),
        ),
        (
            "publisher.schema.json",
            root::<Publisher>("publisher.schema.json"),
        ),
        (
            "listing.schema.json",
            root::<Listing>("listing.schema.json"),
        ),
        (
            "releases.schema.json",
            root::<ReleasesFile>("releases.schema.json"),
        ),
        (
            "advisory.schema.json",
            root::<Advisory>("advisory.schema.json"),
        ),
        (
            "collection.schema.json",
            root::<Collection>("collection.schema.json"),
        ),
        (
            "preview.schema.json",
            root::<Preview>("preview.schema.json"),
        ),
        (
            "catalog.schema.json",
            root::<Catalog>("catalog.schema.json"),
        ),
        (
            "history.schema.json",
            root::<History>("history.schema.json"),
        ),
    ]
}
