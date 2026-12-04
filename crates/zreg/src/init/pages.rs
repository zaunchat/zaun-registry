//! The GitHub owner and repository a registry's GitHub Pages URL names.

/// The owner and repository a GitHub Pages URL names: `https://<owner>.github.io/<repo>/`.
pub fn parts(url: &str) -> (Option<String>, Option<String>) {
    let Ok(u) = url::Url::parse(url) else {
        return (None, None);
    };
    let owner = u
        .host_str()
        .and_then(|h| h.strip_suffix(".github.io"))
        .filter(|o| !o.is_empty() && !o.contains('.'))
        .map(str::to_owned);
    let repo = owner
        .as_ref()
        .and(u.path_segments())
        .and_then(|mut s| s.next())
        .filter(|r| !r.is_empty() && !r.ends_with(".json"))
        .map(str::to_owned);
    (owner, repo)
}
