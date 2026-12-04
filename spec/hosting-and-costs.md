# Hosting and costs

Version 1. Status: draft. Part of the [registry specification](registry-spec.md).

This document says where the registries and the marketplace are hosted, what that costs, how
big they get, which limit is reached first, and how to move to another host. The sizes were
measured on 4 December 2026. The GitHub limits were read from GitHub's documentation the same
day.

## What runs where

| Part | Where | What it holds |
|---|---|---|
| `official-bots`, `community-bots` repositories | GitHub, public | listings, publisher files, pictures, advisories |
| Re-hosted packages | GitHub releases of each registry | one release per bot version, one `.zbot` asset each |
| Each registry's catalog | GitHub Pages of each registry | `catalog.json`, `catalog.json.sig`, `history/`, `bots/` (listing files and pictures) |
| Validation, publishing, the weekly re-sign | GitHub Actions of each registry | the reusable workflows of `zaun-registry` |
| The marketplace | GitHub Pages of `zaun-registry` | a static site built from the verified catalogs |
| Marketplace builds | GitHub Actions of `zaun-registry` | `deploy-site.yml`: on push, hourly, daily and on dispatch |
| `zreg` releases | GitHub releases of `zaun-registry` | one binary archive per version, pinned by SHA-256 |

There is no server, database, search service or analytics anywhere. Every file is static.

## What it costs today

Nothing. All of it is $0:

- Public repositories use standard GitHub-hosted runners for free.
- GitHub Pages is free for public repositories.
- Releases have no limit on total size and none on bandwidth.
- The sites use `github.io` addresses, so there is no domain to pay for.
- Search runs in the visitor's browser from a prebuilt index.

The first likely cost is a domain name, when the project wants addresses it controls (see
"Moving to another host").

## GitHub limits that apply

| Limit | Value | Kind |
|---|---|---|
| Published Pages site | 1 GB | hard |
| Pages bandwidth | 100 GB per month | soft |
| Pages builds | 10 per hour; does not apply to sites deployed by a custom Actions workflow, which all of ours are | soft |
| Pages deployment | times out after 10 minutes | hard |
| Pages requests | rate limits may apply (HTTP 429) | not stated |
| File in a release | under 2 GiB | hard |
| Assets per release | 1,000 | hard |
| Total release size, release bandwidth | no limit | |
| Repository size | ideally under 1 GB, strongly recommended under 5 GB | guidance |
| File in a repository | warning over 50 MiB, blocked over 100 MiB | hard |
| Standard runners in public repositories | free | |
| Concurrent jobs (Free plan) | 20 | hard |
| `GITHUB_TOKEN` API requests | 1,000 per hour per repository | hard |
| Scheduled workflows in a public repository | disabled after 60 days without repository activity | hard |

The registry's own limits keep every file small: a package is at most 65 MiB, a picture at
most 1 MiB, an icon at most 256 KiB, and a listing has at most 8 screenshots.

## Measured sizes

How they were measured:

- `scripts/demo-registry.sh` builds two signed registries: an official one with 1 bot and a
  community one with 4 bots, 7 releases and one advisory.
- `site/scripts/synthetic-catalog.mjs` writes 1,000 and 5,000 bots in the marketplace's data
  format. Each bot copies one of the demo bots, with its README, previews, permission changes
  and pictures. `site/scripts/perf-build.mjs` then builds and tests the site in a copy.
- The demo has only five bots, so the per-bot catalog figure is checked against the earlier
  measurement of a synthetic 5,000-bot catalog in the registry specification (3.2 KB per bot).

### A registry

| File | Measured | Per unit |
|---|---|---|
| `catalog.json`, official, 1 bot | 3,777 bytes | |
| `catalog.json`, community, 4 bots, an advisory, a pre-release | 13,238 bytes (4,561 gzip) | about 3 KB per bot |
| `catalog.json`, 5,000 synthetic bots (earlier measurement) | about 15.5 MiB | **3.2 KB per bot** |
| `catalog.json.sig` | 4,500 bytes | fixed |
| `history/<app_id>.json`, 1 release | 984 to 1,033 bytes | |
| `history/<app_id>.json`, 2 releases | 2,159 to 2,225 bytes | **about 1.2 KB per release** |
| `bots/` (listing files and pictures), demo | 40,974 bytes for 4 bots | about 10 KB per bot with small pictures |

