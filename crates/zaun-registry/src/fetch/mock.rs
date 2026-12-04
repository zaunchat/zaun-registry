//! A scripted [`Fetch`] for tests: fixed answers per URL and fixed addresses per host, with
//! every request recorded. It runs under the same rules as the network fetcher.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Mutex;

use url::Url;

use super::follow::over_limit;
use super::{Fetch, FetchPolicy, Reply};
use crate::error::{Diagnostic, ErrorCode};

/// Where every host resolves unless told otherwise: a public address.
const PUBLIC: IpAddr = IpAddr::V4(Ipv4Addr::new(140, 82, 112, 3));

/// The scripted answer to one URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MockReply {
    /// 200 with this body.
    Body(Vec<u8>),
    /// A redirect to this `Location`.
    Redirect(String),
    /// This status, with no body.
    Status(u16),
    /// The connection fails with this message.
    Fail(String),
    /// The request times out.
    Timeout,
}

/// A scripted fetcher. A URL with no answer fails, so a test never passes by accident.
#[derive(Debug, Default)]
pub struct MockFetch {
    replies: BTreeMap<String, MockReply>,
    dns: BTreeMap<String, Vec<IpAddr>>,
    log: Mutex<Vec<String>>,
    proxy: bool,
}

impl MockFetch {
    /// A fetcher with no answers.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers `url` (as the URL parser writes it) with `reply`.
    #[must_use]
    pub fn reply(mut self, url: &str, reply: MockReply) -> Self {
        let key = Url::parse(url).map_or_else(|_| url.to_owned(), String::from);
        self.replies.insert(key, reply);
        self
    }

    /// Makes `host` resolve to `addrs` (every host resolves to a public address otherwise).
    #[must_use]
    pub fn resolve_to(mut self, host: &str, addrs: &[IpAddr]) -> Self {
        self.dns.insert(host.to_owned(), addrs.to_vec());
        self
    }

    /// Acts as a fetcher through a proxy ([`Fetch::via_proxy`]): a host it is asked to
    /// resolve fails the test.
    #[must_use]
    pub fn through_proxy(mut self) -> Self {
        self.proxy = true;
        self
    }

    /// The URLs requested so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        self.log.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

impl Fetch for MockFetch {
    fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, Diagnostic> {
        if self.proxy {
            let msg = format!("{host} was looked up locally through a proxy");
            return Err(Diagnostic::error(ErrorCode::Fetch, msg));
        }
        Ok(self.dns.get(host).cloned().unwrap_or_else(|| vec![PUBLIC]))
    }

    fn via_proxy(&self) -> bool {
        self.proxy
    }

    fn exchange(&self, url: &Url, _: &[IpAddr], policy: &FetchPolicy) -> Result<Reply, Diagnostic> {
        if let Ok(mut log) = self.log.lock() {
            log.push(url.to_string());
        }
        let fail = |m: String| Diagnostic::error(ErrorCode::Fetch, m);
        match self.replies.get(url.as_str()) {
            None => Err(fail(format!("{url}: no such file (404)"))),
            Some(MockReply::Body(b))
                if u64::try_from(b.len()).unwrap_or(u64::MAX) > policy.max_bytes =>
            {
                Err(over_limit(policy.max_bytes))
            }
            Some(MockReply::Body(b)) => Ok(Reply::Body(b.clone())),
            Some(MockReply::Redirect(to)) => Ok(Reply::Redirect(to.clone())),
            Some(MockReply::Status(s)) => Ok(Reply::Status(*s)),
            Some(MockReply::Fail(m)) => Err(fail(format!("{url}: {m}"))),
            Some(MockReply::Timeout) => Err(fail(format!("{url}: timed out"))),
        }
    }
}
