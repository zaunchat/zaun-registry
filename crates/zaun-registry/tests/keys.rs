//! Key files: armored secret keys, `.pub` files, file modes and kinds.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use zaun_registry::keys::{KeyKind, PublicKeyFile, SecretKeyFile, public_key_from_b64};

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("keys")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn code(r: Result<impl std::fmt::Debug, zaun_registry::Diagnostic>) -> &'static str {
    r.unwrap_err().code.as_str()
}

#[test]
fn armor_round_trips_and_names_kind_and_id() {
    let (secret, public) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let text = secret.to_armor();
    assert!(text.starts_with("-----BEGIN ZAUN SECRET KEY-----\nKind: publisher\nKey-Id: "));
    assert!(text.contains(&format!("Key-Id: {}\n", secret.id())));
    let back = SecretKeyFile::from_armor(&text).unwrap();
    assert_eq!(back.id(), secret.id());
    assert_eq!(back.kind(), KeyKind::Publisher);
    assert_eq!(back.public(), public);
    // CI secrets may add CRLF, trailing spaces and blank lines.
    let pasted = format!("\n\n{}\n", text.replace('\n', " \r\n"));
    assert_eq!(
        SecretKeyFile::from_armor(&pasted).unwrap().id(),
        secret.id()
    );
    // Debug never shows the key.
    let debug = format!("{secret:?}");
    assert!(debug.contains("redacted") && !debug.contains(text.lines().nth(3).unwrap()));
}

#[test]
fn damaged_armor_is_refused_without_quoting_it() {
    let (secret, _) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let text = secret.to_armor();
    let body = text.lines().nth(3).unwrap().to_owned();
    // One changed key character: the checksum catches it.
    let mut chars: Vec<char> = body.chars().collect();
    chars[10] = if chars[10] == 'A' { 'B' } else { 'A' };
    let flipped: String = chars.into_iter().collect();
    let err = SecretKeyFile::from_armor(&text.replace(&body, &flipped)).unwrap_err();
    assert_eq!(err.code.as_str(), "E-KEY-FILE");
    assert!(err.message.contains("checksum") && !err.message.contains(&body[..20]));
    // An edited kind fails the checksum too.
    let edited = text.replace("Kind: registry", "Kind: publisher");
    assert_eq!(code(SecretKeyFile::from_armor(&edited)), "E-KEY-FILE");
    // A wrong checksum line, a missing line, a cut key, a foreign header.
    let sum = text.lines().nth(4).unwrap();
    let wrong = text.replace(sum, "Checksum: 0000000000000000");
    assert_eq!(code(SecretKeyFile::from_armor(&wrong)), "E-KEY-FILE");
    let missing = text.replace(&format!("{sum}\n"), "");
    assert_eq!(code(SecretKeyFile::from_armor(&missing)), "E-KEY-FILE");
    let cut = text.replace(&body, &body[..80]);
    assert_eq!(code(SecretKeyFile::from_armor(&cut)), "E-KEY-FILE");
    let other = text.replace("ZAUN SECRET KEY", "OPENSSH PRIVATE KEY");
    assert_eq!(code(SecretKeyFile::from_armor(&other)), "E-KEY-FILE");
    // Another key's id.
    let (b, _) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let swapped = text.replace(&secret.id().to_string(), &b.id().to_string());
    assert_eq!(code(SecretKeyFile::from_armor(&swapped)), "E-KEY-FILE");
}

#[test]
fn files_are_private_never_overwritten_and_of_the_right_kind() {
    let dir = dir("files");
    let path = dir.join("publisher.key");
    let (secret, public) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    secret.write(&path).unwrap();
    public.write(&PublicKeyFile::path_for(&path)).unwrap();
    let read = SecretKeyFile::read(&path, KeyKind::Publisher).unwrap();
    assert_eq!(read.id(), secret.id());
    let pub_path = dir.join("publisher.key.pub");
    let pub_read = PublicKeyFile::read(&pub_path).unwrap();
    assert_eq!(pub_read, public);
    assert_eq!(pub_read.id, secret.id());
    // Never overwritten.
    let (other, _) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    assert_eq!(code(other.write(&path)), "E-KEY-FILE");
    assert_eq!(
        SecretKeyFile::read(&path, KeyKind::Publisher).unwrap().id(),
        secret.id()
    );
    // A publisher key is not a registry key.
    let err = SecretKeyFile::read(&path, KeyKind::Registry).unwrap_err();
    assert!(err.message.contains("publisher key, not a registry key"));
    assert_eq!(code(pub_read.expect_kind(KeyKind::Registry)), "E-KEY-FILE");
}

#[cfg(unix)]
#[test]
fn group_or_world_access_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = dir("perms");
    let path = dir.join("k");
    let (secret, _) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    secret.write(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    for bad in [0o640, 0o604, 0o660, 0o644] {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(bad)).unwrap();
        let err = SecretKeyFile::read(&path, KeyKind::Registry).unwrap_err();
        assert_eq!(err.code.as_str(), "E-KEY-FILE");
        assert!(err.hint.contains("chmod 600"), "{err:?}");
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).unwrap();
    assert!(SecretKeyFile::read(&path, KeyKind::Registry).is_ok());
}

#[test]
fn public_files_check_their_id() {
    let (secret, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let text = public.to_text();
    assert!(text.contains("kind = \"registry\""));
    assert_eq!(PublicKeyFile::from_text(&text).unwrap(), public);
    let (other, _) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let lying = text.replace(&secret.id().to_string(), &other.id().to_string());
    assert_eq!(code(PublicKeyFile::from_text(&lying)), "E-KEY-FILE");
    assert_eq!(
        code(PublicKeyFile::from_text("kind = \"registry\"\nx = 1\n")),
        "E-PARSE"
    );
    let key_line = text.lines().find(|l| l.starts_with("key = ")).unwrap();
    let b64 = key_line
        .trim_start_matches("key = \"")
        .trim_end_matches('"');
    assert_eq!(public_key_from_b64(b64).unwrap(), public.key);
    assert_eq!(code(public_key_from_b64(&b64[1..])), "E-KEY-FILE");
}

#[test]
fn missing_key_says_how_to_pass_one() {
    // The test environment does not set ZREG_SIGNING_KEY.
    if std::env::var_os("ZREG_SIGNING_KEY").is_none() {
        assert!(
            SecretKeyFile::from_env(KeyKind::Registry)
                .unwrap()
                .is_none()
        );
        let err = SecretKeyFile::load(None, KeyKind::Registry).unwrap_err();
        assert!(err.hint.contains("ZREG_SIGNING_KEY"));
    }
}

#[test]
fn spec_describes_this_format() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/registry-spec.md");
    let spec = std::fs::read_to_string(path).unwrap();
    let section = spec.split("\n## 27. Key files").nth(1).unwrap();
    let (secret, public) = SecretKeyFile::generate(KeyKind::Publisher).unwrap();
    let armor = secret.to_armor();
    let lines: Vec<&str> = armor.lines().collect();
    for line in [
        lines[0],
        lines[5],
        "Kind: publisher",
        "zaun/secret-key-file/v1",
    ] {
        assert!(section.contains(line), "section 27 lacks {line}");
    }
    assert!(section.contains(public.to_text().lines().next().unwrap()));
    for var in ["ZBOT_SIGNING_KEY", "ZREG_SIGNING_KEY"] {
        assert!(section.contains(var));
    }
}
