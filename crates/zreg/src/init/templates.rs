//! Files `zreg init` writes into a new registry besides `registry.toml`: the bot-repo
//! templates (workflows, pull request template, CONTRIBUTING, SECURITY, CODEOWNERS).
//!
//! To add one, put the file under `templates/bot-repo/` at the repository root and add an
//! entry to [`TEMPLATES`] (in `templates/list.rs`) with `include_str!`, for example:
//!
//! ```ignore
//! Template {
//!     path: ".github/workflows/validate.yml",
//!     contents: include_str!("../../../../../templates/bot-repo/.github/workflows/validate.yml"),
//!     profile: None,
//! },
//! ```
//!
//! `path` is relative to the new registry and uses `/`. `zreg init` never replaces an
//! existing file and refuses a path that is absolute or contains `..`. In `contents`, these
//! markers are replaced (they never clash with GitHub's `${{ ... }}` expressions):
//!
//! | Marker | Value |
//! |---|---|
//! | `{{zreg:name}}` | `--name` |
//! | `{{zreg:profile}}` | `official`, `community` or `private` |
//! | `{{zreg:catalog_url}}` | the catalog URL written to `registry.toml` |
//! | `{{zreg:owner}}` | `--source-owner`, or `OWNER` when not given |
//! | `{{zreg:repo}}` | the new registry's directory name |

mod list;

use zaun_registry::spec::Profile;

pub use list::TEMPLATES;

/// One file `zreg init` writes.
#[derive(Debug, Clone, Copy)]
pub struct Template {
    /// Where, relative to the new registry, with `/` separators.
    pub path: &'static str,
    /// The text, with `{{zreg:…}}` markers.
    pub contents: &'static str,
    /// Only for this profile; `None` for every profile.
    pub profile: Option<Profile>,
}

/// The values of the markers.
#[derive(Debug, Clone)]
pub struct Values<'a> {
    /// `--name`.
    pub name: &'a str,
    /// The profile.
    pub profile: &'a str,
    /// The catalog URL.
    pub catalog_url: &'a str,
    /// The GitHub owner.
    pub owner: &'a str,
    /// The directory name.
    pub repo: &'a str,
}

/// `contents` with every marker replaced.
pub fn fill(contents: &str, v: &Values<'_>) -> String {
    contents
        .replace("{{zreg:name}}", v.name)
        .replace("{{zreg:profile}}", v.profile)
        .replace("{{zreg:catalog_url}}", v.catalog_url)
        .replace("{{zreg:owner}}", v.owner)
        .replace("{{zreg:repo}}", v.repo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_filled_and_github_expressions_kept() {
        let v = Values {
            name: "N",
            profile: "community",
            catalog_url: "https://x.example/catalog.json",
            owner: "o",
            repo: "r",
        };
        let text = "{{zreg:name}} ${{ github.sha }} {{zreg:owner}}/{{zreg:repo}} {{zreg:profile}} {{zreg:catalog_url}}";
        assert_eq!(
            fill(text, &v),
            "N ${{ github.sha }} o/r community https://x.example/catalog.json"
        );
        for t in TEMPLATES {
            assert!(
                !t.path.starts_with('/') && !t.path.split('/').any(|s| s == ".." || s.is_empty())
            );
        }
    }

    #[test]
    fn each_profile_writes_each_path_once_and_never_registry_toml() {
        for profile in [Profile::Official, Profile::Community, Profile::Private] {
            let mut seen = std::collections::BTreeSet::new();
            for t in TEMPLATES
                .iter()
                .filter(|t| t.profile.is_none_or(|p| p == profile))
            {
                assert_ne!(t.path, "registry.toml");
                assert!(seen.insert(t.path), "{profile:?} writes {} twice", t.path);
            }
            for path in [
                ".github/workflows/validate.yml",
                ".github/CODEOWNERS",
                "CONTRIBUTING.md",
            ] {
                assert!(seen.contains(path), "{profile:?} misses {path}");
            }
        }
    }

    #[test]
    fn templates_leave_no_unknown_marker() {
        let v = Values {
            name: "N",
            profile: "private",
            catalog_url: "https://x.example/catalog.json",
            owner: "o",
            repo: "r",
        };
        for t in TEMPLATES {
            assert!(!fill(t.contents, &v).contains("{{zreg:"), "{}", t.path);
        }
    }
}
