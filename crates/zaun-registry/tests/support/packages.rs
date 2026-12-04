//! Adversarial packages: each must be refused with exactly the code its case names.

#![allow(dead_code)]

use super::cases::{Case, case, case_with, threads};
use super::zbot::{Parts, key, manifest};

const DIR: &str = "adversarial/packages";
const FILE: &str = "package.zbot";

fn signed(parts: &Parts) -> Vec<u8> {
    parts.sign(&key("publisher-a"))
}

fn with_manifest(extra: &str) -> Vec<u8> {
    let mut p = Parts::ping("1.0.0");
    p.manifest = manifest("1.0.0", extra);
    signed(&p)
}

fn with_component(component: &[u8]) -> Vec<u8> {
    let mut p = Parts::ping("1.0.0");
    p.component = component.to_vec();
    signed(&p)
}

fn flipped(mut bytes: Vec<u8>, at: usize) -> Vec<u8> {
    bytes[at] ^= 0x01;
    bytes
}

/// Every package case.
pub fn cases() -> Vec<Case> {
    let (a, b) = (key("publisher-a"), key("publisher-b"));
    let ping = Parts::ping("1.0.0");
    let good = signed(&ping);
    let sig_at = ping.signature_at(&a);
    let mut renamed = Parts::ping("1.0.0");
    renamed.manifest = manifest("9.9.9", "");
    let mut world = Parts::ping("1.0.0");
    world.world = "zaun:bot/bot@9.0.0".to_owned();
    let deep = format!(r#","x":{}{}"#, "[".repeat(40), "]".repeat(40));
    let d = |name: &str| format!("{DIR}/{name}");
    vec![
        case(
            &d("unsigned"),
            FILE,
            ping.unsigned(),
            "E-UNSIGNED",
            "Registries refuse unsigned packages (SEC-1).",
        ),
        case(
            &d("flipped-signature-byte"),
            FILE,
            flipped(good.clone(), sig_at + 100),
            "E-SIGNATURE",
            "One bit of the signature is flipped.",
        ),
        case(
            &d("flipped-header-byte"),
            FILE,
            flipped(good.clone(), sig_at - 1),
            "E-SIGNATURE",
            "One bit of the signed header (created_at) is flipped.",
        ),
        case(
            &d("flipped-component-byte"),
            FILE,
            flipped(good.clone(), good.len() - 1),
            "E-PACKAGE",
            "The component no longer matches the hash the header signs.",
        ),
        case(
            &d("signed-by-other-key"),
            FILE,
            ping.signed_by_other(&a, &b),
            "E-SIGNATURE",
            "The header names key A but key B signed it.",
        ),
        case(
            &d("trailing-bytes"),
            FILE,
            [good.as_slice(), b"PK\x03\x04"].concat(),
            "E-PACKAGE",
            "Bytes follow the component.",
        ),
        case(
            &d("truncated"),
            FILE,
            good[..good.len() - 1].to_vec(),
            "E-PACKAGE",
            "The file is cut short by one byte.",
        ),
        case(
            &d("bad-magic"),
            FILE,
            [b"ZBOX".as_slice(), &good[4..]].concat(),
            "E-PACKAGE",
            "The file does not start with ZBOT.",
        ),
        case_with(
            &d("oversized"),
            FILE,
            good.clone(),
            "E-LIMIT",
            "The package is larger than the registry policy allows.",
            "max_package_bytes = 1024\n",
        ),
        case(
            &d("manifest-ids-differ"),
            FILE,
            signed(&renamed),
            "E-PACKAGE",
            "The manifest's version is not the header's.",
        ),
        case(
            &d("unsupported-world"),
            FILE,
            signed(&world),
            "E-WORLD",
            "No host runs zaun:bot/bot@9.0.0.",
        ),
        case(
            &d("invalid-manifest"),
            FILE,
            with_manifest(r#","capabilities":{"network":["127.0.0.1"]}"#),
            "E-MANIFEST",
            "The host's manifest rules refuse an IP address as a network host.",
        ),
        case(
            &d("manifest-duplicate-member"),
            FILE,
            with_manifest(r#","name":"Pong""#),
            "E-MANIFEST",
            "The manifest names `name` twice; the host refuses duplicate members.",
        ),
        case(
            &d("unknown-manifest-member"),
            FILE,
            with_manifest(r#","homepage":"https://example.org""#),
            "E-MANIFEST",
            "The manifest has a member the host does not define.",
        ),
        case(
            &d("manifest-bidi-name"),
            FILE,
            {
                let mut p = Parts::ping("1.0.0");
                p.manifest = String::from_utf8(manifest("1.0.0", ""))
                    .unwrap()
                    .replace("\"Ping\"", "\"Pi\u{202e}ng\"")
                    .into_bytes();
                signed(&p)
            },
            "E-MANIFEST",
            "The bot name hides a right-to-left override (SEC-30).",
        ),
        case(
            &d("manifest-too-deep"),
            FILE,
            with_manifest(&deep),
            "E-LIMIT",
            "The manifest JSON is nested deeper than 32 levels.",
        ),
        case_with(
            &d("memory-over-policy"),
            FILE,
            with_manifest(r#","limits":{"memory_bytes":536870912}"#),
            "E-LIMIT",
            "The manifest asks for more memory than the policy allows.",
            "max_memory_bytes = 268435456\n",
        ),
        case(
            &d("malformed-wasm"),
            FILE,
            with_component(b"\0asm\x0d\x00\x01\x00\xff\xff\xff"),
            "E-WASM",
            "A valid container around a broken component.",
        ),
        case(
            &d("core-module"),
            FILE,
            with_component(b"\0asm\x01\x00\x00\x00"),
            "E-WASM",
            "A core WebAssembly module, not a component.",
        ),
        case(
            &d("not-wasm"),
            FILE,
            with_component(b"#!/bin/sh\necho hi\n"),
            "E-WASM",
            "The component is not WebAssembly at all.",
        ),
        case(
            &d("wasm-threads"),
            FILE,
            with_component(&threads()),
            "E-WASM",
            "A shared memory needs the threads proposal, which the host leaves off.",
        ),
    ]
}
