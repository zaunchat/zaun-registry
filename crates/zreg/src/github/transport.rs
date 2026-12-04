//! HTTPS requests to the GitHub REST API: one fixed host, `GITHUB_TOKEN` as a bearer token,
//! no redirects, timeouts, a cap on every response body, and retries with backoff for
//! transient failures. Errors never include the token or request headers.

use std::time::Duration;

use ureq::Agent;
use zaun_registry::{Diagnostic, ErrorCode};

/// The API's base URL.
pub const API: &str = "https://api.github.com";
/// The largest response body read, bytes.
pub const BODY_MAX: u64 = 4 << 20;
/// Attempts per request (the first and three retries).
const ATTEMPTS: u32 = 4;

/// One response: its status, body and the path of the next page, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The HTTP status.
    pub status: u16,
    /// The body, at most [`BODY_MAX`] bytes.
    pub body: Vec<u8>,
    /// The `rel="next"` link of `Link`, as a path under the API base.
    pub next: Option<String>,
}

/// Makes one `GET` of a path under the API base (starting with `/`).
pub trait Transport {
    /// The response to `GET <base><path>`.
    ///
    /// # Errors
    /// `E-FETCH` when no answer could be had.
    fn get(&self, path: &str) -> Result<Page, Diagnostic>;
}

fn fetch_error(path: &str, why: impl std::fmt::Display) -> Diagnostic {
    Diagnostic::error(ErrorCode::Fetch, format!("GitHub API {path}: {why}"))
        .with_hint("Retry once GitHub answers; validation never passes without it.")
}

/// The real transport.
pub struct Http {
    base: String,
    token: String,
    agent: Agent,
    sleep: fn(Duration),
}

impl std::fmt::Debug for Http {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Http")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Http {
    /// A transport to `base` with `token`.
    pub fn new(base: &str, token: String) -> Self {
        let agent = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            // Never through a proxy from the environment: the token goes only to the API.
            .proxy(None)
            .user_agent("zaun-registry")
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into();
        Self {
            base: base.trim_end_matches('/').to_owned(),
            token,
            agent,
            sleep: std::thread::sleep,
        }
    }

    fn once(&self, path: &str) -> Result<Page, Diagnostic> {
        let url = format!("{}{path}", self.base);
        let mut response = self
            .agent
            .get(&url)
            .header("Authorization", &format!("Bearer {}", self.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| fetch_error(path, e))?;
        let status = response.status().as_u16();
        let link = response
            .headers()
            .get("link")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = response
            .body_mut()
            .with_config()
            .limit(BODY_MAX)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => {
                    fetch_error(path, format!("the answer is over {BODY_MAX} bytes"))
                }
                other => fetch_error(path, other),
            })?;
        let next = match link.as_deref().and_then(next_link) {
            None => None,
            Some(n) => Some(
                n.strip_prefix(&self.base)
                    .filter(|p| p.starts_with('/'))
                    .map(str::to_owned)
                    .ok_or_else(|| fetch_error(path, "the next page is not on the API host"))?,
            ),
        };
        Ok(Page { status, body, next })
    }
}

impl Transport for Http {
    fn get(&self, path: &str) -> Result<Page, Diagnostic> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let result = self.once(path);
            let again = match &result {
                // A 403 is retried too: GitHub's secondary rate limit answers 403. A real
                // permission error fails again and is reported after the last attempt.
                Ok(p) => matches!(p.status, 403 | 429 | 500 | 502 | 503 | 504),
                Err(_) => true,
            };
            if !again || attempt >= ATTEMPTS {
                return result;
            }
            (self.sleep)(Duration::from_secs(1 << (attempt - 1)));
        }
    }
}

/// The URL of `rel="next"` in a `Link` header.
pub fn next_link(header: &str) -> Option<&str> {
    header.split(',').find_map(|part| {
        let (url, params) = part.trim().split_once(';')?;
        let next = params.split(';').any(|p| p.trim() == "rel=\"next\"");
        next.then(|| url.trim().strip_prefix('<')?.strip_suffix('>'))?
    })
}

#[cfg(test)]
mod tests {
    use super::next_link;

    #[test]
    fn the_next_link_is_found() {
        let h = r#"<https://api.github.com/x?page=2>; rel="next", <https://api.github.com/x?page=5>; rel="last""#;
        assert_eq!(next_link(h), Some("https://api.github.com/x?page=2"));
        assert_eq!(
            next_link(r#"<https://api.github.com/x?page=1>; rel="prev""#),
            None
        );
    }
}
