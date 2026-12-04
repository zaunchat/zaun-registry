//! Valid packages pass inspection and yield what a release row records.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use support::zbot::{EMPTY_COMPONENT, Parts, key, threads_component};
use wasmparser::{Validator, WasmFeatures};
use zaun_community_protocol::crypto::content_hash;
use zaun_registry::ErrorCode;
use zaun_registry::package::{PackageLimits, host_features, inspect, validate_component};
use zaun_registry::spec::{KeyId, Policy, Sha3Hex, to_hex};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(support::fixtures_dir().join("valid/packages").join(name)).unwrap()
}

#[test]
fn valid_packages_pass_with_their_digests() {
    let limits = PackageLimits::from(&Policy::default());
    for (version, signer) in [
        ("1.0.0", "publisher-a"),
        ("1.1.0", "publisher-a"),
        ("1.2.0", "publisher-b"),
        ("1.3.0", "publisher-a"),
    ] {
        let bytes = read(&format!("io.github.example.ping-{version}.zbot"));
        let p = inspect(&bytes, &limits).unwrap();
        assert_eq!(p.header.version, version);
        assert_eq!(p.sha3.as_str(), to_hex(&content_hash(&bytes)));
        assert_eq!(p.size, u64::try_from(bytes.len()).unwrap());
        assert_eq!(p.key, KeyId::of(&key(signer).public_key()));
        let committed =
            std::fs::read_to_string(support::fixtures_dir().join(format!("keys/{signer}.id")))
                .unwrap();
        assert_eq!(p.key.to_string(), committed.trim());
        assert_eq!(p.manifest.manifest().version, version);
        assert_eq!(
            p.manifest_sha3,
            Sha3Hex::from_bytes(&p.header.manifest_sha3)
        );
        assert_eq!(p.component_sha256.as_str().len(), 64);
    }
}

#[test]
fn the_component_digest_is_sha256_of_the_component() {
    let p = inspect(
        &read("io.github.example.ping-1.0.0.zbot"),
        &PackageLimits::default(),
    )
    .unwrap();
    // SHA-256 of the 8-byte empty component.
    assert_eq!(
        p.component_sha256.as_str(),
        to_hex(&<sha2::Sha256 as sha2::Digest>::digest(EMPTY_COMPONENT))
    );
}

#[test]
fn unsigned_is_refused_even_when_otherwise_valid() {
    let e = inspect(&Parts::ping("1.0.0").unsigned(), &PackageLimits::default()).unwrap_err();
    assert_eq!(e.code, ErrorCode::Unsigned);
}

#[test]
fn the_size_cap_applies_before_parsing() {
    let limits = PackageLimits {
        max_bytes: 4,
        max_memory_bytes: None,
    };
    let e = inspect(b"not even a package", &limits).unwrap_err();
    assert_eq!(e.code, ErrorCode::Limit);
}

#[test]
fn host_features_match_the_host_engine() {
    assert!(validate_component(EMPTY_COMPONENT).is_ok());
    let f = host_features();
    assert!(
        f.contains(WasmFeatures::COMPONENT_MODEL | WasmFeatures::SIMD | WasmFeatures::TAIL_CALL)
    );
    assert!(!f.intersects(
        WasmFeatures::THREADS
            | WasmFeatures::GC_TYPES
            | WasmFeatures::EXCEPTIONS
            | WasmFeatures::CM_ASYNC
    ));
    // The threads fixture is refused only for the feature: with threads on, it validates.
    let threads = threads_component();
    assert_eq!(
        validate_component(&threads).unwrap_err().code,
        ErrorCode::Wasm
    );
    assert!(
        Validator::new_with_features(f | WasmFeatures::THREADS)
            .validate_all(&threads)
            .is_ok()
    );
}

#[test]
fn a_policy_memory_cap_is_applied() {
    let bytes = read("io.github.example.ping-1.3.0.zbot");
    let tight = PackageLimits {
        max_bytes: 1 << 20,
        max_memory_bytes: Some(1 << 20),
    };
    assert_eq!(inspect(&bytes, &tight).unwrap_err().code, ErrorCode::Limit);
    let roomy = PackageLimits {
        max_bytes: 1 << 20,
        max_memory_bytes: Some(1 << 30),
    };
    assert!(inspect(&bytes, &roomy).is_ok());
}
