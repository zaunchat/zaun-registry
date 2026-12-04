//! The download rules around single requests: URL checks for the first request and every
//! redirect, the address check, and the redirect count.

use std::net::IpAddr;

use url::{Host, Url};

use super::{Fetch, FetchPolicy, Fetched, Reply, addr::is_public};
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::HostName;

fn fetch_error(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(ErrorCode::Fetch, message)
}

/// Checks `url` for hop `hop` (0 is the first request): https, no user info, no port, a
/// DNS host in the allowed list. Returns the host.
fn check_url<'u>(url: &'u Url, hop: usize, policy: &FetchPolicy) -> Result<&'u str, Diagnostic> {
    let (allowed, code, what) = if hop == 0 {
        (&policy.hosts, ErrorCode::Fetch, "the URL")
    } else {
        (&policy.redirect_hosts, ErrorCode::Redirect, "a redirect")
    };
    let refuse = |why: &str| Diagnostic::error(code, format!("{what} {url} is refused: {why}"));
    if url.scheme() != "https" {
        return Err(refuse("only https:// is fetched"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(refuse("it carries a user name or password"));
    }
    if url.port().is_some() {
        return Err(refuse("it names a port"));
    }
    let host = match url.host() {
        Some(Host::Domain(d)) => d,
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => return Err(refuse("it names an IP address")),
        None => return Err(refuse("it has no host")),
    };
    let named = host.parse::<HostName>().map_err(|e| refuse(&e))?;
    if !allowed.contains(&named) {
        let list = allowed
            .iter()
            .map(HostName::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(refuse(&format!(
            "{host} is not one of the allowed hosts ({list})"
        )));
    }
    Ok(host)
}

/// Resolves `host` and refuses any non-public address unless the policy allows it.
fn addresses<F: Fetch + ?Sized>(
    f: &F,
    host: &str,
    policy: &FetchPolicy,
) -> Result<Vec<IpAddr>, Diagnostic> {
    let addrs = f.resolve(host)?;
    if addrs.is_empty() {
        return Err(fetch_error(format!("{host} resolves to no address")));
    }
    if let Some(bad) = addrs
        .iter()
        .find(|ip| !policy.allow_private && !is_public(**ip))
    {
        return Err(fetch_error(format!(
            "{host} resolves to {bad}, which is not a public address"
        ))
        .with_hint("Registries fetch only from public addresses; a private registry must say it is private."));
    }
    Ok(addrs)
}

/// Fetches `start` under `policy`, following allowed redirects. `Ok(None)` when the last
/// answer is HTTP 404 and `missing_ok`; any other status is an error.
pub(super) fn follow<F: Fetch + ?Sized>(
    f: &F,
    start: &str,
    policy: &FetchPolicy,
    missing_ok: bool,
) -> Result<Option<Fetched>, Diagnostic> {
    let mut url =
        Url::parse(start).map_err(|e| fetch_error(format!("{start:?} is not a URL: {e}")))?;
    for hop in 0..=policy.max_redirects {
        let host = check_url(&url, hop, policy)?;
        // Through a proxy, the proxy looks the name up and connects: nothing is resolved
        // here, so there is no address to check.
        let addrs = if f.via_proxy() {
            Vec::new()
        } else {
            addresses(f, host, policy)?
        };
        match f.exchange(&url, &addrs, policy)? {
            Reply::Body(bytes) => {
                if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > policy.max_bytes {
                    return Err(over_limit(policy.max_bytes));
                }
                return Ok(Some(Fetched { url, bytes }));
            }
            Reply::Redirect(location) => {
                url = url.join(&location).map_err(|e| {
                    Diagnostic::error(
                        ErrorCode::Redirect,
                        format!("redirect to {location:?}: {e}"),
                    )
                })?;
            }
            Reply::Status(404) if missing_ok => return Ok(None),
            Reply::Status(status) => {
                return Err(fetch_error(format!("{url} answered HTTP {status}")));
            }
        }
    }
    Err(Diagnostic::error(
        ErrorCode::Redirect,
        format!("{start} redirects more than {} times", policy.max_redirects),
    ))
}

/// `E-LIMIT` for a body over `max` bytes.
pub(super) fn over_limit(max: u64) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::Limit,
        format!("the download is larger than {max} bytes"),
    )
    .with_hint("Check the URL points at the right file; the registry caps download size.")
}
