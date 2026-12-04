//! The world a component was built for, read from the `zaun:bot` interfaces it imports at
//! its top level. A package header must name that world: a host picks its bindings by the
//! header, so a header that names another version would load the component against the
//! wrong interfaces.

use wasmparser::{Parser, Payload};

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

/// Refuses a header world that differs from the world the component imports.
pub(super) fn check_matches(header_world: &str, component: &[u8]) -> Result<(), Diagnostic> {
    match component_world(component) {
        Some(built) if built != header_world => Err(Diagnostic::error(
            ErrorCode::World,
            format!(
                "the header names world {header_world}, but the component imports {built}"
            ),
        )
        .with_hint("Pack the component again with `zbot pack` or `zbot release`, which read the world from the component.")),
        _ => Ok(()),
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
        assert!(check_matches("zaun:bot/bot@0.1.0", &old).is_ok());
        let wrong = check_matches("zaun:bot/bot@0.2.0", &old).unwrap_err();
        assert_eq!(wrong.code, ErrorCode::World);
        assert_eq!(
            component_world(&importing(&["wasi:io/streams@0.2.0"])),
            None
        );
        let mixed = importing(&["zaun:bot/host@0.1.0", "zaun:bot/store@0.2.0"]);
        assert_eq!(component_world(&mixed), None);
    }
}
