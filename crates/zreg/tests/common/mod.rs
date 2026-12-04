//! Running the built `zreg` binary against registries, packages, keys and catalogs made in
//! the test target directory. TEST ONLY keys (derived from public strings).

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

#[path = "../../../zaun-registry/tests/support/mod.rs"]
pub mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::registry::{Files, registry_file, upload_url};
use zaun_community_protocol::b64;
use zaun_registry::keys::{KeyKind, SecretKeyFile};

/// The output of one run.
#[derive(Debug)]
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}: {}", self.stdout))
    }

    /// The codes of the errors in a `--format json` run.
    pub fn errors(&self) -> Vec<String> {
        self.json()["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["severity"] == "error")
            .map(|d| d["code"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn finish(out: Output) -> Run {
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn command(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_zreg"));
    c.args(args)
        .env_remove("ZREG_SIGNING_KEY")
        .env_remove("GITHUB_TOKEN")
        .env("NO_COLOR", "1");
    c
}

/// Runs `zreg args`.
pub fn zreg(args: &[&str]) -> Run {
    finish(command(args).output().unwrap())
}

/// Runs `zreg args` with one extra environment variable.
pub fn zreg_env(args: &[&str], key: &str, value: &str) -> Run {
    finish(command(args).env(key, value).output().unwrap())
}

/// A fresh, empty directory in the test target directory.
pub fn tmp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("zreg")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Writes the test registry key (TEST ONLY) as a 0600 key file in `dir`.
pub fn registry_key_file(dir: &Path) -> PathBuf {
    let path = dir.join("registry.key");
    registry_file("registry").write(&path).unwrap();
    path
}

/// The test key `name` as a secret key file of `kind` in `dir`.
pub fn key_file(dir: &Path, name: &str, kind: KeyKind) -> PathBuf {
    let path = dir.join(format!("{name}.key"));
    SecretKeyFile::new(kind, support::zbot::key(name))
        .write(&path)
        .unwrap();
    path
}

/// The base64url public key of test key `name`.
pub fn public_b64(name: &str) -> String {
    b64::encode(support::zbot::key(name).public_key().as_bytes())
}

/// Writes `files` as a registry under `dir`.
pub fn write_tree(files: &Files, dir: &Path) {
    for (path, bytes) in &files.0 {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
}

/// A directory holding each `(version, bytes)` as `<app_id>-<version>.zbot`: both the
/// publisher's upload names and the registry's asset names.
pub fn packages_dir(dir: &Path, packages: &[(&str, &[u8])]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    for (version, bytes) in packages {
        let url = upload_url(version);
        let name = url.rsplit('/').next().unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    dir.to_path_buf()
}

/// A `pull_request_target` payload.
pub fn event_payload(author: u64, login: &str, action: &str, updated_at: &str) -> String {
    serde_json::json!({
        "action": action,
        "number": 7,
        "pull_request": {
            "number": 7,
            "user": {"id": author, "login": login},
            "head": {"sha": "0123456789abcdef0123456789abcdef01234567"},
            "updated_at": updated_at,
            "labels": []
        },
        "repository": {"full_name": "zaunchat/community-bots"}
    })
    .to_string()
}
