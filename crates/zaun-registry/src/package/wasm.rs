//! The component and the world: a WebAssembly component-model binary that validates with the
//! feature set the host's wasmtime enables, for a world the protocol supports.

use sha2::{Digest, Sha256};
use wasmparser::{Parser, Validator, WasmFeatures};
use zaun_community_protocol::signed::SUPPORTED_WORLDS;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{Sha256Hex, to_hex};

/// The WebAssembly features the host accepts: wasmtime 51's Cranelift defaults
/// (`WASM3` plus wide arithmetic) without the parts its build leaves out (the `gc` and
/// `threads` cargo features are off, so GC types, exceptions and threads are refused), with
/// the component model on and component-model async off.
#[must_use]
pub fn host_features() -> WasmFeatures {
    let mut features = WasmFeatures::WASM3 | WasmFeatures::WIDE_ARITHMETIC;
    features.remove(WasmFeatures::GC_TYPES | WasmFeatures::EXCEPTIONS | WasmFeatures::THREADS);
    features.insert(WasmFeatures::COMPONENT_MODEL);
    features.remove(WasmFeatures::CM_ASYNC);
    features
}

/// Checks that `bytes` is a component (not a core module) that validates with
/// [`host_features`].
///
/// # Errors
/// `E-WASM`.
pub fn validate_component(bytes: &[u8]) -> Result<(), Diagnostic> {
    if !Parser::is_component(bytes) {
        let what = if Parser::is_core_wasm(bytes) {
            "a core WebAssembly module, not a component"
        } else {
            "not a WebAssembly binary"
        };
        return Err(
            Diagnostic::error(ErrorCode::Wasm, format!("component: {what}")).with_hint(
                "Build a component with `zbot build` (cargo component or jco), not a core module.",
            ),
        );
    }
    Validator::new_with_features(host_features())
        .validate_all(bytes)
        .map(|_| ())
        .map_err(|e| {
            Diagnostic::error(ErrorCode::Wasm, format!("component: {e}")).with_hint(
                "Rebuild the component with `zbot build`; hosts would refuse to load it.",
            )
        })
}

/// Refuses a world the protocol's hosts do not run.
pub(super) fn check_world(world: &str) -> Result<(), Diagnostic> {
    if SUPPORTED_WORLDS.contains(&world) {
        return Ok(());
    }
    Err(Diagnostic::error(
        ErrorCode::World,
        format!(
            "world {world} is not supported; hosts run {}",
            SUPPORTED_WORLDS.join(", ")
        ),
    ))
}

/// `SHA-256` of the component bytes, as a build attestation names its subject.
pub(super) fn sha256(bytes: &[u8]) -> Result<Sha256Hex, Diagnostic> {
    Sha256Hex::try_from(to_hex(&Sha256::digest(bytes)))
        .map_err(|e| Diagnostic::error(ErrorCode::Package, format!("component digest: {e}")))
}
