# zaun-registry

Bot registries for Zaun: the specification, the tooling, and the marketplace.

A registry is a Git repository of bot listings. Publishers add a bot with a pull request. CI
checks the signed package, re-hosts it, and publishes a signed `catalog.json`. Zaun hosts and
the Zaun app verify that catalog with a pinned key before they install anything. There is no
server and no account system. Anyone can run their own registry.

> Status: **alpha**. The specification, the library, `zreg` and the workflows are written and
> tested locally. Nothing has run on GitHub yet, no `zreg` release exists, and the official
> and community registries are not set up yet.

## Three repositories

The Zaun project runs registries with three kinds of repository:

| Repository | What it holds | Who changes it |
|---|---|---|
| **zaun-registry** (this one) | the specification, the `zreg` tool, the reusable workflows, the bot-repo templates and the marketplace site | the Zaun project |
| **official-bots** | listings of bots the Zaun project publishes | the core team |
| **community-bots** | listings of bots anyone can submit, after review | publishers, through pull requests |

`official-bots` and `community-bots` are bot repositories. Both are made with `zreg init`, and
both call the reusable workflows from this repository. They differ only in their profile and
in who may merge. Their catalogs are signed with two different keys, which hosts and the app
pin. That is the only source of the Official and Community marks.

Bot source code stays in each publisher's own repository. Publishers build and sign their
bots with `zbot`, from [zaun-bot](https://github.com/zaunchat/zaun-bot).

## Where to start

- **Publish a bot:** the publishing guide in zaun-bot, `docs/publishing.md`, and the
  `CONTRIBUTING.md` of the registry you submit to.
- **Run a registry:** [`crates/zreg/README.md`](crates/zreg/README.md), and
  [`spec/private-registries.md`](spec/private-registries.md) for your own registry from start
  to finish.
- **Write a client or a marketplace:** [`spec/registry-spec.md`](spec/registry-spec.md),
  [`spec/trust-signals.md`](spec/trust-signals.md) and
  [`spec/integration.md`](spec/integration.md).
- **Hosting and limits:** [`spec/hosting-and-costs.md`](spec/hosting-and-costs.md) and
  [`spec/limitations.md`](spec/limitations.md).
- **Policy:** [`spec/governance.md`](spec/governance.md).
- **Security design:** [`spec/threat-model.md`](spec/threat-model.md).

## Layout

| Path | What | Licence |
|---|---|---|
| `spec/` | the registry specification, trust signals, threat model, governance, the host and app contract, and guides | CC-BY-4.0 |
| `schemas/` | JSON Schemas of every file format, generated from the Rust types | MIT |
| `crates/zaun-registry/` | library: file formats, validation, catalog build, sign and verify | AGPL-3.0-only |
| `crates/zreg/` | the operator CLI ([README](crates/zreg/README.md)) | AGPL-3.0-only |
| `crates/zaun-registry-wasm/` | in-browser package and catalog verifier | AGPL-3.0-only |
| `site/` | the static marketplace | AGPL-3.0-only |
| `templates/` | the files `zreg init` writes into a new registry | MIT |
| `.github/workflows/` | reusable workflows for registries and bot repositories, and this repository's CI | AGPL-3.0-only |
| `examples/` | an example publisher and bot listing | AGPL-3.0-only |
| `fixtures/` | valid and adversarial test inputs | AGPL-3.0-only |
| `scripts/` | the demo registries, pull request simulation and the end-to-end test | AGPL-3.0-only |

## Commands

```sh
export PATH="$HOME/.cargo/bin:$PATH"   # toolchain pinned by rust-toolchain.toml
cargo build
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas   # regenerate schemas/
cargo build --release -p zreg                                      # target/release/zreg
```

## Licence

The tooling, site and examples are AGPL-3.0-only ([`LICENSE`](LICENSE)). The specification
text is CC-BY-4.0 ([`spec/LICENSE`](spec/LICENSE)). The JSON Schemas and bot-repo templates
are MIT ([`schemas/LICENSE`](schemas/LICENSE), [`templates/LICENSE`](templates/LICENSE)).
