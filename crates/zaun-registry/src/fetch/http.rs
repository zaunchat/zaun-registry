//! [`Fetch`] over the network with `ureq` (blocking, rustls). Each request connects only to
//! the addresses that were checked, follows no redirect itself, sends no cookies or
//! credentials and asks for no content encoding, so the byte cap counts what is stored.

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

/// Fetches over https with `ureq`, optionally through a proxy.
#[derive(Debug, Clone, Default)]
pub struct HttpFetch {
    proxy: Option<String>,
}

impl HttpFetch {
    /// A direct fetcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes requests through `proxy` (`http://…`, `socks5h://…`). Each host name is still
    /// resolved and checked here first, but the proxy then resolves it again itself, so the
    /// address check only holds as far as the proxy can be trusted.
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

impl HttpFetch {
    fn agent(&self, addrs: &[IpAddr], policy: &FetchPolicy) -> Result<Agent, Diagnostic> {
        let proxy =
            match &self.proxy {
                Some(p) => Some(Proxy::new(p).map_err(|e| {
                    Diagnostic::error(ErrorCode::Fetch, format!("proxy {p:?}: {e}"))
                })?),
                None => None,
            };
        let pinned = proxy.is_none();
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .accept_encoding("identity")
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
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, Diagnostic> {
        (host, 443)
            .to_socket_addrs()
            .map(|it| it.map(|a| a.ip()).collect())
            .map_err(|e| {
                Diagnostic::error(ErrorCode::Fetch, format!("{host} does not resolve: {e}"))
            })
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
