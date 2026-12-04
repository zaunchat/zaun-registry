//! A local stand-in for publishers' download URLs, for tests and local simulation only
//! (the hidden `--packages-from DIR` option). Every release row's `url` whose last path
//! segment names a file in `DIR` is answered with that file, through [`MockFetch`], so the
//! same download rules (hosts, redirects, size cap) still apply. Any other URL fails.

use std::path::Path;

use zaun_registry::fetch::{Fetch, MockFetch, MockReply};
use zaun_registry::repo::RepoState;
use zaun_registry::spec::limits::PACKAGE_BYTES_MAX;

use crate::fail::Fail;
use crate::input::read_capped;

/// The fetcher to use: the network, or `dir`'s files at the URLs `repo`'s rows name.
pub fn fetcher(dir: Option<&Path>, repo: &RepoState) -> Result<Box<dyn Fetch>, Fail> {
    let Some(dir) = dir else {
        return Ok(Box::new(crate::input::network()));
    };
    let mut fetch = MockFetch::new();
    let cap = usize::try_from(PACKAGE_BYTES_MAX).unwrap_or(usize::MAX);
    for bot in repo.bots.values() {
        let Some(rows) = &bot.releases else { continue };
        for row in rows.releases.iter() {
            let name = row.url.as_str().rsplit('/').next().unwrap_or_default();
            let file = dir.join(name);
            if name.is_empty() || name.contains("..") || !file.is_file() {
                continue;
            }
            if let Ok(bytes) = read_capped(&file, cap)? {
                fetch = fetch.reply(row.url.as_str(), MockReply::Body(bytes));
            }
        }
    }
    Ok(Box::new(fetch))
}
