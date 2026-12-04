# Contributing to {{zreg:name}}

This repository is a Zaun bot registry. It lists bots and their releases. It does not hold
bot source code or packages. Your bot's code stays in your own GitHub repository.

The maintainers of this registry decide what it lists. A listing is not a security audit.

## What you need

- A public GitHub repository with your bot's source.
- `zbot`, from the Zaun bot SDK.
- `zreg`, from the zaun-registry releases (check the download against its `.sha256` file).
- A GitHub account. The registry knows you by its numeric id
  (`gh api users/<login> --jq .id` prints it).

## 1. Make a publisher key, once

```sh
zbot keygen
```

It prints your key id and where it wrote the key. Back the key file up somewhere safe. If you
lose it, every server that installed your bot must reinstall it. Never commit the key file
and never paste it anywhere.

## 2. Release your bot

```sh
zbot build
zbot release --source-repo <owner>/<repo> --source-rev "$(git rev-parse HEAD)" \
  --repo-id "$(gh api repos/<owner>/<repo> --jq .id)"
```

This writes `dist/<app_id>-<version>.zbot` and a release record next to it. Upload both to
a GitHub release of your repository, with the tag `v<version>`. `zbot submit` reads the
record from next to the package. The `build-bot.yml` reusable workflow from zaun-registry
can do this step for you on every version tag.

## 3. Submit it

Fork this repository, clone your fork, and run from it:

```sh
zbot submit --registry . --package <path>/<app_id>-<version>.zbot \
  --url https://github.com/<owner>/<repo>/releases/download/v<version>/<app_id>-<version>.zbot \
  --publisher <handle>
```

The first time, also pass `--github-login <login> --github-id <id>`. Fill in the lines
marked `TODO(zbot)`, then run the same `zbot submit` command again: it checks the whole tree,
as `zreg validate --repo .` does, except the README rules. Run `zreg validate --repo .` for
those. The pull request check does more: it also checks who opened the change and downloads
your package.

## 4. Open the pull request

- **New publisher:** your first pull request holds only `publishers/<handle>.toml`. A key
  cannot sign a release in the pull request that adds it. `zbot submit` writes both files,
  so commit only `publishers/<handle>.toml` first. After it merges, open a second pull
  request with `bots/<app_id>/`.
- **One bot per pull request.** Change only `bots/<app_id>/` and your own publisher file.
- Only maintainers change `.github/`, `registry.toml`, `advisories/` and `collections/`.

## 5. Review

The `zaun-registry/validate` check must pass, and a maintainer must approve after the last
push. The maintainer-only labels count only when the maintainer who applied them has
approved the current commit: approve first, then apply the label. A review comment lists new permissions, new network hosts and the source compare link.
After the merge, the publish workflow re-hosts your package and signs a new catalog.

## Updates

Add a new release row with a higher version. Never edit an existing row. To withdraw a
version, set `yanked = "<reason>"` on its row. A new signing key goes into your publisher
file in its own pull request first. The release it signs needs the maintainer-only
`key-transition` label, and every server must reinstall your bot.

## Stale pull requests

A pull request that waits on its author for 14 days gets a reminder. If there is no answer
14 days after that, it is closed. You can reopen it at any time.

## Security

Report security problems privately, as described in [SECURITY.md](SECURITY.md).
