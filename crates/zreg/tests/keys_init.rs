//! `zreg keygen` and `zreg init`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use common::{s, tmp, zreg};

#[test]
fn keygen_writes_a_private_key_and_its_public_file_once() {
    let dir = tmp("keygen");
    let key = dir.join("registry.key");
    let run = zreg(&["--format", "json", "keygen", s(&key)]);
    assert_eq!(run.code, 0, "{run:?}");
    let id = run.json()["registry_id"].as_str().unwrap().to_owned();
    assert_eq!(id.len(), 43);
    let secret = std::fs::read_to_string(&key).unwrap();
    assert!(secret.starts_with("-----BEGIN ZAUN SECRET KEY-----\nKind: registry\n"));
    let body = secret.lines().nth(3).unwrap();
    assert!(
        !run.stdout.contains(body) && !run.stderr.contains(body),
        "the secret is never printed"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&key).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let public = std::fs::read_to_string(dir.join("registry.key.pub")).unwrap();
    assert!(public.contains("kind = \"registry\"") && public.contains(&id));
    let again = zreg(&["keygen", s(&key)]);
    assert_eq!(again.code, 2, "never overwrites: {again:?}");
    assert!(again.stderr.contains("already exists"));
    assert_eq!(std::fs::read_to_string(&key).unwrap(), secret);
}

#[test]
fn init_scaffolds_a_registry_that_validates_with_its_key() {
    let dir = tmp("init-private");
    let key = dir.join("k");
    assert_eq!(zreg(&["keygen", s(&key)]).code, 0);
    let repo = dir.join("my-bots");
    let pub_file = format!("{}.pub", s(&key));
    let run = zreg(&[
        "init",
        s(&repo),
        "--profile",
        "private",
        "--name",
        "My \"Bots\"",
        "--url",
        "https://bots.example.org/reg/",
        "--key",
        &pub_file,
        "--source-owner",
        "example",
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    for d in ["publishers", "bots", "advisories", "collections"] {
        assert!(repo.join(d).is_dir(), "{d}");
    }
    let toml = std::fs::read_to_string(repo.join("registry.toml")).unwrap();
    assert!(toml.contains("catalog_url = \"https://bots.example.org/reg/catalog.json\""));
    assert!(toml.contains("homepage = \"https://github.com/example/my-bots\""));
    assert!(
        toml.contains(r#"name = 'My "Bots"'"#) || toml.contains(r#"name = "My \"Bots\"""#),
        "{toml}"
    );
    let ok = zreg(&["validate", "--repo", s(&repo)]);
    assert_eq!(ok.code, 0, "{ok:?}");
    let again = zreg(&[
        "init",
        s(&repo),
        "--profile",
        "private",
        "--name",
        "X",
        "--url",
        "https://x.example.org",
    ]);
    assert_eq!(again.code, 2, "never replaces registry.toml: {again:?}");
}

#[test]
fn init_without_keys_writes_placeholders_validate_refuses_with_a_hint() {
    let dir = tmp("init-community");
    let repo = dir.join("community-bots");
    let run = zreg(&[
        "init",
        s(&repo),
        "--profile",
        "community",
        "--name",
        "Community",
        "--url",
        "https://zaunchat.github.io/community-bots",
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    assert!(run.stdout.contains("placeholder"));
    let v = zreg(&["--format", "json", "validate", "--repo", s(&repo)]);
    assert_eq!(v.code, 1);
    assert_eq!(v.errors(), ["E-KEY-FILE", "E-KEY-FILE"]);
    let text = zreg(&["validate", "--repo", s(&repo)]);
    assert!(text.stderr.contains(
        "error[E-KEY-FILE] registry.toml: registry.toml still holds the placeholder key"
    ));
    assert!(text.stderr.contains("  hint: Run `zreg keygen"));
}

#[test]
fn init_refuses_a_bad_url_or_name() {
    let dir = tmp("init-bad");
    let bad = zreg(&[
        "--format",
        "json",
        "init",
        s(&dir.join("r")),
        "--profile",
        "private",
        "--name",
        "",
        "--url",
        "https://x.example.org",
    ]);
    assert_eq!(bad.code, 1, "{bad:?}");
    assert!(!dir.join("r/registry.toml").exists());
    let http = zreg(&[
        "init",
        s(&dir.join("q")),
        "--profile",
        "private",
        "--name",
        "Q",
        "--url",
        "http://x.example.org",
    ]);
    assert_eq!(http.code, 1, "{http:?}");
}

#[test]
fn init_takes_owner_and_repository_from_a_pages_url() {
    let dir = tmp("init-pages");
    let repo = dir.join("checkout");
    let run = zreg(&[
        "init",
        s(&repo),
        "--profile",
        "official",
        "--name",
        "Official",
        "--url",
        "https://zaunchat.github.io/official-bots/",
    ]);
    assert_eq!(run.code, 0, "{run:?}");
    assert!(
        run.stdout.contains("Created the official registry"),
        "{run:?}"
    );
    let toml = std::fs::read_to_string(repo.join("registry.toml")).unwrap();
    assert!(
        toml.contains("homepage = \"https://github.com/zaunchat/official-bots\""),
        "{toml}"
    );
    let owners = std::fs::read_to_string(repo.join(".github/CODEOWNERS")).unwrap();
    assert!(owners.contains("@zaunchat/"), "{owners}");
    assert!(
        std::fs::read_to_string(repo.join(".gitignore"))
            .unwrap()
            .contains("*.key")
    );
    // Without an owner, the placeholder is named, and validate warns about it.
    let other = dir.join("elsewhere");
    let run = zreg(&[
        "init",
        s(&other),
        "--profile",
        "private",
        "--name",
        "X",
        "--url",
        "https://bots.example.org/",
    ]);
    assert!(run.stdout.contains("OWNER"), "{run:?}");
    let v = zreg(&["validate", "--repo", s(&other)]);
    assert!(v.stderr.contains("placeholder owner"), "{v:?}");
}

#[test]
fn verify_names_a_secret_key_or_a_missing_file_given_as_the_pinned_key() {
    let dir = tmp("verify-wrong-key");
    let key = dir.join("registry.key");
    assert_eq!(zreg(&["keygen", s(&key)]).code, 0);
    let catalog = dir.join("catalog.json");
    std::fs::write(&catalog, "{}").unwrap();
    let secret = zreg(&["--format", "json", "verify", "--key", s(&key), s(&catalog)]);
    assert_eq!(secret.code, 1, "{secret:?}");
    assert_eq!(secret.errors(), ["E-KEY-FILE"]);
    assert!(
        secret.stdout.contains("this is a secret key file"),
        "{secret:?}"
    );
    assert!(!secret.stdout.contains("Checksum:"), "never quoted");
    let missing = zreg(&[
        "--format",
        "json",
        "verify",
        "--key",
        "no/such.pub",
        s(&catalog),
    ]);
    assert_eq!(missing.errors(), ["E-KEY-FILE"]);
    assert!(missing.stdout.contains("no such key file"), "{missing:?}");
}
