//! `https://` links. One type covers every link a registry file or catalog holds, so the same
//! rules guard what people click and what tools fetch.

use super::checked::{checked_string, string_schema};
use super::host::host_name;
use super::limits::LINK_BYTES_MAX;

/// The authority of `text` after `https://`: everything up to the first `/`, `?` or `#`.
fn authority(text: &str) -> &str {
    let rest = text.get("https://".len()..).unwrap_or_default();
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

fn https(text: &str) -> Result<(), String> {
    if text.len() > LINK_BYTES_MAX {
        return Err(format!("use at most {LINK_BYTES_MAX} bytes"));
    }
    if !text.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return Err("use printable ASCII only; percent-encode anything else".to_owned());
    }
    if !text.starts_with("https://") {
        return Err("must start with https://".to_owned());
    }
    if text.contains('\\') {
        return Err("no backslash in a link".to_owned());
    }
    let host = authority(text);
    if host.contains('@') {
        return Err("no user name or password in a link".to_owned());
    }
    if host.contains(':') {
        return Err("no port in a link".to_owned());
    }
    host_name(host)?;
    // The WHATWG parser that browsers and fetchers use must see the same host.
    let parsed = url::Url::parse(text).map_err(|e| format!("not a valid URL: {e}"))?;
    if parsed.host_str() != Some(host) || parsed.port().is_some() || !parsed.username().is_empty() {
        return Err("the host is ambiguous".to_owned());
    }
    Ok(())
}

checked_string!(
    /// An `https://` link: printable ASCII, at most 2048 bytes, a lowercase DNS host name (no
    /// IP address, no `localhost`), no port, no user info, no backslash.
    HttpsUrl,
    https,
    string_schema(
        "https:// link with a DNS host name.",
        Some(r"^https://[a-z0-9.-]+([/?#][\x21-\x5b\x5d-\x7e]*)?$"),
        12,
        LINK_BYTES_MAX
    )
);

impl HttpsUrl {
    /// The host name, like `github.com`.
    #[must_use]
    pub fn host(&self) -> &str {
        authority(self.as_str())
    }

    /// The path, query and fragment after the host (empty when there is none).
    #[must_use]
    pub fn path(&self) -> &str {
        self.as_str()
            .get("https://".len() + self.host().len()..)
            .unwrap_or_default()
    }
}
