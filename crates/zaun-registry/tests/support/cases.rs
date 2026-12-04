//! Every generated fixture file: valid packages and pictures, adversarial cases with their
//! `case.toml`, and the test keys' public halves. Paths are relative to `fixtures/`.

#![allow(dead_code)]

use super::zbot::{Parts, key, manifest, threads_component};
use super::{media, packages};

/// One generated file.
pub type File = (String, Vec<u8>);

/// An adversarial case: its directory, input file, `case.toml` and why.
pub struct Case {
    pub dir: String,
    pub file: &'static str,
    pub bytes: Vec<u8>,
    pub expect: &'static str,
    pub why: &'static str,
    /// Extra `case.toml` lines (limit overrides, a media role).
    pub extra: String,
}

impl Case {
    fn files(self) -> Vec<File> {
        let toml = format!(
            "expect = \"{}\"\nwhy = \"{}\"\nfile = \"{}\"\n{}",
            self.expect, self.why, self.file, self.extra
        );
        vec![
            (format!("{}/case.toml", self.dir), toml.into_bytes()),
            (format!("{}/{}", self.dir, self.file), self.bytes),
        ]
    }
}

/// The test keys' public halves and ids.
fn keys() -> Vec<File> {
    let mut out = Vec::new();
    for name in ["publisher-a", "publisher-b"] {
        let pk = key(name).public_key();
        let id = zaun_registry::spec::KeyId::of(&pk).to_string();
        out.push((
            format!("keys/{name}.pub"),
            format!("{}\n", zaun_community_protocol::b64::encode(pk.as_bytes())).into_bytes(),
        ));
        out.push((format!("keys/{name}.id"), format!("{id}\n").into_bytes()));
    }
    out
}

/// Valid signed packages: 1.0.0 and 1.1.0 by publisher A, 1.2.0 by publisher B (passes
/// inspection; validation refuses the key change).
fn valid_packages() -> Vec<File> {
    let (a, b) = (key("publisher-a"), key("publisher-b"));
    let mut out = Vec::new();
    for (version, signer) in [("1.0.0", &a), ("1.1.0", &a), ("1.2.0", &b)] {
        let bytes = Parts::ping(version).sign(signer);
        out.push((
            format!("valid/packages/io.github.example.ping-{version}.zbot"),
            bytes,
        ));
    }
    let mut net = Parts::ping("1.3.0");
    net.manifest = manifest(
        "1.3.0",
        r#","capabilities":{"network":["api.example.org"]},"limits":{"memory_bytes":67108864}"#,
    );
    out.push((
        "valid/packages/io.github.example.ping-1.3.0.zbot".to_owned(),
        net.sign(&a),
    ));
    out
}

/// Every generated file, in a fixed order. `webp` are the committed valid WebP inputs
/// (`icon.webp`, `screenshot.webp`).
pub fn all(webp: &media::WebpInputs) -> Vec<File> {
    let mut out = keys();
    out.extend(valid_packages());
    out.extend(media::valid());
    for case in packages::cases().into_iter().chain(media::cases(webp)) {
        out.extend(case.files());
    }
    out
}

/// Builds a case (helper for the case lists).
pub fn case(
    dir: &str,
    file: &'static str,
    bytes: Vec<u8>,
    expect: &'static str,
    why: &'static str,
) -> Case {
    Case {
        dir: dir.to_owned(),
        file,
        bytes,
        expect,
        why,
        extra: String::new(),
    }
}

/// [`case`] with extra `case.toml` lines.
pub fn case_with(
    dir: &str,
    file: &'static str,
    bytes: Vec<u8>,
    expect: &'static str,
    why: &'static str,
    extra: &str,
) -> Case {
    Case {
        extra: extra.to_owned(),
        ..case(dir, file, bytes, expect, why)
    }
}

/// The shared-memory component, for a package case.
pub fn threads() -> Vec<u8> {
    threads_component()
}
