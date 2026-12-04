//! Fetching packages, catalogs, histories and namespace proofs with the registry's download
//! rules: https only, the first request to an allowed host and every redirect (at most 3)
//! only to a redirect host, no user info or port, every resolved address checked before
//! connecting (no loopback, private or link-local address unless the registry is private),
//! connect and whole-request timeouts, a byte cap enforced while reading, no cookies and no
//! credentials. Any failure is an error; nothing passes on a failed fetch (SEC-43).
//!
//! A [`Fetch`] supplies one exchange at a time ([`Fetch::resolve`], [`Fetch::exchange`]);
//! the rules in [`Fetch::get`] are shared, so [`MockFetch`] in tests runs the same checks
//! as `HttpFetch` on the network. `HttpFetch` needs the `net` feature (on by default) and
//! a native target.

mod addr;
mod follow;
#[cfg(all(feature = "net", not(target_arch = "wasm32")))]
mod http;
mod mock;
mod policy;

use std::net::IpAddr;

use url::Url;

pub use addr::is_public;
#[cfg(all(feature = "net", not(target_arch = "wasm32")))]
pub use http::HttpFetch;
pub use mock::{MockFetch, MockReply};
pub use policy::FetchPolicy;

use crate::error::Diagnostic;

/// A body that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The URL the body came from, after redirects.
    pub url: Url,
    /// The body, at most the policy's `max_bytes`.
    pub bytes: Vec<u8>,
}

/// The answer to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// A 2xx response's body, read up to the byte cap.
    Body(Vec<u8>),
    /// A redirect (3xx) to the `Location`, which may be relative.
    Redirect(String),
    /// Any other status.
    Status(u16),
}

/// A way to make single requests. [`Fetch::get`] applies the download rules around them.
pub trait Fetch {
    /// The addresses `host` resolves to.
    ///
    /// # Errors
    /// `E-FETCH` when it does not resolve.
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, Diagnostic>;

    /// One `GET` of `url` that connects only to `addrs` (already checked), follows no
    /// redirect and reads at most `policy.max_bytes` of the body.
    ///
    /// # Errors
    /// `E-FETCH` for a failure or timeout; `E-LIMIT` for a body over the cap.
    fn exchange(
        &self,
        url: &Url,
        addrs: &[IpAddr],
        policy: &FetchPolicy,
    ) -> Result<Reply, Diagnostic>;

    /// Fetches `url` under `policy`.
    ///
    /// # Errors
    /// `E-FETCH` for a refused URL or address, a failure, a timeout or a status other than
    /// 2xx; `E-REDIRECT` for a redirect that is not allowed or one too many; `E-LIMIT` for a
    /// body over the cap.
    fn get(&self, url: &str, policy: &FetchPolicy) -> Result<Fetched, Diagnostic> {
        follow::follow(self, url, policy)
    }
}
