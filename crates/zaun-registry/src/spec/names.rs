//! Short identifiers: publisher handles, GitHub logins, tags, slugs, command names, advisory
//! ids and preview `custom_id`s.

use super::checked::{checked_string, string_schema};

/// `[a-z0-9]` and `-` only, not at either end and never doubled, `min..=max` bytes.
pub(crate) fn slug(text: &str, min: usize, max: usize) -> Result<(), String> {
    let ok = (min..=max).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--");
    ok.then_some(())
        .ok_or_else(|| format!("use {min}-{max} lowercase letters, digits and single hyphens"))
}

const SLUG: &str = r"^[a-z0-9]+(-[a-z0-9]+)*$";

checked_string!(
    /// A publisher handle: the `publishers/<handle>.toml` file stem, 1–39 bytes.
    Handle,
    |t| slug(t, 1, 39),
    string_schema("Publisher handle.", Some(SLUG), 1, 39)
);

checked_string!(
    /// A GitHub login as typed (logins are case-insensitive), 1–39 bytes.
    Login,
    |t| slug(&t.to_ascii_lowercase(), 1, 39),
    string_schema("GitHub login.", Some(r"^[A-Za-z0-9]+(-[A-Za-z0-9]+)*$"), 1, 39)
);

checked_string!(
    /// A free-form search tag, 2–24 bytes.
    Tag,
    |t| slug(t, 2, 24),
    string_schema("Search tag.", Some(SLUG), 2, 24)
);

checked_string!(
    /// A collection slug: the `collections/<slug>.toml` file stem, 1–48 bytes.
    Slug,
    |t| slug(t, 1, 48),
    string_schema("Collection slug.", Some(SLUG), 1, 48)
);

checked_string!(
    /// A declared slash command name: lowercase letters, digits, `-` and `_`, 1–32 bytes.
    CommandName,
    |t| {
        let ok = (1..=32).contains(&t.len())
            && t.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        ok.then_some(())
            .ok_or_else(|| "use 1-32 of a-z, 0-9, - and _".to_owned())
    },
    string_schema("Slash command name.", Some(r"^[a-z0-9_-]{1,32}$"), 1, 32)
);

checked_string!(
    /// An advisory id: `ZBA-YYYY-NNNN` (four or more digits after the year).
    AdvisoryId,
    |t| {
        let rest = t.strip_prefix("ZBA-").unwrap_or_default();
        let ok = rest.split_once('-').is_some_and(|(year, n)| {
            year.len() == 4
                && (4..=8).contains(&n.len())
                && year.bytes().chain(n.bytes()).all(|b| b.is_ascii_digit())
        });
        ok.then_some(())
            .ok_or_else(|| "use ZBA-YYYY-NNNN".to_owned())
    },
    string_schema("Advisory id.", Some(r"^ZBA-[0-9]{4}-[0-9]{4,8}$"), 13, 17)
);

checked_string!(
    /// A component `custom_id` in a preview, 1–100 bytes.
    CustomId,
    |t| (1..=100)
        .contains(&t.len())
        .then_some(())
        .ok_or_else(|| "use 1-100 bytes".to_owned()),
    string_schema("Component custom_id.", None, 1, 100)
);
