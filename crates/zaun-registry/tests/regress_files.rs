//! Regressions from the Phase 1 reviews, for local files: the serial store and key files.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use zaun_registry::keys::{KeyKind, SecretKeyFile};
use zaun_registry::signing::{FileSeenStore, SeenStore};
use zaun_registry::spec::{KeyId, Seen, Sha3Hex};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn seen(serial: u64) -> Seen {
    Seen {
        serial,
        sha3: Sha3Hex::from_bytes(&[7; 32]),
    }
}

#[test]
fn a_stored_serial_is_never_lowered_by_another_writer() {
    let path = dir("seen-never-lower").join("seen.json");
    let (_, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let id: KeyId = public.id;
    let (mut a, mut b) = (FileSeenStore::new(&path), FileSeenStore::new(&path));
    a.put(&id, seen(10)).unwrap();
    // A second verifier that read the state before `a` wrote it stores an older serial:
    // refused under the lock, and the stored serial stays.
    assert_eq!(
        b.put(&id, seen(5)).unwrap_err().code.as_str(),
        "E-CATALOG-SERIAL"
    );
    assert_eq!(a.get(&id).unwrap().unwrap().serial, 10);
    // Regression: the same serial with another hash is evidence of two catalogs, kept.
    let other = Seen {
        serial: 10,
        sha3: Sha3Hex::from_bytes(&[8; 32]),
    };
    assert_eq!(
        b.put(&id, other).unwrap_err().code.as_str(),
        "E-CATALOG-SERIAL"
    );
    assert_eq!(a.get(&id).unwrap().unwrap(), seen(10));
    b.put(&id, seen(10)).unwrap();
    b.put(&id, seen(11)).unwrap();
    assert_eq!(a.get(&id).unwrap().unwrap().serial, 11);
    // No temporary file is left behind.
    let left: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[cfg(unix)]
#[test]
fn a_fifo_at_a_key_path_is_refused_without_blocking() {
    let path = dir("key-fifo").join("signing.key");
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    if !made.is_ok_and(|s| s.success()) {
        return; // mkfifo is not available here.
    }
    let err = SecretKeyFile::read(&path, KeyKind::Publisher).unwrap_err();
    assert_eq!(err.code.as_str(), "E-KEY-FILE");
}

#[path = "support/png.rs"]
mod png;

#[test]
fn markup_in_any_chunk_without_pixels_is_refused() {
    use zaun_registry::media::{MediaRole, inspect_image};
    let html: &[u8] = b"<html><script>alert(1)</script>";
    for kind in [b"prVt", b"tEXt", b"iTXt"] {
        let bytes = png::gray(64, 64, &[(kind, html)]);
        let e = inspect_image("icon.png", &bytes, MediaRole::Icon).unwrap_err();
        assert_eq!(e.code.as_str(), "E-MEDIA", "{kind:?}");
    }
    let plain = png::gray(64, 64, &[(b"prVt", b"just data")]);
    assert!(inspect_image("icon.png", &plain, MediaRole::Icon).is_ok());
    // Regression: compressed text could hide markup from the scan, so it is refused.
    let ztxt = png::gray(64, 64, &[(b"zTXt", b"Comment\0\0x\x9c")]);
    assert!(inspect_image("icon.png", &ztxt, MediaRole::Icon).is_err());
    let itxt = png::gray(64, 64, &[(b"iTXt", b"Comment\0\x01\0\0\0x\x9c")]);
    assert!(inspect_image("icon.png", &itxt, MediaRole::Icon).is_err());
    let plain_itxt = png::gray(64, 64, &[(b"iTXt", b"Comment\0\0\0\0\0hello")]);
    assert!(inspect_image("icon.png", &plain_itxt, MediaRole::Icon).is_ok());
}

/// Regression: the seen file was created world-readable (0644), and the lock was always
/// opened for writing. Now both are created 0600, and an existing lock that is read-only
/// still works.
#[cfg(unix)]
#[test]
fn the_seen_file_is_private_and_a_read_only_lock_is_enough() {
    use std::os::unix::fs::PermissionsExt as _;
    let d = dir("seen-private");
    let path = d.join("seen.json");
    let lock = d.join("seen.json.lock");
    let (_, public) = SecretKeyFile::generate(KeyKind::Registry).unwrap();
    let mut store = FileSeenStore::new(&path);
    store.put(&public.id, seen(1)).unwrap();
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&lock), 0o600);
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o400)).unwrap();
    store.put(&public.id, seen(2)).unwrap();
    assert_eq!(store.get(&public.id).unwrap().unwrap().serial, 2);
    assert_eq!(mode(&path), 0o600);
}
