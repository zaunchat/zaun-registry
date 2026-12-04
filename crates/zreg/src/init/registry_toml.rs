//! The text of a new `registry.toml`, checked by reading it back with the registry's own
//! rules (with any placeholder key swapped for a real one just for that check).

use zaun_community_protocol::b64;
use zaun_registry::Diagnostic;
use zaun_registry::keys::{KeyKind, PublicKeyFile, SecretKeyFile};
use zaun_registry::spec::{RegistryConfig, read};

use super::{Args, ProfileArg};
use crate::fail::Fail;
use crate::keyarg::registry_key;
use crate::tree::{OFFICIAL_PLACEHOLDER, REGISTRY_PLACEHOLDER};

/// Where the official registry publishes its catalog.
pub const OFFICIAL_CATALOG: &str = "https://zaunchat.github.io/official-bots/catalog.json";

/// A new `registry.toml`.
#[derive(Debug)]
pub struct Made {
    /// Its text.
    pub text: String,
    /// The catalog URL in it.
    pub catalog_url: String,
    /// Whether it holds a placeholder key.
    pub placeholders: bool,
    /// Why the values do not make a valid file.
    pub problem: Option<Diagnostic>,
}

fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

/// The text for `args`, for the GitHub repository `owner/repo` when the owner is known.
pub fn text(args: &Args, repo: &str, owner: Option<&str>) -> Result<Made, Fail> {
    let base = args.url.trim_end_matches('/');
    let catalog_url = if base.ends_with(".json") {
        base.to_owned()
    } else {
        format!("{base}/catalog.json")
    };
    let key = match &args.key {
        Some(path) => {
            let file = PublicKeyFile::read(path)
                .and_then(|f| f.expect_kind(KeyKind::Registry))
                .map_err(|d| Fail::usage(format!("{}: {}", path.display(), d.message)))?;
            Some(b64::encode(file.key.as_bytes()))
        }
        None => None,
    };
    let official = match &args.official_key {
        Some(text) => {
            let k = registry_key(text)
                .map_err(|d| Fail::usage(format!("--official-key: {}", d.message)))?;
            Some(b64::encode(k.0.as_bytes()))
        }
        None => None,
    };
    let mut out = String::from(
        "# registry.toml: this registry's identity and policy.\n# Format: https://github.com/zaunchat/zaun-registry/blob/main/schemas/registry.schema.json\nspec = 1\n",
    );
    out.push_str(&format!(
        "name = {}\nprofile = \"{}\"\n",
        quoted(&args.name),
        args.profile.as_str()
    ));
    out.push_str("# The public key that signs catalog.json: the `key` of the .pub file `zreg keygen` writes.\n");
    out.push_str(&format!(
        "key = \"{}\"\n",
        key.as_deref().unwrap_or(REGISTRY_PLACEHOLDER)
    ));
    out.push_str(&format!("catalog_url = {}\n", quoted(&catalog_url)));
    if let Some(owner) = owner {
        out.push_str(&format!(
            "homepage = {}\n",
            quoted(&format!("https://github.com/{owner}/{repo}"))
        ));
    }
    out.push_str(
        "\n# Every policy field has a default; see the registry specification.\n[policy]\n",
    );
    let mut placeholders = key.is_none();
    if args.profile == ProfileArg::Community {
        placeholders |= official.is_none();
        out.push_str(
            "\n# The official registry, whose app ids this registry refuses.\n[policy.official]\n",
        );
        out.push_str(&format!("catalog_url = {}\n", quoted(&args.official_url)));
        out.push_str(&format!(
            "key = \"{}\"\n",
            official.as_deref().unwrap_or(OFFICIAL_PLACEHOLDER)
        ));
    }
    let problem = check(&out)?;
    Ok(Made {
        text: out,
        catalog_url,
        placeholders,
        problem,
    })
}

/// Reads `text` back with placeholders replaced by a throwaway key.
fn check(text: &str) -> Result<Option<Diagnostic>, Fail> {
    let (_, public) =
        SecretKeyFile::generate(KeyKind::Registry).map_err(|d| Fail::usage(d.message))?;
    let real = b64::encode(public.key.as_bytes());
    let probe = text
        .replace(
            &format!("\"{REGISTRY_PLACEHOLDER}\""),
            &format!("\"{real}\""),
        )
        .replace(
            &format!("\"{OFFICIAL_PLACEHOLDER}\""),
            &format!("\"{real}\""),
        );
    Ok(read::<RegistryConfig>("registry.toml", probe.as_bytes()).err())
}
