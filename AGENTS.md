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
| `spec/definition-of-done.md` | each requirement mapped to the check that proves it | Lead Architect | CC-BY-4.0 |
| `crates/zaun-registry/src/spec/` | **shared contracts**: a serde + schemars type for every file format | Lead Architect | AGPL-3.0-only |
| `crates/zaun-registry/src/error.rs`, `src/error/` | error codes, messages, hints | Lead Architect | AGPL-3.0-only |
| `crates/zaun-registry/` (everything else) | validation, PR diff and ownership checks, catalog build | Registry data model and validation | AGPL-3.0-only |
| `crates/zaun-registry/` catalog sign and verify | signing and verification | Signing and verification | AGPL-3.0-only |
| `crates/zreg/` | operator CLI: keygen, init, validate, review, stage, build, sign, verify, aggregate | Developer CLI | AGPL-3.0-only |
| `crates/zaun-registry-wasm/` | browser verifier | Signing and verification | AGPL-3.0-only |
| `schemas/` | generated; never edit by hand | (generated) | MIT |
| `fixtures/` | valid and adversarial inputs | Supply-chain rules | AGPL-3.0-only |
| `examples/` | example publisher and bot listing | Lead Architect | AGPL-3.0-only |
| `templates/bot-repo/` | caller workflows, PR template, CONTRIBUTING, SECURITY | Publishing infrastructure | MIT |
| `.github/workflows/` | reusable and own workflows | Publishing infrastructure | AGPL-3.0-only |
| `site/` | Astro marketplace | Frontend roles | AGPL-3.0-only |
| `site/src/styles/tokens.css`, brand page | visual identity | Design Director | AGPL-3.0-only |
| `site/deploy/` | marketplace deploy: production registries, data script, dry run | Deployment and infrastructure | AGPL-3.0-only |
| `scripts/` | `demo-registry.sh`, `simulate-pr.sh`, `publish-local.sh`, `e2e.sh` | Testing | AGPL-3.0-only |

## Build and test (the gate)

```sh
export PATH="$HOME/.cargo/bin:$PATH" TMPDIR="$PWD/target/tmp"   # toolchain 1.99.1; /tmp is small
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p zaun-registry --no-default-features --all-targets -- -D warnings
cargo test --workspace
cargo build -p zaun-registry-wasm --target wasm32-unknown-unknown --release
nix shell nixpkgs#cargo-deny -c cargo deny --offline check
nix shell nixpkgs#actionlint nixpkgs#zizmor -c sh -c \
  'actionlint .github/workflows/*.yml templates/bot-repo/.github/workflows/*.yml &&
   zizmor --offline .github templates/bot-repo/.github &&
   zizmor --offline --persona pedantic .github templates/bot-repo/.github'
scripts/demo-registry.sh && scripts/simulate-pr.sh && scripts/publish-local.sh && scripts/e2e.sh
(cd site && npm run data:demo && npm run build && REQUIRE_VERIFIER=1 npm test && npm run check)
(cd site && node scripts/wasm-smoke.mjs)                       # headless Chromium
(cd site && npm run data:clean && npm run build && npm test)   # the empty marketplace
site/deploy/dry-run.sh                                         # after demo-registry.sh
```

Also run CI's "Workflow rules" step (`.github/workflows/ci.yml`) when a workflow changes.
`npm run build` runs `prebuild`: `wasm-build.mjs --optional` compiles the verifier when cargo
and `wasm-bindgen` are there and skips otherwise (`WASM_BUILD=skip` turns it off), then
`data-media.mjs` copies the pictures. `REQUIRE_VERIFIER=1` makes a missing verifier fail.
[`spec/definition-of-done.md`](spec/definition-of-done.md) records the last full run.

`schemas/` must match the Rust types. After changing a type in `src/spec/`, regenerate:

```sh
ZAUN_REGISTRY_BLESS=1 cargo test -p zaun-registry --test schemas
```

### The zaun-community dependency

`zaun-community-protocol` is a git dependency on zaun-community, pinned by commit (`rev`) to
the `registry` branch. zaun-community, zaun-bot and zaun-client pin this repository the same
way, and every repository names the same protocol commit, so a graph holds one protocol
crate. To move a pin, push the other repository first, change the `rev`, and re-resolve with
`cargo fetch`. cargo-deny, actionlint and zizmor are not installed globally; run them
through `nix shell` as above.

**Builds share the machine.** Run every cargo command throttled and one at a time:
`systemd-run --user --scope -q -p IOWriteBandwidthMax="/dev/nvme1n1 150M" -p CPUWeight=20 --
cargo … -j 6`. Test what changed, and the whole workspace once before a commit. Clean with
`cargo clean --profile dev`, never plain `cargo clean` (target/ holds logs and demo keys).
Headless browsers only through `~/projects/zaun-web/scripts/qa-browser.sh`
(`CDP_HTTP=http://127.0.0.1:PORT` makes `site/scripts/perf-cdp.mjs` attach to it).

## What is live (5 December 2026)

