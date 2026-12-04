//! Deterministic test keys and `.zbot` packages. TEST ONLY: the keys are derived from
//! public strings, so anyone can sign with them.

#![allow(dead_code)]

use zaun_community_protocol::crypto::{Context, SecretKey, content_hash, sign_deterministic};
use zaun_community_protocol::signed::{
    BotPackage, SignedObject, write_package, write_unsigned_package,
};

/// `created_at` of every fixture package (2026-12-02, ms).
pub const CREATED_AT: u64 = 1_796_200_000_000;
/// The fixture bot.
pub const APP_ID: &str = "io.github.example.ping";
/// A supported world.
pub const WORLD: &str = "zaun:bot/bot@0.2.0";
/// The smallest valid component: the component preamble and no sections.
pub const EMPTY_COMPONENT: &[u8] = b"\0asm\x0d\x00\x01\x00";

/// The test publisher key named `name`: `SHA3-256("zaun-registry/fixtures/<name>/mldsa")`
/// ‖ `SHA3-256("zaun-registry/fixtures/<name>/ed25519")`.
pub fn key(name: &str) -> SecretKey {
    let mut bytes = [0u8; 64];
    bytes[..32].copy_from_slice(&content_hash(
        format!("zaun-registry/fixtures/{name}/mldsa").as_bytes(),
    ));
    bytes[32..].copy_from_slice(&content_hash(
        format!("zaun-registry/fixtures/{name}/ed25519").as_bytes(),
    ));
    SecretKey::from_bytes(&bytes)
}

/// The parts of a package before signing.
#[derive(Debug, Clone)]
pub struct Parts {
    pub app_id: String,
    pub version: String,
    pub world: String,
    pub manifest: Vec<u8>,
    pub component: Vec<u8>,
}

impl Parts {
    /// The fixture bot at `version` with a plain manifest and the empty component.
    pub fn ping(version: &str) -> Self {
        Self {
            app_id: APP_ID.to_owned(),
            version: version.to_owned(),
            world: WORLD.to_owned(),
            manifest: manifest(version, ""),
            component: EMPTY_COMPONENT.to_vec(),
        }
    }

    fn header(&self, signer: Option<&SecretKey>) -> BotPackage {
        BotPackage {
            app_id: self.app_id.clone(),
            version: self.version.clone(),
            publisher_key: signer.map(SecretKey::public_key),
            world: self.world.clone(),
            manifest_sha3: content_hash(&self.manifest),
            component_sha3: content_hash(&self.component),
            created_at: CREATED_AT,
        }
    }

    /// Signed by `key`, deterministically.
    pub fn sign(&self, key: &SecretKey) -> Vec<u8> {
        let signed = self.header(Some(key)).sign_deterministic(key).unwrap();
        write_package(&signed, &self.manifest, &self.component).unwrap()
    }

    /// Unsigned (all-zero key and signature).
    pub fn unsigned(&self) -> Vec<u8> {
        write_unsigned_package(&self.header(None), &self.manifest, &self.component).unwrap()
    }

    /// Names `named`'s key in the header but carries `signer`'s signature over it.
    pub fn signed_by_other(&self, named: &SecretKey, signer: &SecretKey) -> Vec<u8> {
        let signed = self.header(Some(named)).sign_deterministic(named).unwrap();
        let mut file = write_package(&signed, &self.manifest, &self.component).unwrap();
        let other = sign_deterministic(signer, Context::BotPackage, signed.bytes()).unwrap();
        let ours = signed.signature().as_bytes();
        let at = file.windows(ours.len()).position(|w| w == ours).unwrap();
        file[at..at + ours.len()].copy_from_slice(other.as_bytes());
        file
    }

    /// The offset of the signature in a file signed by `key`.
    pub fn signature_at(&self, key: &SecretKey) -> usize {
        let signed = self.header(Some(key)).sign_deterministic(key).unwrap();
        let file = write_package(&signed, &self.manifest, &self.component).unwrap();
        let sig = signed.signature().as_bytes();
        file.windows(sig.len()).position(|w| w == sig).unwrap()
    }
}

/// The fixture manifest at `version`, with `extra` JSON members (`,"k":v` form) appended.
pub fn manifest(version: &str, extra: &str) -> Vec<u8> {
    format!(
        r#"{{"app_id":"{APP_ID}","version":"{version}","name":"Ping","description":"Answers /ping with the round-trip time."{extra}}}"#
    )
    .into_bytes()
}

/// A component holding one core module with a shared memory, which needs the threads
/// proposal the host leaves off.
pub fn threads_component() -> Vec<u8> {
    // Core module: preamble, memory section (1 memory, shared with max, min 1, max 1).
    let module: &[u8] = b"\0asm\x01\x00\x00\x00\x05\x04\x01\x03\x01\x01";
    let mut out = EMPTY_COMPONENT.to_vec();
    out.push(0x01); // core module section
    out.push(u8::try_from(module.len()).unwrap());
    out.extend_from_slice(module);
    out
}
