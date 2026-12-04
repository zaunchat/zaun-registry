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
can be resolved with `cargo build --offline` when they are in the local cache. cargo-deny,
actionlint and zizmor are not installed globally; run them through `nix shell` as above.

## Going live

Everything below waits for the user. Agents never do any of it: no push, no GitHub
resource, no key. The steps are in the order they must happen.

### Steps that need the user's authorisation

1. **Make the registry keys.** Run `zreg keygen` twice, outside every repository: one key
   for the official registry and one for the community registry. Keep the secret files
   offline. Each `.pub` file holds the `key` and its registry id.
2. **Put the public keys everywhere they are pinned.** Each place holds a placeholder now:
   - `official-bots/registry.toml`: `key` (now `REPLACE-WITH-REGISTRY-PUBLIC-KEY`);
   - `community-bots/registry.toml`: `key`, and `[policy.official] key` (now
     `REPLACE-WITH-OFFICIAL-REGISTRY-PUBLIC-KEY`);
   - the host's built-ins: `BuiltinKeys::compiled` in
     `zaun-community/crates/zaun-host/src/registry/builtin.rs` returns no keys; compile the two
     keys in (the URLs there are already the Pages URLs);
   - the app's built-ins: `key: null, id: null` for `official` and `community` in
     `zaun-web/src/lib/registries.ts`;
   - the marketplace: `site/deploy/registries.json` (`REPLACE-WITH-…` keys and ids;
     `deploy-data.mjs` refuses the file until they are real and checks each id against its
     key);
   - the docs that say the keys do not exist yet: `spec/limitations.md` ("Keys"),
     `zaun-community/README.md`, the docs repo's "Coming soon" page, and the app's
     `AGENTS.md`.
3. **Create the GitHub repositories** `zaunchat/zaun-registry` (it answers 404 today),
   `zaunchat/official-bots` and `zaunchat/community-bots`.
4. **Push and re-lock, in this order.** The zaun-registry and zaun-community locks name a
   commit of each other, so one of them is locked twice.
   1. Rebase the zaun-community `registry` branch onto `v0.4.0` first: its head
      (`c295c10`) does not contain `v0.4.0` (`f92f7fe`), and its `Cargo.toml` still says
      version 0.3.0. **Migration clash:** `v0.4.0` adds
      `0013_message_mentions.sql`, and this branch adds `0013_bot_source.sql`. Rename ours to
      `0014_bot_source.sql` (and any test that names it) during the rebase. Re-run its gate,
      then push it.
      The other worktrees drifted too (counted on 5 December 2026): zaun-client `registry` is
      12 commits behind `zaun-v0.4.0`, zaun-bot 2 behind `main`, and zaun-web 164 behind
      `redesign` (the user's active branch). Rebase each and re-run its gate before pushing.
   2. zaun-registry: remove the `[patch."https://github.com/zaunchat/zaun-community"]` table
      from `Cargo.toml`, re-resolve `Cargo.lock` against GitHub, and push `main`.
   3. zaun-community: remove only `[patch."https://github.com/zaunchat/zaun-registry"]`.
      **Keep** the self-patch `[patch."https://github.com/zaunchat/zaun-community"]
      zaun-community-protocol = { path = "crates/zaun-community-protocol" }`: without it the
      graph holds a second protocol crate. (Its `Cargo.toml` comment says to remove both
      tables; that is wrong.) Re-resolve against the pushed zaun-registry commit and push
      again.
   4. zaun-bot: remove both `[patch]` tables, re-resolve, push the `registry` branch.
   5. zaun-client: remove the `zaun-community` and `zaun-registry` `[patch]` tables. **Keep**
      `[patch."https://github.com/zaunchat/zaun-client"] simplex-client = { path = "." }`.
      Re-resolve and push the `registry` branch.
   6. Delete the `~/.cargo/git` checkouts the `insteadOf` redirects created.
   7. Run `cargo deny --workspace check` in every repository. The `unmatched-source`
      warnings should go, except zaun-community's own URL, which the self-patch keeps.
   8. Before any release, pin the moving branches to `rev =`: zaun-bot, zaun-client
      (`zaun/Cargo.toml`) and zaun-registry use `branch = "registry"`; zaun-bot,
      zaun-community and zaun-client use `branch = "main"` of zaun-registry. Once the
      `registry` branches merge, the branch names change too.
5. **Release zreg.** Tag `zreg-v0.1.0` on `main`; `release-zreg.yml` refuses a `[patch]`
   table or a tag off `main`. Take the tarball's SHA-256, then pin the release commit SHA
   (replacing `@0000000000000000000000000000000000000000 # zreg-v0.1.0`) and the
   `zreg-sha256` value (now 64 zeros) in `.github/workflows/validate.yml` and `publish.yml`
   of `official-bots`, `community-bots` and `templates/bot-repo/`.
6. **Release zaun-client with the registry bindings.** `zaun-v0.4.0` already exists upstream
   without them, so the local tarball's version 0.4.0 is taken: bump it (for example to
   0.5.0) after rebasing, rebuild, and release. Then in zaun-web change
   `"zaun-client": "file:../zaun-client-registry/target/dist/zaun-client-0.4.0.tgz"` to the
   release URL and run `bun install`, so `bun.lock` pins the released hash.
   Before bumping the zreg pin in a bot repository later, run the new `zreg validate` on that
   repository first, with `--previous <live catalog>` as the publish run passes it. A README
   published unchanged only warns there, but any other new whole-tree rule an old file breaks
   blocks every publish, including the weekly re-sign, until the catalog expires.
