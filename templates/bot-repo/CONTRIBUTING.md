# Contributing to {{zreg:name}}

This repository is a Zaun bot registry. It lists bots and their releases. It does not hold
bot source code or packages. Your bot's code stays in your own GitHub repository.

Being listed here means maintainers reviewed the listing and CI checked the package. It is
not a security audit.

## What you need

- A public GitHub repository with your bot's source.
- `zbot`, from the Zaun bot SDK. It runs the same whole-tree check registry CI runs, except
  the README rules.
- Optional: `zreg`, from the zaun-registry releases (check the download against its
  `.sha256` file), if you want to run that check on its own.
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

Build it, then pack, sign and check it:

```sh
zbot build
zbot release --source-repo <owner>/<repo> --source-rev "$(git rev-parse HEAD)" \
  --repo-id "$(gh api repos/<owner>/<repo> --jq .id)"
```

This writes `dist/<app_id>-<version>.zbot` and a release record next to it. Upload both to
a GitHub release of your repository, with the tag `v<version>`. `zbot submit` reads the
record from next to the package.

You can let GitHub Actions do this step instead. Call the `build-bot.yml` reusable workflow
from zaun-registry on your version tags. It builds, signs with the `ZBOT_SIGNING_KEY` secret,
attests the build and uploads the package. It prints the submit command when it is done.

## 3. Submit it

Fork this repository and clone your fork. This registry checks app ids against the official
registry, so download the official catalog first. Save it outside your fork, so it is never
committed:

```sh
curl -fsSL -o ../catalog.json https://zaunchat.github.io/official-bots/catalog.json
curl -fsSL -o ../catalog.json.sig https://zaunchat.github.io/official-bots/catalog.json.sig
```

Then run, from your fork:

```sh
zbot submit --registry . --package <path>/<app_id>-<version>.zbot \
  --url https://github.com/<owner>/<repo>/releases/download/v<version>/<app_id>-<version>.zbot \
  --publisher <handle>
```

`zbot submit` finds `../catalog.json` by itself and checks it with the official key in
`registry.toml`. Pass `--official <file>` if you saved it somewhere else. It refuses before
writing anything if it finds no official catalog.

The first time, also pass `--github-login <login> --github-id <id>`. `zbot submit` then
writes `publishers/<handle>.toml` with you as its maintainer and your key.

`zbot submit` writes `bots/<app_id>/listing.toml`, `README.md` and the release row. Lines
marked `TODO(zbot)` are yours to fill in. Run the same `zbot submit` command again when you
are done: it changes nothing and runs the checks again. When everything passes, it prints
the Git commands for the next step. The pull request check does more: it also checks who
opened the change and downloads your package.

If you have zreg, `zreg validate --repo . --official ../catalog.json` runs the whole-tree
check on its own, including the README rules: no hidden text-direction characters, and no
`https://` links to an IP address, a port or a user name.

## 4. Open the pull request

- **New publisher:** your first pull request holds only `publishers/<handle>.toml`. A key
  cannot sign a release in the pull request that adds it. `zbot submit` writes both the
  publisher file and the bot, so commit only the publisher file first:

  ```sh
  git switch -c publisher-<handle>
  git add publishers/<handle>.toml
  git commit -m "Add publisher <handle>"
  ```

  After it merges, update your fork's `main` from this repository, then open a second pull
  request with `bots/<app_id>/`.
- **One bot per pull request.** Change only `bots/<app_id>/` and your own publisher file.
- Do not change `.github/`, `registry.toml`, `advisories/` or `collections/`. Only
  maintainers change those.

## 5. Review

- The `zaun-registry/validate` check runs on every push and label change. It must pass.
- A review comment lists what changed: new permissions, new network hosts, the source
  compare link, the package size and the signing key.
- The labels `expands-permissions`, `new-publisher` and `new-bot` are set for you.
- A registry maintainer reads the change and approves it. A push after the approval needs a
  new approval. A green check never merges anything by itself.

After the merge, the publish workflow copies your package into this repository's releases,
checks it again and signs a new catalog. Your bot appears in the catalog a few minutes later.

## Updates

An update is the same flow with a new release row. Raise the version. Never edit an existing
release row. To withdraw a version, set `yanked = "<reason>"` on its row.

If you must change your signing key, first add the new key to your publisher file in its
own pull request. Then release with the new key, and say why in the pull request. A
maintainer has to apply the `key-transition` label, and every server must reinstall your
bot.

## Labels only maintainers apply

- `maintainer-override`: lets a maintainer approve a change the rules would refuse, such as
  a transfer or a repair.
- `key-transition`: allows a release signed by a new key.

CI counts them only when a registry maintainer other than the pull request's author applied
them and that maintainer has approved the pull request's current commit. So a maintainer approves first, then applies the
label. After a new push, the maintainer reviews the new commits, approves again and applies
the label again. An approval on its own does not run the check again; a maintainer re-runs
it from the Actions tab, or applies the label after approving.

## Stale pull requests

A pull request that waits on its author for 14 days gets a reminder. If there is no answer
14 days after that, it is closed. You can reopen it at any time.

## Problems with a bot or a name

Use the issue forms to report a bot or to dispute a name or a transfer. Report security
problems privately, as described in [SECURITY.md](SECURITY.md).

The policy maintainers follow for names, disputes, transfers, takedowns, advisories and
appeals is in the zaun-registry repository:
https://github.com/zaunchat/zaun-registry/blob/main/spec/governance.md
