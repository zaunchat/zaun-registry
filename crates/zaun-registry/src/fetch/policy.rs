//! [`FetchPolicy`]: what one fetch may do, with the specification's profiles for packages,
//! catalogs and histories, and namespace proofs.

use std::time::Duration;

use crate::spec::limits::{
    CONNECT_TIMEOUT_SECS, NAMESPACE_PROOF_BYTES_MAX, PACKAGE_FETCH_TIMEOUT_SECS, REDIRECTS_MAX,
    SMALL_FETCH_TIMEOUT_SECS,
};
use crate::spec::{HostName, Policy};

/// What one fetch may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchPolicy {
    /// Hosts the first URL may name.
    pub hosts: Vec<HostName>,
    /// Hosts a redirect may name. A redirect to any other host is refused (`E-REDIRECT`).
    pub redirect_hosts: Vec<HostName>,
    /// Redirects followed at most.
    pub max_redirects: usize,
    /// Largest body, bytes, counted as it is read.
    pub max_bytes: u64,
    /// Longest wait to connect.
    pub connect_timeout: Duration,
    /// Longest one request may take, from connecting to the last body byte. Each redirect
    /// hop gets its own.
    pub timeout: Duration,
    /// Allow non-public addresses: only for a registry configured as private.
    pub allow_private: bool,
}

impl FetchPolicy {
    fn new(hosts: Vec<HostName>, redirect_hosts: Vec<HostName>, max_bytes: u64, secs: u64) -> Self {
        Self {
            hosts,
            redirect_hosts,
            max_redirects: REDIRECTS_MAX,
            max_bytes,
            connect_timeout: Duration::from_secs(CONNECT_TIMEOUT_SECS),
            timeout: Duration::from_secs(secs),
            allow_private: false,
        }
    }

    /// A package download in registry CI: the policy's artifact and redirect hosts and its
    /// package size cap, 600 seconds.
    #[must_use]
    pub fn package(policy: &Policy) -> Self {
        Self::new(
            policy.artifact_hosts.iter().cloned().collect(),
            policy.redirect_hosts.iter().cloned().collect(),
            policy.max_package_bytes.get(),
            PACKAGE_FETCH_TIMEOUT_SECS,
        )
    }

    /// A catalog or history file: from `host`, redirected only to `redirect_hosts`, at most
    /// `max_bytes`, 60 seconds.
    #[must_use]
    pub fn small(host: HostName, redirect_hosts: Vec<HostName>, max_bytes: u64) -> Self {
        Self::new(
            vec![host],
            redirect_hosts,
            max_bytes,
            SMALL_FETCH_TIMEOUT_SECS,
        )
    }

    /// A namespace proof from `domain`: no redirect to another host, at most 4 KiB.
    #[must_use]
    pub fn proof(domain: HostName) -> Self {
        let max = u64::try_from(NAMESPACE_PROOF_BYTES_MAX).unwrap_or(u64::MAX);
        Self::small(domain.clone(), vec![domain], max)
    }

    /// The same, allowing private addresses (a private registry's own network).
    #[must_use]
    pub const fn allowing_private(mut self) -> Self {
        self.allow_private = true;
        self
    }
}