7. **Set up each bot repository on GitHub**, as `crates/zreg/README.md` describes ("Create
   the GitHub repository" to "The first publish"):
   - teams `registry-maintainers` and `core`; triage or more only for maintainers; base
     repository permission none or read; the five labels;
   - a `main` ruleset: required `zaun-registry/validate` status from GitHub Actions, one
     code-owner approval, stale approvals dismissed, approval of the last push, up to date
     before merging, no force pushes or deletions, empty bypass list;
   - a tag ruleset for `*@*`;
   - default workflow permissions read-only, and "Allow GitHub Actions to create and approve
     pull requests" off;
   - Pages from GitHub Actions, the `github-pages` environment limited to `main`;
   - immutable releases on;
   - the `publish` environment limited to `main`, with the secret `ZREG_SIGNING_KEY` (the
     whole secret key file).
8. **Set up zaun-registry on GitHub:** a `zreg-v*` tag ruleset, Pages from GitHub Actions,
   and the `github-pages` environment limited to `main`. Decide `ZAUN_APP_URL` for the deploy:
   nothing sets it now, so the marketplace says the app cannot install bots from it yet.
9. **First publishes.** Run the official registry's Publish workflow with `first-build`
   first. The community registry validates app ids against the live official catalog, so
   it comes second. Check each with `zreg verify --key <.pub> <catalog URL>`.
10. **First marketplace deploy.** Run `deploy-site.yml` by hand with `first-deploy`. Then,
    optionally, give the bot repositories a `MARKETPLACE_DISPATCH_TOKEN` (fine-grained,
    zaun-registry only, Actions: write) and add the notify job to their publish workflows.
11. **Docs.** zaun-community's `docs/community-protocol/specification.md` (the `source`
    fields, the `bot.install` and `bot.update` rows) and its `AGENTS.md` sit in paths
    `.git/info/exclude` hides; copy them into the real `docs` tree by hand. The docs repo's
    "Coming soon" entries move to the guides when the features reach `main`.

### Local wiring to revert, by repository

- **zaun-registry.** `Cargo.toml` `[patch]` and the lock resolved through the local
  redirect (step 4). `scripts/lib/e2e-host/Cargo.toml` takes `zaun-host`, the engine and the
  protocol by path with two `[patch]` tables: a local test driver, kept out of the workspace
  and CI. `scripts/e2e.sh` builds `zaun-host` from `../zaun-community-registry`, rewrites the
  `zbot new` project's zaun-bot dependency to a local path and copies the host's `Cargo.lock`
  each run.
- **zaun-community.** The `zaun-registry` `[patch]` and the lock (step 4). `deny.toml` allows
  the two git sources; cargo-deny warns they are "not encountered" while patched.
- **zaun-bot.** Both `[patch]` tables and the lock (step 4).
- **zaun-client.** Two `[patch]` tables and the lock (step 4). The 0.4.0 tarball exists only
  as `target/dist/zaun-client-0.4.0.tgz` (step 6). Its `package.json` keeps
  `prepare: ../scripts/build-zaun-js.sh`; strip it from the released package.
- **zaun-web.** The `file:` tarball dependency (step 6).

### Unverified until pushed, by repository

GitHub behaviour that cannot run locally is listed in full in
[`spec/threat-model.md`](spec/threat-model.md#9-unverified-until-pushed); the marketplace
deploy's items are in [`spec/hosting-and-costs.md`](spec/hosting-and-costs.md#checked-only-once-the-repositories-are-live).
In short:

- **zaun-registry:** `cargo build --locked` and `cargo deny` on CI; the `zreg-v*` release
  (musl and macOS builds, attestation, the `[patch]` and tag-on-`main` refusals); the
  `deploy-site.yml` first deploy, live deploy state, schedule keep-alive, expiry alert and
  run time; Dependabot `cooldown`; `zreg --github api` against the real API.
- **official-bots and community-bots:** rulesets and required reviews; the commit status
  from `pull_request_target`; the review job's permissions; label actors from the API;
  environment-scoped secrets; immutable releases and release asset host names; draft,
  upload and publish of re-hosted releases; first-build's 404 from Pages; the weekly
  re-sign's schedule keep-alive.
- **zaun-community:** a release build without `test-registry-keys` that holds the real keys;
  `zaun-host run` with registries and the daily schedule end to end (the e2e test uses a
  driver on an in-memory relay); network fetches outside unit tests.
- **zaun-bot:** `build-bot.yml` with `gh attestation verify`; the `wasm-tools@1.263.0` pin on
  CI; `@zaun/bot` on npm (TypeScript publishing waits for it).
- **zaun-web:** the install flow after choosing a community (uploads,
  `installBot`/`updateBot` with `source`, the result screen); CORS on release downloads; a
  real registry instead of the demo ones.
- **docs:** none beyond the content moves in step 11.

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
