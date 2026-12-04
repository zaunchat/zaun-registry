//! Inputs named by a local path or an `https://` URL, read with a size cap. URLs are
//! fetched with the registry's download rules (https only, public addresses, no
//! credentials, a byte cap), with no redirect to another host.

use std::io::Read;
use std::path::{Path, PathBuf};

use url::Url;
use zaun_registry::fetch::{Fetch, FetchPolicy};
use zaun_registry::spec::HostName;
use zaun_registry::{Diagnostic, ErrorCode};

use crate::fail::Fail;

/// A file or an https URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A local file.
    Path(PathBuf),
    /// An https URL.
    Url(Url),
}

impl Source {
    /// Reads `text` as an https URL when it starts with a scheme, else as a path.
    pub fn parse(text: &str) -> Result<Self, Fail> {
        if text.starts_with("https://") {
            let url = Url::parse(text).map_err(|e| Fail::usage(format!("{text}: {e}")))?;
            return Ok(Self::Url(url));
        }
        if text.contains("://") {
            return Err(Fail::usage(format!(
                "{text}: only https:// URLs are fetched"
            )));
        }
        Ok(Self::Path(PathBuf::from(text)))
    }

    /// The same name with `suffix` appended (`catalog.json` to `catalog.json.sig`).
    pub fn with_suffix(&self, suffix: &str) -> Self {
        match self {
            Self::Path(p) => {
                let mut s = p.clone().into_os_string();
                s.push(suffix);
                Self::Path(PathBuf::from(s))
            }
            Self::Url(u) => {
                let mut u = u.clone();
                u.set_path(&format!("{}{suffix}", u.path()));
                Self::Url(u)
            }
        }
    }

    /// `rel` next to this file (in the same directory).
    pub fn sibling(&self, rel: &str) -> Result<Self, Fail> {
        match self {
            Self::Path(p) => Ok(Self::Path(p.parent().unwrap_or(Path::new(".")).join(rel))),
            Self::Url(u) => u
                .join(rel)
                .map(Self::Url)
                .map_err(|e| Fail::usage(format!("{u}: {e}"))),
        }
    }

    /// Reads at most `max` bytes; a larger input is an `E-LIMIT` finding. A local file that
    /// cannot be read is a [`Fail`]; a URL that cannot be fetched is an `E-FETCH` finding.
    pub fn read(&self, max: usize, fetch: &dyn Fetch) -> Result<Result<Vec<u8>, Diagnostic>, Fail> {
        match self {
            Self::Path(p) => read_capped(p, max),
            Self::Url(u) => Ok(fetch.get(u.as_str(), &small(u, max)?).map(|f| f.bytes)),
        }
    }

    /// As [`Source::read`], except that nothing there is `Ok(Ok(None))`: a local file that
    /// does not exist, or a URL that answers HTTP 404.
    pub fn find(
        &self,
        max: usize,
        fetch: &dyn Fetch,
    ) -> Result<Result<Option<Vec<u8>>, Diagnostic>, Fail> {
        match self {
            Self::Path(p) if !p.exists() => Ok(Ok(None)),
            Self::Path(p) => Ok(read_capped(p, max)?.map(Some)),
            Self::Url(u) => Ok(fetch
                .find(u.as_str(), &small(u, max)?)
                .map(|f| f.map(|f| f.bytes))),
        }
    }
}

/// The small-fetch policy for `u`: its own host only, at most `max` bytes.
fn small(u: &Url, max: usize) -> Result<FetchPolicy, Fail> {
    let host: HostName = u
        .host_str()
        .unwrap_or_default()
        .parse()
        .map_err(|e| Fail::usage(format!("{u}: {e}")))?;
    let cap = u64::try_from(max).unwrap_or(u64::MAX);
    Ok(FetchPolicy::small(host.clone(), vec![host], cap))
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path(p) => write!(f, "{}", p.display()),
            Self::Url(u) => write!(f, "{u}"),
        }
    }
}

/// Reads a local file of at most `max` bytes; a larger file is an `E-LIMIT` finding.
pub fn read_capped(path: &Path, max: usize) -> Result<Result<Vec<u8>, Diagnostic>, Fail> {
    let mut bytes = Vec::new();
    let cap = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    std::fs::File::open(path)
        .and_then(|f| f.take(cap).read_to_end(&mut bytes))
        .map_err(|e| Fail::io(path.display(), e))?;
    if bytes.len() > max {
        let msg = format!("{} is larger than {max} bytes", path.display());
        return Ok(Err(Diagnostic::error(ErrorCode::Limit, msg)));
    }
    Ok(Ok(bytes))
}

/// Reads a local file of at most `max` bytes, or fails.
pub fn read_file(path: &Path, max: usize) -> Result<Vec<u8>, Fail> {
    read_capped(path, max)?.map_err(|d| Fail::usage(d.message))
}

/// The network fetcher.
pub fn network() -> zaun_registry::fetch::HttpFetch {
    zaun_registry::fetch::HttpFetch::new()
}