- **Repositories:** `zaunchat/zaun-registry` (`main`), `zaunchat/official-bots` and
  `zaunchat/community-bots` (`main`, protected), and `registry` branches of zaun-community,
  zaun-bot, zaun-client and docs. zaun-web has no remote: its `registry` branch is local only,
  on top of `redesign`.
- **Releases:** zreg `zreg-v0.1.0`, `0.1.1` and `0.1.2` (immutable, attested, with an SBOM);
  zaun-client `zaun-v0.5.0`, tagged on its `registry` branch. Both bot repositories pin zreg
  0.1.2 by commit and SHA-256. `release-zreg.yml` makes every release: a dev prerelease
  (`zreg-v<next patch>-dev.<n>`, newest 10 kept) after each green CI on `main` that changed
  zreg, and a stable one only when the maintainer runs it by hand (it commits
  `release: zreg <version>` and the tag itself; `dry-run` shows the version and notes). Pushing
  a tag releases nothing. The tag ruleset keeps pruned dev releases' tags, so they accumulate.
- **Keys:** the official and community registry keys, and the official publisher key, are in
  `~/projects/zaun-release-keys/{registry,publisher}/` (0700, outside every repository;
  `~/.config` does not survive a reboot on this machine). The registry secret keys are also the
  `ZREG_SIGNING_KEY` secret of each bot repository's `publish` environment. Back them up offline.
  Official registry id `r0HZNlURVtQ3xfQDMxfyzRtvLr8LrZz3ULRPxMoCjic`, community
  `iGJKDGbKvT6pEt0AzLh9MNJtKULj1ssRD2CZlS0wHLk`, publisher `zaun`
  `DquaRhfIhonUOVXnK1Y2WCuz12m6d9bPe9WbA7va4Gk`.
- **Registries:** both catalogs are signed and served from Pages. The official one lists Poll,
  Welcome, Dice and Reminders (`chat.zaun.*` 1.0.0), whose source is `official-bots/sources/`.
  The `chat.zaun` proof is served at `https://zaun.chat/.well-known/zaun-publisher.txt` by the
  Cloudflare Worker `zaun-publisher-proof` (`official-bots/proof/`), a custom domain for the
  bare `zaun.chat`: every other path there answers 404 until something else takes the apex.
- **Marketplace:** `https://zaunchat.github.io/zaun-registry/`, rebuilt hourly and on push.
  `ZAUN_APP_URL` is unset: the deployed app has no `/install-bot` yet.
- **GitHub settings:** in both bot repositories a `main` ruleset (pull request, one code-owner
  approval, stale approvals dismissed, approval of the last push, the `zaun-registry/validate`
  status from GitHub Actions, up to date, no force push or deletion; organisation admins may
  bypass when merging a pull request), a `*@*` tag ruleset (no update or deletion, no bypass),
  immutable releases, read-only workflow tokens, the `publish` and `github-pages`
  environments limited to `main`, and an Actions policy allowing `pull_request_target` for
  `.github/workflows/validate.yml` only (GitHub blocks it by default). zaun-registry has a
  `zreg-v*` tag ruleset. CODEOWNERS names `@abdulrahman1s` (no teams yet).

Learned on the first live runs (all fixed in zreg 0.1.1 and 0.1.2): a called workflow's job
sees its environment's secrets only when the caller passes `secrets: inherit`; a job with a
skipped job anywhere above it is skipped unless its own `if:` says otherwise; and
`actions/checkout` v7 refuses a fork's head under `pull_request_target` without
`allow-unsafe-pr-checkout`.

### Still open

- **One maintainer.** Every pull request is merged with the admin bypass, since nobody else
  can approve. `maintainer-override` and `key-transition` need a second maintainer too.
  Add maintainers, then create the `registry-maintainers` and `core` teams (needs the
  `admin:org` scope) and put them in CODEOWNERS.
- **Organisation base permission is `write`.** Set it to `read` or none before anyone else
  joins: zreg counts triage or more as a registry maintainer.
- **zaun-web**: push it somewhere, deploy it with `/install-bot`, then set `ZAUN_APP_URL` in
  `deploy-site.yml`. The install flow after picking a community is untested in a browser.
- **Merging the `registry` branches** into each repository's `main`, and moving every `rev` pin
  to the merged commits. zaun-client 0.5.0 was released from its `registry` branch.
- **wasmtime 51.0.0** on zaun-community `main` has 13 RUSTSEC advisories (RUSTSEC-2026-0633 to
  0648); the `registry` branch already uses 51.0.1.
- **docs**: the minimatch advisory waits for a typedoc release that accepts minimatch 11.
- **Not yet seen live:** a pull request from a fork (needs another account), the weekly re-sign
  and the schedule keep-alive, provenance attestations of bot packages (the official bots are
  signed locally, so they show "provenance not checked").

### Publishing an official bot release

Build it from a commit on `official-bots` `main`, sign it with the offline publisher key, upload
it, then submit it in a pull request (`official-bots/sources/README.md` has the commands).
Before that, run it on the host library: `scripts/smoke-bots.sh official-bots/sources/smoke.txt
FILE.zbot…` installs the packages and drives every command.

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
7. **Git.** Push and change GitHub settings only when the user asks. Bot repositories take
   changes through pull requests only; never force-push, and never move a release tag.