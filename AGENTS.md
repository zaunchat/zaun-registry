# AGENTS.md — instructions for AI coding agents

This repository holds the **Zaun bot registry**: its specification, the Rust tooling that
validates and signs registries, and the static marketplace. Read this file and
[`spec/registry-spec.md`](spec/registry-spec.md) before changing anything.

## Repository map and owners

One owner per directory. Shared contracts change only through the Lead Architect.

| Path | What | Owner | Licence |
|---|---|---|---|
| `spec/registry-spec.md`, `spec/trust-signals.md`, `spec/threat-model.md`, `spec/integration.md` | normative specification | Lead Architect (threat model with the Security Reviewer) | CC-BY-4.0 |
| `spec/governance.md` | policy for bot repos | Lead Architect | CC-BY-4.0 |
| `spec/hosting-and-costs.md` | hosting, limits, migration | Deployment and infrastructure | CC-BY-4.0 |
| `spec/private-registries.md`, `spec/limitations.md` | guides | Final docs | CC-BY-4.0 |
| `crates/zaun-registry/src/spec/` | **shared contracts**: a serde + schemars type for every file format | Lead Architect | AGPL-3.0-only |
| `crates/zaun-registry/src/error.rs`, `src/error/` | error codes, messages, hints | Lead Architect | AGPL-3.0-only |
| `crates/zaun-registry/` (everything else) | validation, PR diff and ownership checks, catalog build | Registry data model and validation | AGPL-3.0-only |
| `crates/zaun-registry/` catalog sign and verify | signing and verification | Signing and verification | AGPL-3.0-only |
| `crates/zreg/` (planned) | operator CLI: init, validate, build, sign, verify, aggregate, review | Developer CLI | AGPL-3.0-only |
| `crates/zaun-registry-wasm/` (planned) | browser verifier | Signing and verification | AGPL-3.0-only |
| `schemas/` | generated; never edit by hand | (generated) | MIT |
| `fixtures/` | valid and adversarial inputs | Supply-chain rules | AGPL-3.0-only |
| `examples/` | example publisher and bot listing | Lead Architect | AGPL-3.0-only |
| `templates/bot-repo/` (planned) | caller workflows, PR template, CONTRIBUTING, SECURITY | Publishing infrastructure | MIT |
| `.github/workflows/` (planned) | reusable and own workflows | Publishing infrastructure | AGPL-3.0-only |
| `site/` (planned) | Astro marketplace | Frontend roles | AGPL-3.0-only |
| `site/src/styles/tokens.css`, brand page | visual identity | Design Director | AGPL-3.0-only |
| `scripts/` (planned) | `e2e.sh`, `simulate-pr.sh` | Testing | AGPL-3.0-only |

## Build and test (the gate)

```sh
export PATH="$HOME/.cargo/bin:$PATH"            # toolchain 1.99.1 from rust-toolchain.toml
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check                                # when cargo-deny is installed
```

`schemas/` must match the Rust types. After changing a type in `src/spec/`, regenerate:

```sh
ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas
```

### The zaun-community dependency

`zaun-community-protocol` is a git dependency on the `registry` branch of zaun-community.
The workspace `[patch]` builds it from the local worktree `../zaun-community-registry`.
Cargo still resolves the git source once. Until that branch is pushed, re-resolve
`Cargo.lock` (for example after `cargo update`) by pointing the URL at the local clone:

```sh
CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 \
  GIT_CONFIG_KEY_0=url.$HOME/projects/zaun-community.insteadOf \
  GIT_CONFIG_VALUE_0=https://github.com/zaunchat/zaun-community \
  cargo build
```

Ordinary builds need nothing special once `Cargo.lock` exists. New crates.io dependencies
can be resolved with `cargo build --offline` when they are in the local cache.

**Unverified until pushed.** `Cargo.lock` was resolved against the local clone, at a commit
that exists only locally. `cargo build --locked` on CI fails until the `registry` branch of
zaun-community is pushed. Then: re-resolve the lock against GitHub, and delete the
`~/.cargo/git` checkout of that URL that the redirect created. cargo-deny is not installed
globally; run it with `nix shell nixpkgs#cargo-deny -c cargo deny --offline check`. The other
GitHub-only checks are listed in `spec/threat-model.md` under "Unverified until pushed".

## Rules

1. **Never reimplement the protocol.** Package parsing and verification, signatures, key ids,
   `app_id` and version rules, supported worlds and manifest validation come from
   `zaun-community-protocol`. Call them.
2. **Contracts first.** File formats live in `src/spec/` with `deny_unknown_fields` on every
   input format. Outputs that clients read (catalog, history) accept unknown fields. Free text
   is a bounded `Text`, `Name` or `Markdown`; lists are bounded `List` or `Set`; numbers with
   a range are `Bounded`. Read files through `spec::read`, which caps size and JSON depth and
   runs each format's own rules. Change a format in the spec text, the type and the schema
   together; limits live only in `src/spec/limits.rs` (a test checks the spec table).
3. **Errors are actionable.** Every refusal is a `Diagnostic` with a stable `ErrorCode`, one
   sentence saying what is wrong, and a hint saying what to do.
4. **Trust comes from pinned keys.** Never derive Official or Community from any field.
5. **Code style.** No `unwrap`/`expect` outside tests, `unsafe_code = deny`, docs on every
   public item, no async, small focused modules (about 150 lines at most), typed errors with
   `thiserror`. Time is read through a clock seam (`clippy.toml` bans `SystemTime::now`).
6. **Docs style.** Plain, short sentences. Never cite private specification section numbers in
   public docs. Do not name or compare with other chat platforms.
7. **Git.** Work on local branches only. Never push, and never create GitHub resources.
