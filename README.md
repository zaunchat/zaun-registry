# zaun-registry

Bot registries for Zaun: the specification, the tooling, and the marketplace.

A registry is a Git repository of bot listings. Publishers add a bot with a pull request. CI
checks the signed package, re-hosts it, and publishes a signed `catalog.json`. Zaun hosts and
the Zaun app verify that catalog with a pinned key before they install anything. There is no
server and no account system. Anyone can run their own registry.

## Layout

| Path | What | Licence |
|---|---|---|
| `spec/` | the registry specification and trust signals | CC-BY-4.0 |
| `schemas/` | JSON Schemas of every file format, generated from the Rust types | MIT |
| `crates/zaun-registry/` | library: file formats, validation, catalog build, sign and verify | AGPL-3.0-only |
| `crates/zreg/` | operator CLI (planned) | AGPL-3.0-only |
| `crates/zaun-registry-wasm/` | in-browser package and catalog verifier (planned) | AGPL-3.0-only |
| `site/` | the static marketplace (planned) | AGPL-3.0-only |
| `templates/` | bot-repo templates (planned) | MIT |
| `examples/` | an example publisher and bot listing | AGPL-3.0-only |
| `fixtures/` | valid and adversarial test inputs (planned) | AGPL-3.0-only |

Start with [`spec/registry-spec.md`](spec/registry-spec.md).

## Commands

```sh
export PATH="$HOME/.cargo/bin:$PATH"   # toolchain pinned by rust-toolchain.toml
cargo build
cargo test
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas   # regenerate schemas/
```

## Licence

The tooling, site and examples are AGPL-3.0-only ([`LICENSE`](LICENSE)). The specification
text is CC-BY-4.0 ([`spec/LICENSE`](spec/LICENSE)). The JSON Schemas and bot-repo templates
are MIT ([`schemas/LICENSE`](schemas/LICENSE), [`templates/LICENSE`](templates/LICENSE)).
