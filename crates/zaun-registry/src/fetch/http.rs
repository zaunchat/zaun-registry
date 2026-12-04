//! [`Fetch`] over the network with `ureq` (blocking, rustls). Each request connects only to
//! the addresses that were checked, follows no redirect itself and sends no cookies or
//! credentials. It accepts gzip, which ureq decodes; the byte cap counts the decoded bytes,
//! so it still bounds what is stored, and the request timeout bounds the work. No request is
//! conditional (`If-None-Match`): nothing is cached between runs to revalidate.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

use ureq::http::Uri;
use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, Proxy};
use url::Url;

use super::follow::over_limit;
use super::{Fetch, FetchPolicy, Reply};
use crate::error::{Diagnostic, ErrorCode};

/// The User-Agent: names the tool, never the registry, host or person.
const USER_AGENT: &str = "zaun-registry";

/// Fetches over https with `ureq`, optionally through a proxy. Its `Debug` and its errors
/// never show the proxy's user name or password.
#[derive(Clone, Default)]
pub struct HttpFetch {
    proxy: Option<String>,
}

impl std::fmt::Debug for HttpFetch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpFetch")
            .field("proxy", &self.proxy.as_deref().map(shown))
            .finish()
    }
}

/// `proxy` as it may be shown: everything up to its last `@` (a user name and password,
/// even one that is not percent-encoded) replaced by `***`.
fn shown(proxy: &str) -> String {
    let (scheme, rest) = match proxy.split_once("://") {
        Some((s, r)) => (format!("{s}://"), r),
        None => (String::new(), proxy),
    };
    match rest.rsplit_once('@') {
        Some((_, host)) => format!("{scheme}***@{host}"),
        None => proxy.to_owned(),
    }
}

impl HttpFetch {
    /// A direct fetcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes requests through `proxy` (`http://…`, `https://…`, `socks5h://…`,
    /// `socks4a://…`). The proxy looks every host name up and connects: no name is resolved
    /// here, so no address is checked ([`Fetch::via_proxy`]); the host lists still apply. A
    /// proxy that needs names resolved locally (`socks5://`, `socks4://`) is refused when a
    /// request is made.
    #[must_use]
    pub fn with_proxy(proxy: impl Into<String>) -> Self {
        Self {
            proxy: Some(proxy.into()),
        }
    }
}

/// Answers every lookup with the addresses that were checked.
#[derive(Debug)]
struct Pinned(Vec<SocketAddr>);

impl Resolver for Pinned {
    fn resolve(
        &self,
        _: &Uri,
        _: &ureq::config::Config,
        _: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut out = self.empty();
        for a in &self.0 {
            if out.try_push(*a).is_err() {
                break;
            }
        }
        if out.is_empty() {
            Err(ureq::Error::HostNotFound)
        } else {
            Ok(out)
        }
    }
}

fn fail(url: &Url, e: &ureq::Error) -> Diagnostic {
    let why = match e {
        ureq::Error::Timeout(t) => format!("timed out ({t})"),
        other => other.to_string(),
    };
    Diagnostic::error(ErrorCode::Fetch, format!("{url}: {why}"))
}

/// `p` as a proxy that resolves names itself.
fn proxy(p: &str) -> Result<Proxy, Diagnostic> {
    let proxy = Proxy::new(p)
        .map_err(|e| Diagnostic::error(ErrorCode::Fetch, format!("proxy {:?}: {e}", shown(p))))?;
    if proxy.resolve_target() {
        return Err(Diagnostic::error(
            ErrorCode::Fetch,
            format!(
                "proxy {:?} needs host names resolved on this machine",
                shown(p)
            ),
        )
        .with_hint("Use socks5h:// (or socks4a://, or an http:// proxy) so the proxy resolves names itself."));
    }
    Ok(proxy)
}

impl HttpFetch {
    fn agent(&self, addrs: &[IpAddr], policy: &FetchPolicy) -> Result<Agent, Diagnostic> {
        let proxy = self.proxy.as_deref().map(proxy).transpose()?;
        let pinned = proxy.is_none();
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .accept_encoding("gzip")
            .timeout_connect(Some(policy.connect_timeout))
            .timeout_global(Some(policy.timeout))
            .proxy(proxy)
            .build();
        let sockets = addrs.iter().map(|ip| SocketAddr::new(*ip, 443)).collect();
        Ok(if pinned {
            Agent::with_parts(config, DefaultConnector::default(), Pinned(sockets))
        } else {
            Agent::new_with_config(config)
        })
    }
}