A history file holds the full manifest of every release, so bots with long manifests make
bigger rows. The catalog holds only the latest release per channel, so it grows with the
number of bots, not releases.

### The marketplace

| Bots | Site size | Files | Pages | Build time, peak memory |
|---|---|---|---|---|
| 5 (demo) | 2.9 MB | 329 | 35 | 2 s, 403 MB |
| 1,000 | 91.2 MB | 3,643 | 2,248 | 9 s, 530 MB |
| 5,000 | 445.9 MB | 16,987 | 11,158 | 40 s, 1,016 MB |

The two synthetic builds fit **2.6 MB plus 88.7 KB per bot**. Per bot, that is about 69.5 KB
of bot pages (the detail page and its versions page), 6.8 KB of publisher pages, 3.7 KB of
category pages and 6.5 KB of pictures. The search index is 282 KB at 1,000 bots and 1.43 MB
at 5,000 (about 53 bytes per bot after gzip). The verifier's WebAssembly is a fixed 1.3 MB.

The synthetic bots reuse the demo's small pictures. Real listings will have larger ones, and
pictures are copied to the marketplace as they are. Every 100 KB of pictures per bot adds
100 MB at 1,000 bots.

## When each limit is reached

In the order they arrive:

1. **The catalog size, at about 2,600 bots per registry.** The builder warns when
   `catalog.json` passes 8 MiB, and refuses at 16 MiB, about 5,200 bots. Sharding is the
   growth path (see below). The warning is the signal to start it.
2. **The marketplace search index, at about 5,900 bots.** Past that, the index budget in
   `site/PERFORMANCE.md` is reached, and the index must be split or slimmed.
3. **The marketplace's 1 GB, at about 11,200 bots** with the synthetic pictures. Pictures move
   this a lot: at 300 KB of pictures per bot it is about 2,600 bots. A bot that uses every
   allowance (an icon of 256 KiB and 8 screenshots of 1 MiB) needs over 8 MiB, so 1 GB holds
   about 120 such bots. Resized picture variants and a per-bot picture budget on the
   marketplace keep this in check. Measure real listings before the first thousand bots.
4. **A registry's own 1 GB of Pages.** It holds the catalog, the histories and every bot's
   listing files and pictures. Pictures dominate here too, by the same arithmetic.
5. **A registry repository's size.** The pictures live in Git, and every replaced picture
   stays in its history. Watch the size from 1 GB on.
