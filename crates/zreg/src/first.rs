//! `zreg build --first-build` skips the comparison with the live catalog, so it is only for
//! a registry that has never published. Before building, zreg asks the registry's own
//! `catalog_url`: a catalog served there, or no clear answer, refuses the build. Only a
//! "not found" lets a first build go ahead.

use zaun_registry::fetch::Fetch;
use zaun_registry::spec::RegistryConfig;
use zaun_registry::spec::limits::CATALOG_BYTES_MAX;
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;
use crate::input::Source;

/// `None` when nothing is published at the live location (`live` overrides the registry's
/// `catalog_url`, for local simulation: a missing local file counts as not found).
pub fn nothing_published(
    registry: &RegistryConfig,
    live: Option<&str>,
    fetch: &dyn Fetch,
) -> Result<Option<Diagnostic>, Fail> {
    let text = live.map_or_else(|| registry.catalog_url.to_string(), str::to_owned);
    let source = Source::parse(&text)?;
    let hint = "Pass --previous with the live catalog's URL; --first-build is only for a registry that has never published.";
    Ok(match source.find(CATALOG_BYTES_MAX, fetch)? {
        Ok(None) => None,
        Ok(Some(_)) => Some(
            Diagnostic::error(
                ErrorCode::AppendOnly,
                format!("a catalog is already published at {text}, so this is not the first build"),
            )
            .with_hint(hint),
        ),
        Err(d) => Some(
            Diagnostic::error(
                ErrorCode::Fetch,
                format!(
                    "cannot tell whether a catalog is already published at {text}: {}",
                    d.message
                ),
            )
            .with_hint(format!("Retry when it answers. {hint}")),
        ),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use zaun_registry::fetch::{MockFetch, MockReply};
    use zaun_registry::spec::read;

    const URL: &str = "https://example.github.io/bots/catalog.json";

    fn registry() -> RegistryConfig {
        let key =
            zaun_registry::keys::SecretKeyFile::generate(zaun_registry::keys::KeyKind::Registry)
                .unwrap()
                .1;
        let text = format!(
            "spec = 1\nname = \"Bots\"\nprofile = \"private\"\nkey = \"{}\"\ncatalog_url = \"{URL}\"\n",
            zaun_community_protocol::b64::encode(key.key.as_bytes())
        );
        read("registry.toml", text.as_bytes()).unwrap()
    }

    #[test]
    fn a_first_build_needs_nothing_published() {
        let r = registry();
        let served = MockFetch::new().reply(URL, MockReply::Body(b"{}".to_vec()));
        let d = nothing_published(&r, None, &served).unwrap().unwrap();
        assert_eq!(d.code, ErrorCode::AppendOnly);
        let missing = MockFetch::new().reply(URL, MockReply::Status(404));
        assert!(nothing_published(&r, None, &missing).unwrap().is_none());
        let down = MockFetch::new().reply(URL, MockReply::Status(503));
        assert_eq!(
            nothing_published(&r, None, &down).unwrap().unwrap().code,
            ErrorCode::Fetch
        );
        assert!(
            nothing_published(&r, Some("no/such/catalog.json"), &down)
                .unwrap()
                .is_none()
        );
        // Regression: "not found" is the status, never the text of a failure that happens
        // to end like one.
        let lying = MockFetch::new().reply(URL, MockReply::Fail("answered HTTP 404".to_owned()));
        assert_eq!(
            nothing_published(&r, None, &lying).unwrap().unwrap().code,
            ErrorCode::Fetch
        );
    }
}
