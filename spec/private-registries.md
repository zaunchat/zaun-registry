<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Running your own registry

Status: draft. Part of the [registry specification](registry-spec.md).

A private registry is a bot registry that anyone runs, apart from the Zaun project's official
and community registries. It uses the same files, the same tools and the same checks. It has
its own key, its own maintainers and its own rules. Use one for a team's own bots, for bots
you test before you publish them, or for hosts with no internet access.

This guide runs one registry from start to finish: the key, the repository, a first bot, the
signed catalog, publishing it, and adding it to a host and to the app. The commands were run
on a local copy of everything, with these differences: `zbot release` was given a ready-made
component with `--component`, `--previous` was given a directory rather than a URL, and the
host read the registry through `mirror_dir`. Fetching from GitHub Pages or a web server has
not been tried end to end. The examples call the registry **Acme Bots**, its GitHub owner
`acme`, and a publisher `acme-dev`.

What a private registry cannot do:

- It never shows **Official** or **Community** ([below](#why-it-never-shows-official-or-community)).
- It cannot use the app ids under `chat.zaun` and `org.zaun`.
- It is trusted only where someone added its key: on a host, or in the app.

## What you need

- `zreg`, the registry tool. There is no release of it yet, so build it from a checkout of
  zaun-registry: `cargo build --release -p zreg` writes `target/release/zreg`. Until its
  dependencies are published, this works only next to a local checkout of zaun-community.
- `zbot`, for whoever publishes a bot.
- A place to serve files over `https`: GitHub Pages, any static web host, or a directory that
  hosts read directly.

## 1. Make the registry key

```sh
mkdir keys
zreg keygen keys/acme-registry.key
```

```
registry id: VCIg8xRQAQeUq5sYduw8K4KyxklrlfkdB0PHxfXTUTs
public key:  keys/acme-registry.key.pub
Put the .pub file's `key` value in registry.toml. Back up the secret key: losing it means a new registry id.
In CI, store the whole secret key file in the ZREG_SIGNING_KEY secret.
```

- `keys/acme-registry.key` is the secret key, mode `0600`. Keep it outside every Git
  repository, and keep an offline backup.
- `keys/acme-registry.key.pub` is the public key. Share it. Hosts and the app pin it.
- The **registry id** is the key's id. Install links and the app name the registry by it.

Losing the key, or changing it, means every host and app must be told the new key. See
[Rotating the registry key](#rotating-the-registry-key).

## 2. Create the registry

```sh
zreg init acme-bots --profile private --name "Acme Bots" \
  --url https://acme.github.io/acme-bots --key keys/acme-registry.key.pub --source-owner acme
```

`--url` is where the catalog will be served; `catalog_url` becomes
`https://acme.github.io/acme-bots/catalog.json`. `zreg init` writes:

```
acme-bots/registry.toml              name, profile, key, catalog_url and policy
acme-bots/publishers/ bots/ advisories/ collections/
acme-bots/README.md CONTRIBUTING.md SECURITY.md .gitignore
acme-bots/.github/workflows/validate.yml publish.yml
acme-bots/.github/CODEOWNERS PULL_REQUEST_TEMPLATE.md ISSUE_TEMPLATE/
```

Put your own rules in `CONTRIBUTING.md` and `SECURITY.md`; the Zaun project's governance does
not bind your registry. Without `--key`, `registry.toml` holds a placeholder that
`zreg validate` refuses, so a registry cannot go live without its own key.

**Packages on your own server.** By default a release may only link to a GitHub release
download, and the catalog points at the registry repository's own GitHub releases. To serve
packages from another host, list it in `registry.toml`:

```toml
[policy]
artifact_hosts = ["github.com", "bots.acme.example"]
```

## 3. Add a publisher and a bot

A publisher makes a key, builds and releases the bot (`zbot build`, then `zbot release`),
uploads the package to a GitHub release of the bot's source repository, and adds it to a
checkout of the registry:

```sh
zbot keygen -o keys/publisher.key
zbot release --key keys/publisher.key --source-repo acme-dev/pingbot \
  --source-rev "$(git rev-parse HEAD)" --repo-id <the repository's numeric GitHub id>
zbot submit --registry acme-bots --package dist/io.github.acme-dev.pingbot-1.0.0.zbot \
  --url https://github.com/acme-dev/pingbot/releases/download/v1.0.0/io.github.acme-dev.pingbot-1.0.0.zbot \
  --publisher acme-dev --github-login acme-dev --github-id <the account's numeric GitHub id>
```

The first `zbot submit` of a bot writes `publishers/acme-dev.toml` and the bot's
`listing.toml`, `README.md` and `releases.toml`. It then stops with `TODO(zbot)` marks to
fill in, such as the licence. Fill them in, delete the marks, and run `zbot submit` again
without `--github-login` and `--github-id`. Then check the whole registry:

```sh
zreg validate --repo acme-bots
```

```
Acme Bots: 1 bot, 1 publisher: ok (0 warnings)
```

On GitHub, a publisher sends these files as pull requests, and the `validate.yml` workflow
checks each one. The publisher file goes in its own pull request first: a key cannot sign a
release in the pull request that adds it. See [Governance](governance.md) for how the Zaun
project reviews; your registry decides its own process.

## 4. Build and sign the catalog

The build reads each release from a directory of packages named
`<app_id>-<version>.zbot`: the files publishers uploaded. It checks every one against its
release row and refuses a file that was changed.

```sh
mkdir packages
cp dist/io.github.acme-dev.pingbot-1.0.0.zbot packages/
zreg build --repo acme-bots --packages packages --first-build --out site
zreg sign --key keys/acme-registry.key site/catalog.json
zreg verify --key keys/acme-registry.key.pub --histories site/catalog.json
```

```
catalog.json: serial 1796409615, 1 bots, issued 1796409615, expires 1799001615; written to site
signed site/catalog.json (registry VCIg8xRQAQeUq5sYduw8K4KyxklrlfkdB0PHxfXTUTs, serial 1796409615); wrote site/catalog.json.sig
site/catalog.json: registry VCIg8xRQAQeUq5sYduw8K4KyxklrlfkdB0PHxfXTUTs (Acme Bots), serial 1796409615, issued 1796409615, expires 1799001615, 1 bots: ok
```

`site/` now holds `catalog.json`, `catalog.json.sig`, `history/<app_id>.json` and the bots'
README and pictures under `bots/`.

- **`--first-build` is for the very first build only.** zreg first asks `catalog_url`. It
  goes ahead only on "not found" (HTTP 404). A catalog already served there refuses the build,
  and so does no answer: without a network connection it stops with `E-FETCH`.
- **Every later build** names the last published catalog, as its URL or the directory of the
  last build, and writes to a new directory:

  ```sh
  zreg build --repo acme-bots --packages packages --previous site --out next
  zreg sign --key keys/acme-registry.key next/catalog.json
  rm -rf site && mv next site
  ```

  `--out` must be new or empty. The serial goes up, and a release that was published can never
  disappear or change, except to become yanked.
- **Signing in CI.** `zreg sign` without `--key` reads the whole key file from the
  `ZREG_SIGNING_KEY` environment variable.
- **Packages on your own server.** Add `--asset-base https://bots.acme.example/packages`. The
  catalog then points each release at
  `https://bots.acme.example/packages/<app_id>@<version>/<app_id>-<version>.zbot` (the `@` is
  written `%40` in the URL). Without it, the base is the GitHub releases of the repository in
  `homepage`.
- **Re-sign before it expires.** A catalog expires 30 days after it is signed by default
  (`catalog_lifetime_days`, at most 45). Hosts and the app refuse to install or update from an
  expired catalog. Build and sign again at least once a week, even when nothing changed.

## 5. Publish it

### GitHub Pages, with the publish workflow

`zreg init` writes `.github/workflows/publish.yml`. On every push to `main`, once a week, and by
hand, it re-hosts new releases as GitHub releases of the registry repository, builds and signs
the catalog, and deploys it to Pages. Its header lists the setup: Pages from GitHub Actions, a
`publish` environment limited to `main` holding the `ZREG_SIGNING_KEY` secret, immutable
releases, and one run by hand with `first-build` checked.

**Not usable yet.** Both workflows call reusable workflows from zaun-registry and run a released
`zreg`, pinned by commit and SHA-256. There is no release yet, so the pins are placeholders of
zeros. Until the first zreg release, publish by hand as below.

### Any static host

Copy everything in `site/` to the web root, so that `catalog.json` is served at `catalog_url`
and `catalog.json.sig` and `history/` sit next to it. Then put each package where the catalog
points:

- with the default asset base, as a GitHub release of the registry repository with the tag
  `<app_id>@<version>` and the asset `<app_id>-<version>.zbot`;
- with `--asset-base`, at `<base>/<app_id>@<version>/<app_id>-<version>.zbot`.

Hosts fetch with strict rules: `https` only, redirects only to the hosts in the catalog's
`redirect_hosts`, no cookies, and no private or loopback addresses unless the host's
operator allows them for this registry (`private = true`, below).

### A directory, for hosts without internet

A host can read the registry from disk with `mirror_dir`. Lay it out as published, with the
packages in `packages/`:

```sh
mkdir -p mirror/packages
cp -a site/. mirror/
cp packages/*.zbot mirror/packages/
```

```
mirror/bots/io.github.acme-dev.pingbot/README.md
mirror/catalog.json
mirror/catalog.json.sig
mirror/history/io.github.acme-dev.pingbot.json
mirror/packages/io.github.acme-dev.pingbot-1.0.0.zbot
```

The host checks the signature and every digest exactly as for a download; the location adds no
trust. Copy a fresh mirror after every build. Once a host has seen a catalog, it refuses an
older one as a rollback, so a stale mirror stops installs until it is refreshed.

## 6. Add it to a host

Add the registry to the host's `zaun-host.toml`, then restart the host:

```toml
[[bots.registry]]
name = "acme"                                          # a-z, 0-9 and -
url = "https://acme.github.io/acme-bots/catalog.json"  # the catalog_url, https only
key = "AQ3h8W1u…"                                      # the `key` line of acme-registry.key.pub
# mirror_dir = "/srv/acme-registry"                    # an absolute path: read from disk
# private = true                                       # allow private and loopback addresses
```

`url` is required even with `mirror_dir`: it names the registry. `private = true` lets the
host fetch the catalog from a private or loopback address. It covers packages too when the
packages sit on the catalog's own host: set `artifact_hosts = ["<catalog host>"]` in
`registry.toml` and build with `--asset-base` on that host. The host then follows no
redirect for a package. Packages on any other host must come from public addresses. For a
registry that lives only on an internal network, `mirror_dir` also works.

Check it. This works while the host is stopped:

```sh
zaun-host bot registry list
```

```
registry "official" skipped: no registry key is built into this release
registry "community" skipped: no registry key is built into this release
acme
  key VCIg8xRQAQeUq5sYduw8K4KyxklrlfkdB0PHxfXTUTs  mark third_party
  https://acme.github.io/acme-bots/catalog.json (mirror /srv/acme-registry)
  stored serial none; current until 1799001615
```

Compare the key id with the registry id from step 1. Then, with the host running:

```sh
zaun-host bot search --registry acme ping
zaun-host bot install --community <ID> --registry acme io.github.acme-dev.pingbot
zaun-host bot update --community <ID> --all --check
```

`install` takes the release from the verified catalog, downloads it, checks its size and
SHA3-256, and then runs the host's normal package checks and grant review. Name a version
(`io.github.acme-dev.pingbot@1.0.0`) to install one that is no longer the latest. The bot's card
records where it came from: `{"kind": "third_party", "registry_name": "acme", …}`.

To let in only bots that a configured registry lists, and to drop the built-in registries:

```toml
[bots]
default_registries = false
install_policy = "registries"
```

## 7. Add it to the app

In the app, open **Settings → Bot Registries → Add a Registry**:

1. Enter a name, the catalog URL, and the registry key. Paste the whole `.pub` file or only its
   key.
2. Press **Check Key**. The app shows the key id.
3. Compare it with the registry id you publish, then press **Add Registry**.

Install links from a marketplace name a registry by its id. The app ignores a link to a
registry it does not have, and never adds one from a link. A catalog URL must be `https`;
plain `http` works only for this computer (`localhost`, `127.0.0.0/8`, `[::1]`), for testing.

Publish the registry id somewhere people already trust, such as your README, so they can
compare it.

## Why it never shows Official or Community

The **Official** and **Community** marks come from one thing: the key that signed the catalog,
compared with the official and community keys built into the host and the app. A private
registry signs with its own key, so it can never match. Its `profile`, its name and every
other field are ignored for marks. A host shows its bots as `third_party`; the app shows
"From key VCIg8xRQ · “acme”". The key comes first and the name is quoted, because the name is
whatever the person who added the registry typed.

A mark says where a bot came from. It never says that the bot is safe. The bot runs in a
sandbox with only the grants its owner approves.

## Rotating the registry key

zreg has no command for this yet. The registry id is the key's id, so a new key is a new
registry to every host and app.

**On the registry.** Make a new key with `zreg keygen` and put its `key` in `registry.toml`.
A build against the last catalog then stops, because that catalog was signed by the old key:

```
error[E-CATALOG-SIGNATURE] catalog.json.sig: previous catalog site/catalog.json: the catalog signature does not verify under the pinned key 55i1iB76qJ2hF99oIfkGbNScvKYVdi3znG-kv9KuM-E
```

`--first-build` is refused while the old catalog is still served at `catalog_url`. So, until
zreg supports a key change, start the new key's catalog with a first build, which skips the
history check against the old one:

- serve it at a new `catalog_url`, for example `…/v2/catalog.json` (this was tried); or
- take the old catalog down so `catalog_url` answers 404, then build. This was not tried, and
  hosts get errors from the registry until the new catalog is up.

Neither way has been tried with the GitHub publish workflow.

**On every host.** Change `key` (and `url`, if it moved) in `[[bots.registry]]` and restart.
Bots installed before the change still name the old registry id, so they no longer update
from the registry:

```
io.github.acme-dev.pingbot did not come from a configured registry; give a file or URL
```

For each such bot, either:

- remove it and install it again from the registry. It is a new install: its storage is
  deleted and its owner reviews its grants again. Its card names the new registry again; or
- update it from a package file or an `https://` URL with `--sha3`. It keeps its storage, but
  its source becomes `direct`: no mark, and no registry updates after that.

The host keeps the old key's last serial. `zaun-host bot registry reset <old registry id>`
deletes it; the new key needs no reset.

**In the app.** Remove the registry and add it again with the new key.

**If the key leaked.** Rotate at once and tell everyone who added the registry. Until their
configuration changes, the old key can sign catalogs that their hosts and apps accept. A
host still requires each bot's pinned publisher key for updates, so a forged catalog cannot
change a bot that is already installed, but it can list any package for new installs.