6. **Bandwidth, 100 GB per month per site.**
   - The marketplace: a first visit with a search downloads the page, the shared styles,
     scripts and fonts (at most about 400 KB, mostly fonts) and the search index (54 KB
     gzip at 1,000 bots, 266 KB at 5,000). So roughly 150,000 to 200,000 such visits a
     month. This is an estimate from the file sizes, not a measurement of real visits.
     Later visits use the browser's cache.
   - A registry: hosts that turn on the daily update check fetch `catalog.json` every day.
     The fetcher the host uses (the registry library's) asks for gzip, which Pages serves;
     the demo catalog shrinks to 34%. At 1,000 bots (3.2 MB, about 1.1 MB compressed)
     that is about 33 MB per host per month, so about 3,000 such hosts reach the soft
     limit. It does not ask for an unchanged copy (`If-None-Match`): the library keeps no
     cache between checks, so each check still costs the whole compressed file. Answering
     "not modified" when nothing changed would allow more hosts still.
   - Package downloads come from releases, which have no bandwidth limit.
7. **Releases.** One release per bot version and one asset per release: neither the 2 GiB nor
   the 1,000-asset limit comes near.
8. **Actions.** Free on public repositories. An hourly marketplace run that finds nothing new
   takes under a minute. A full build compiles zreg and the verifier, so it takes several
   minutes. That has not been timed on GitHub yet.

## Keeping the schedules alive

Two schedules matter:

- each registry's **weekly re-sign** (its `publish.yml`). A catalog expires 30 days after it
  is signed. Without the re-sign, hosts refuse the catalog after 30 days, and a community
  registry freezes when the official catalog expires.
- the marketplace's **hourly and daily runs** (`deploy-site.yml`). Without them the site keeps
  showing old data, but it never shows a catalog it did not verify.

GitHub turns off scheduled workflows in a public repository after 60 days without activity.
A re-sign is not a commit, so a quiet registry would lose its schedule. Three things guard
against that:

- **Keep-alive.** Each scheduled run re-enables its own workflow through the GitHub API, with
  only `actions: write`. There is no commit. This is meant to reset the 60-day timer.
  GitHub does not document what counts as activity, so whether it does is checked only once
  the repositories are live.
- **The expiry watch.** Every full marketplace build, and so at least the daily one, verifies
  both catalogs. It fails a separate "Catalog expiry watch" job when one expires within 20
  days. With a weekly re-sign of a 30-day catalog (the default lifetime), a catalog normally
  has 23 to 30 days left, so the alert means a re-sign is at
  least several days late. GitHub sends a failed scheduled run to the person who last changed
  its schedule. The watch runs every day, not every month: a monthly check could miss a
  30-day expiry entirely. It does not open an issue, so it needs no write permission.
- **The manual fallback.** If a schedule was turned off: open the repository's Actions tab,
  select the workflow, choose "Enable workflow", then "Run workflow" on `main`. For a registry
  that signs a new catalog at once. A commit to the default branch, such as a merged pull
  request, is likely to count as activity too, but GitHub does not say so.

GitHub may delay or skip scheduled runs when it is busy. The 7-day margin between the weekly
re-sign and the 20-day alert covers that.

## How the marketplace is built

`deploy-site.yml` runs on every push to `main` that touches the site or the crates, every
hour, once a day, when a registry signals a new catalog, and by hand.

1. A quick check compares each live catalog's bytes and the commit with what the live site was
   built from. The hourly run and a registry's signal stop here when nothing changed. A push,
   a manual run and the daily run always rebuild.
2. zreg is built from the same commit.
3. `zreg aggregate` verifies each catalog under the key pinned in
   `site/deploy/registries.json`. It is never told to accept an expired catalog. If it
   refuses anything, the run fails and the live site stays as it was.
4. The verifier is built for the browser, with pinned tools. Then `npm ci`, `npm run build`
   and `npm test`. The test fails a deploy that lacks the verifier.
5. The site is deployed to Pages.

### The pinned registries

`site/deploy/registries.json` names each registry the marketplace shows: its catalog address,
its kind, its registry id and its public key. The key and id come from the registry's `.pub`
file. The file now holds placeholders that start with `REPLACE-WITH-`. Every run refuses a
placeholder, so nothing is deployed until real keys are in. A production config must also use
https addresses and give each id; the run checks the id against the one zreg computes from
the key.

### The serial state

Hosts refuse a catalog with a lower serial than one they have seen. The marketplace does the
same, so a stale or replayed catalog can never replace newer data on the site.

The state lives on the live site. Each deploy publishes `deploy-state/seen.json`, the serials
zreg accepted, and `deploy-state/state.json`, the commit and each source's serial, hash and
expiry. The next run reads them back before `zreg aggregate`. This is chosen over a workflow
cache, because:

- only a deploy can change the live site, and a failed run changes nothing;
- GitHub removes a cache that was not used for 7 days, which would silently reset the check;
- any workflow run on the default branch can write a cache the deploy would then restore,
  which is a known way to inject state;
- there is no separate store to run or back up.

If the state cannot be fetched, the run fails. A missing state is accepted only for the very
first deploy, with the `first-deploy` input, and only while no state is live at all.

### The signal from a registry

The hourly run notices a new catalog within the hour. A registry can make that a few minutes
by signalling after it deploys. This is optional. It needs a token from the registry's side,
so leave it out if an hour is fine.

Two ways, both read nothing from the signal itself:

- **`workflow_dispatch` (recommended).** It needs a fine-grained token, or a GitHub App token,
  for `zaun-registry` only, with **Actions: write**. That lets the holder start, re-run and
  cancel workflows there, but not change code.
- **`repository_dispatch`** (event type `registry-published`). It needs **Contents: write**
  on `zaun-registry`, which also allows pushing code. Use it only with branch rulesets that
  block direct pushes, or not at all.

Keep the token as a secret of the registry's `publish` Environment, so only the default
branch can use it. The step goes after the deploy in the registry's publish workflow:

```yaml
  notify-marketplace:
    name: Tell the marketplace
    needs: publish
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    environment: publish
    permissions: {}
    steps:
      - name: Start the marketplace deploy
        env:
          GH_TOKEN: ${{ secrets.MARKETPLACE_DISPATCH_TOKEN }}
        run: |
          set -euo pipefail
          if [[ -z "$GH_TOKEN" ]]; then
            echo "No MARKETPLACE_DISPATCH_TOKEN; the marketplace follows within the hour."
            exit 0
          fi
          gh api --method POST repos/zaunchat/zaun-registry/actions/workflows/deploy-site.yml/dispatches \
            -f ref=main
```

With `repository_dispatch`, the last command is instead:

```sh
gh api --method POST repos/zaunchat/zaun-registry/dispatches -f event_type=registry-published
```

A failed signal never fails the publish: the catalog is already live, and the hourly run
picks it up.

## Moving to another host

Moving is safe because nothing a client trusts depends on the host:

- the catalog, its history files and every package are signed or pinned by hash;
- clients verify them against keys they already hold;
- a catalog's address is client configuration, not part of what is signed.

A host or mirror can only withhold files or serve old ones. The serial and the expiry limit
that: a client refuses an older catalog, and warns when a catalog has expired.

The path, in order of need:

1. **A custom domain.** Point a domain the project controls at Pages, for both registries and
   the marketplace. Later moves then change only where the domain points, and no client
   changes its settings. Do this before hosts ship with the official addresses built in.
   - For the marketplace, set `REGISTRY_SITE` and `REGISTRY_BASE` for the site build, and
     the `site` field in `site/deploy/registries.json`.
   - For a registry, change `catalog_url` in its `registry.toml`, and the catalog addresses
     in `site/deploy/registries.json`.
2. **A mirror on any static host**, such as Cloudflare Pages or an R2 bucket. Copy the Pages
   output as plain files: `catalog.json`, `catalog.json.sig`, `history/` and `bots/`, and the
   whole marketplace `dist/`. Nothing runs on the server. Release downloads can stay on
   GitHub releases, which have no bandwidth limit; the catalog pins each package by hash, so
   a copy elsewhere is equally safe. A published release keeps its `url`: `zreg build`
   refuses an `--asset-base` that would change it (`E-APPEND-ONLY`).
3. **A full move.** Point the domain at the new host and keep the GitHub Pages copy up for at
   least one catalog lifetime (30 days), so hosts with the old address keep working while
   they update.

None of this needs a change to the formats or to the signing keys.

## Growing past one catalog: sharding

One signed catalog per registry holds about 5,200 bots before the 16 MiB client cap. The
growth path is a sharded catalog, in a later version of the format: a small signed index
lists shard files with their hashes, as the catalog lists history files today. A client
fetches the index and only the shards it needs. The builder's 8 MiB warning is the signal to
start it.

The marketplace grows the same way: split the search index once it passes its budget, and
move pictures to resized variants before the site nears 1 GB.

## Checked only once the repositories are live

- Whether re-enabling a workflow through the API resets the 60-day timer.
- That the expiry watch's failed run reaches someone by email.
- The full deploy's run time on GitHub, and the Pages deployment staying under 10 minutes at
  a few thousand bots.
- That a new catalog reaches the marketplace through the Pages cache. Each fetch adds a
  unique query to avoid stale copies, but zreg fetches catalogs without one. A catalog older
  than the one the site shows makes that run fail; the next run tries again.
- The dispatch tokens and their permissions.
- The `github-pages` Environment restricted to `main`, and Pages set to deploy from Actions.
