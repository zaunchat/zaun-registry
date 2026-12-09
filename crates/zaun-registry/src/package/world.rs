//! The world a component was built for, read from the `zaun:bot` interfaces it imports at
//! its top level. A package header must name that world: a host picks its bindings by the
//! header, so a header that names another version would load the component against the
//! wrong interfaces.

use wasmparser::{Parser, Payload};

use zaun_community_protocol::signed::{SUPPORTED_WORLDS, valid_world};

use crate::error::{Diagnostic, ErrorCode};

/// `zaun:bot/bot@<version>` when every `zaun:bot/...@<version>` the component imports at
/// its top level has the same version; `None` when it imports none, or several versions.
#[must_use]
pub fn component_world(bytes: &[u8]) -> Option<String> {
    let mut depth = 0usize;
    let mut versions: Vec<String> = Vec::new();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.ok()? {
            Payload::Version { .. } => depth += 1,
            Payload::End(_) => depth = depth.saturating_sub(1),
            Payload::ComponentImportSection(reader) if depth == 1 => {
                for import in reader {
                    let name = import.ok()?.name.full_name();
                    let Some(rest) = name.strip_prefix("zaun:bot/") else {
                        continue;
                    };
                    if let Some((_, v)) = rest.split_once('@')
                        && !versions.iter().any(|x| x == v)
                    {
                        versions.push(v.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    match versions.as_slice() {
        [one] => Some(format!("zaun:bot/bot@{one}")),
        _ => None,
    }
}

/// `[major, minor, patch]` of a well-formed world without a pre-release part.
fn numbers(world: &str) -> Option<[u64; 3]> {
    if !valid_world(world) {
        return None;
    }
    let version = world.strip_prefix("zaun:bot/bot@")?;
    if version.contains('-') {
        return None;
    }
    let mut out = [0u64; 3];
    for (slot, part) in out.iter_mut().zip(version.split('.')) {
        *slot = part.parse().ok()?;
    }
    Some(out)
}

fn refuse(message: String, hint: &str) -> Diagnostic {
    Diagnostic::error(ErrorCode::World, message).with_hint(hint.to_owned())
}

const REPACK: &str = "Pack the component again with `zbot pack` or `zbot release`, which read the world from the component.";

/// The world rules, by structure rather than by a list of versions (so a registry never needs
/// a new zreg for a new 1.x world):
///
/// - **0.x** (frozen, no new 0.x world is made): the header names one of the protocol's
///   supported worlds, and the component imports exactly that version.
/// - **1.x**: one world that grows additively. The header names `1.m.0`, the oldest 1.x world
///   that has everything the component imports (its minimum host), and every `zaun:bot`
///   interface the component imports is `@1.n.p` with `n ≥ m`. No list of minors.
/// - Any other major: refused until a zreg that knows it.
pub(super) fn check(header_world: &str, component: &[u8]) -> Result<(), Diagnostic> {
    let built = component_world(component);
    let Some([major, minor, patch]) = numbers(header_world) else {
        return Err(refuse(
            format!("world {header_world} is not a zaun:bot/bot@MAJOR.MINOR.PATCH world"),
            REPACK,
        ));
    };
    match major {
        0 => {
            if !SUPPORTED_WORLDS.contains(&header_world) {
                return Err(refuse(
                    format!(
                        "world {header_world} is not supported; the 0.x worlds are {} (no new 0.x world is made)",
                        SUPPORTED_WORLDS.join(", ")
                    ),
                    "Build with a zbot and SDK release whose world hosts run.",
                ));
            }
            match built {
                Some(b) if b != header_world => Err(refuse(
                    format!("the header names world {header_world}, but the component imports {b}"),
                    REPACK,
                )),
                _ => Ok(()),
            }
        }
        1 => {
            if patch != 0 {
                return Err(refuse(
                    format!("world {header_world}: a 1.x header names a minor world, 1.{minor}.0"),
                    REPACK,
                ));
            }
            let Some(b) = built else {
                return Err(refuse(
                    format!(
                        "world {header_world}: the component imports no zaun:bot interface, or several versions"
                    ),
                    REPACK,
                ));
            };
            match numbers(&b) {
                Some([1, n, _]) if n >= minor => Ok(()),
                _ => Err(refuse(
                    format!(
                        "the header names world {header_world}, but the component imports {b}: a 1.x header may name an older minor than the build, never a newer one or another major"
                    ),
                    REPACK,
                )),
            }
        }
        _ => Err(refuse(
            format!("world {header_world}: this zreg knows the zaun:bot 0.x and 1.x worlds only"),
            "Run a zreg release that knows this major version of zaun:bot.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A component whose only section imports each of `names` as an instance.
    fn importing(names: &[&str]) -> Vec<u8> {
        let mut body = vec![u8::try_from(names.len()).unwrap_or(0)];
        for n in names {
            body.push(0x00);
            body.push(u8::try_from(n.len()).unwrap_or(0));
            body.extend_from_slice(n.as_bytes());
            body.extend_from_slice(&[0x05, 0x00]);
        }
        let mut out = vec![0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00, 0x0a];
        out.push(u8::try_from(body.len()).unwrap_or(0));
        out.extend(body);
        out
    }

    #[test]
    fn the_world_comes_from_the_imports() {
        let old = importing(&["zaun:bot/host@0.1.0", "wasi:io/streams@0.2.0"]);
        assert_eq!(component_world(&old).as_deref(), Some("zaun:bot/bot@0.1.0"));
        assert!(check("zaun:bot/bot@0.1.0", &old).is_ok());
        let wrong = check("zaun:bot/bot@0.2.0", &old).unwrap_err();
        assert_eq!(wrong.code, ErrorCode::World);
        assert_eq!(
            component_world(&importing(&["wasi:io/streams@0.2.0"])),
            None
        );
        let mixed = importing(&["zaun:bot/host@0.1.0", "zaun:bot/store@0.2.0"]);
        assert_eq!(component_world(&mixed), None);
    }

    #[test]
    fn one_x_worlds_are_checked_by_line() {
        let built = importing(&["zaun:bot/messages@1.4.2", "zaun:bot/types@1.4.2"]);
        // A minimum at or below the build's minor, of any minor zreg never heard of.
        for ok in [
            "zaun:bot/bot@1.0.0",
            "zaun:bot/bot@1.3.0",
            "zaun:bot/bot@1.4.0",
        ] {
            assert!(check(ok, &built).is_ok(), "{ok}");
        }
        assert!(
            check(
                "zaun:bot/bot@1.37.0",
                &importing(&["zaun:bot/types@1.40.0"])
            )
            .is_ok()
        );
        // Never above the build, never a patch or a pre-release, never another major.
        for bad in [
            "zaun:bot/bot@1.5.0",
            "zaun:bot/bot@1.4.1",
            "zaun:bot/bot@1.4.0-rc.1",
            "zaun:bot/bot@0.6.0",
            "zaun:bot/bot@2.0.0",
        ] {
            assert_eq!(
                check(bad, &built).unwrap_err().code,
                ErrorCode::World,
                "{bad}"
            );
        }
        let mixed = importing(&["zaun:bot/messages@1.4.0", "zaun:bot/types@1.5.0"]);
        assert!(check("zaun:bot/bot@1.0.0", &mixed).is_err());
        assert!(check("zaun:bot/bot@1.0.0", &importing(&["wasi:io/streams@0.2.0"])).is_err());
        // 0.x stays the frozen list.
        let zero = importing(&["zaun:bot/types@0.7.0"]);
        assert!(check("zaun:bot/bot@0.7.0", &zero).is_err());
    }
}
