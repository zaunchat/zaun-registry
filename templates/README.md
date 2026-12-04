# Templates

MIT licensed (see [LICENSE](LICENSE)), so registry operators can copy them freely.

## bot-repo

The files `zreg init` writes into a new registry repository besides `registry.toml`. They
are compiled into zreg (`crates/zreg/src/init/templates.rs`), so a change here needs a zreg
rebuild.

| Path in the new registry | Source | Profiles |
|---|---|---|
| `.github/workflows/validate.yml` | `bot-repo/.github/workflows/validate.yml` | all |
| `.github/workflows/publish.yml` | `bot-repo/.github/workflows/publish.yml` | all |
| `.gitignore` | `bot-repo/gitignore` | all |
| `.github/PULL_REQUEST_TEMPLATE.md` | `bot-repo/.github/PULL_REQUEST_TEMPLATE.md` | all |
| `.github/ISSUE_TEMPLATE/*.yml` | `bot-repo/.github/ISSUE_TEMPLATE/` | all |
| `.github/CODEOWNERS` | `bot-repo/.github/CODEOWNERS` | community |
| `.github/CODEOWNERS` | `bot-repo/profiles/official/CODEOWNERS` | official |
| `.github/CODEOWNERS` | `bot-repo/profiles/private/CODEOWNERS` | private |
| `CONTRIBUTING.md` | `bot-repo/CONTRIBUTING.md` | community |
| `CONTRIBUTING.md` | `bot-repo/profiles/official/CONTRIBUTING.md` | official |
| `CONTRIBUTING.md` | `bot-repo/profiles/private/CONTRIBUTING.md` | private |
| `README.md` | `bot-repo/README.md` | all |
| `SECURITY.md` | `bot-repo/SECURITY.md` | all |

`bot-repo/registry.example.toml` is a reference only. `zreg init` writes `registry.toml`
itself.

`zreg init` replaces these markers: `{{zreg:name}}`, `{{zreg:profile}}`,
`{{zreg:catalog_url}}`, `{{zreg:owner}}` and `{{zreg:repo}}`. It leaves GitHub's `${{ }}`
expressions alone.

## Pinned values in the workflows

The two caller workflows pin three values that only exist once zreg is released:

- the zaun-registry commit after `@` in `uses:` (all zeros until then);
- `zreg-version`;
- `zreg-sha256` (all zeros until then).

The reusable workflows refuse the all-zero SHA-256 with a message saying what to set, and
GitHub refuses the all-zero commit, so an unfilled template fails loudly. After each zreg
release, update all three here so new registries start with working values.