impl Fetch for HttpFetch {
    /// The addresses of `host`; none, without a lookup, through a proxy.
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, Diagnostic> {
        if self.proxy.is_some() {
            return Ok(Vec::new());
        }
        (host, 443)
            .to_socket_addrs()
            .map(|it| it.map(|a| a.ip()).collect())
            .map_err(|e| {
                Diagnostic::error(ErrorCode::Fetch, format!("{host} does not resolve: {e}"))
            })
    }

    fn via_proxy(&self) -> bool {
        self.proxy.is_some()
    }

    fn exchange(
        &self,
        url: &Url,
        addrs: &[IpAddr],
        policy: &FetchPolicy,
    ) -> Result<Reply, Diagnostic> {
        let agent = self.agent(addrs, policy)?;
        let response = agent.get(url.as_str()).call().map_err(|e| fail(url, &e))?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| {
                    Diagnostic::error(
                        ErrorCode::Redirect,
                        format!("{url}: a redirect without a Location"),
                    )
                })?;
            return Ok(Reply::Redirect(location.to_owned()));
        }
        if !status.is_success() {
            return Ok(Reply::Status(status.as_u16()));
        }
        let body = response
            .into_body()
            .with_config()
            .limit(policy.max_bytes)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => over_limit(policy.max_bytes),
                other => fail(url, &other),
            })?;
        Ok(Reply::Body(body))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::spec::HostName;

    fn policy() -> FetchPolicy {
        let host: HostName = "registry.invalid".parse().unwrap();
        FetchPolicy::small(host.clone(), vec![host], 1024)
    }

    #[test]
    fn no_local_lookup_through_a_proxy() {
        // A name that cannot resolve anywhere: a local lookup would fail with "does not
        // resolve". Through the proxy the request goes to the proxy (here a closed port).
        let p = HttpFetch::with_proxy("http://127.0.0.1:9");
        assert!(p.via_proxy());
        assert_eq!(p.resolve("registry.invalid").unwrap(), Vec::<IpAddr>::new());
        let e = p
            .get("https://registry.invalid/catalog.json", &policy())
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Fetch);
        assert!(!e.message.contains("does not resolve"), "{e:?}");
        assert!(!e.message.contains("not a public address"), "{e:?}");
        // Nor did ureq look the name up itself: it failed connecting to the proxy.
        assert!(!e.message.contains("host not found"), "{e:?}");
        assert!(!HttpFetch::new().via_proxy());
    }

    #[test]
    fn a_proxy_that_resolves_locally_is_refused() {
        let p = HttpFetch::with_proxy("socks5://127.0.0.1:9");
        let e = p
            .get("https://registry.invalid/catalog.json", &policy())
            .unwrap_err();
        assert!(e.message.contains("resolved on this machine"), "{e:?}");
        assert!(e.hint.contains("socks5h://"), "{e:?}");
    }

    #[test]
    fn a_proxy_password_is_never_shown() {
        // Regression: the proxy URL went into error messages and `Debug` as written.
        let secret = "hunter2-proxy-secret";
        for p in [
            format!("socks5://alice:{secret}@127.0.0.1:9"),
            format!("alice:{secret}@[::1"),
            format!("http://alice:{secret}/x@proxy.lan:3128"),
        ] {
            let f = HttpFetch::with_proxy(&p);
            let e = f
                .get("https://registry.invalid/catalog.json", &policy())
                .unwrap_err();
            let all = format!("{e} {e:?} {f:?}");
            assert!(!all.contains(secret) && !all.contains("alice"), "{all}");
            assert!(all.contains("***@"), "{all}");
        }
        assert_eq!(shown("http://proxy.lan:3128/"), "http://proxy.lan:3128/");
        assert_eq!(
            shown("http://u:p@proxy.lan:3128/"),
            "http://***@proxy.lan:3128/"
        );
        assert_eq!(shown("u:p@proxy.lan:3128"), "***@proxy.lan:3128");
    }
}
