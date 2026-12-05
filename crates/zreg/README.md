# zreg

The operator tool for Zaun bot registries. It makes registry keys, scaffolds a registry
repository, checks pull requests and whole trees, and builds, signs and verifies the catalog.
The registry workflows run it in CI. You can run the same commands on your own machine.

Publishers do not need `zreg` to submit a bot. They use `zbot`, which runs the same
whole-tree check except the README rules (see `zreg validate`). To try a pull request exactly as CI checks it, use `zreg validate --pr`
with saved GitHub answers (see below).

> Status: **alpha**. Every command here was run locally. The workflows have not run on GitHub
> yet, and no `zreg` release exists yet. See [Not yet tested on GitHub](#not-yet-tested-on-github).

## Install

Download `zreg-v<version>-<target>.tar.gz` and its `.sha256` file from the
[zaun-registry releases](https://github.com/zaunchat/zaun-registry/releases). Builds exist
for Linux (static, x86_64 and aarch64) and macOS (x86_64 and aarch64). Check the download:

```sh
sha256sum --check zreg-v0.1.0-x86_64-unknown-linux-musl.tar.gz.sha256
tar xzf zreg-v0.1.0-x86_64-unknown-linux-musl.tar.gz
./zreg-v0.1.0-x86_64-unknown-linux-musl/zreg --version
```

On macOS, use `shasum -a 256 --check` instead of `sha256sum --check`.

Or build it from a clone of this repository:

```sh
cargo build --release -p zreg      # target/release/zreg
```

## Run a registry in ten steps

This sets up a registry on GitHub, with its catalog on GitHub Pages. Use your own names for
`acme` (the GitHub owner) and `acme-bots` (the repository).

### 1. Make the registry key

```sh
zreg keygen ~/zaun-keys/acme-bots.key
```

```
registry id: UwqWfJyIVpyozEltqOUzu_-gWEpMhMs6ryv1kNjQBIs
public key:  /home/you/zaun-keys/acme-bots.key.pub
Put the .pub file's `key` value in registry.toml. Back up the secret key: losing it means a new registry id.
In CI, store the whole secret key file in the ZREG_SIGNING_KEY secret.
```

- The secret key file is written with mode 0600. `zreg` never replaces an existing key file.
- Keep it **outside** every Git repository. `zreg` warns when the path is inside a work tree
  and not ignored.
- The **registry id** is your registry's identity. Hosts and the app pin your public key.
- Back the secret key up offline. If you lose it, or it leaks, you need a new key. A new key
  is a new registry id, and every host and app that added your registry must change its
  configuration.
- A registry key only signs catalogs. `zreg` refuses a publisher key, and `zbot` refuses a
  registry key.

### 2. Scaffold the repository

Name the directory after the GitHub repository. `zreg init` uses the directory name in links.

```sh
zreg init acme-bots --profile private --name "Acme Bots" \
  --url https://acme.github.io/acme-bots \
  --key ~/zaun-keys/acme-bots.key.pub --source-owner acme
```

```
Created the private registry Acme Bots in acme-bots.
Next: add publishers and bots, then run `zreg validate`.
```

- `--url` is the https address where `catalog.json` will be served. For GitHub Pages, that is
  `https://<owner>.github.io/<repo>`. `zreg init` adds `/catalog.json` itself.
- `--profile` is `private` for anyone's own registry. `official` and `community` are the Zaun
  project's two registries. A `community` registry also needs `--official-key` (without it,
  `registry.toml` holds a placeholder that `zreg validate` refuses), and refuses every app id
  the official catalog lists.
- `--source-owner` fills in the GitHub owner in `CODEOWNERS`, `SECURITY.md`, the issue
  template links and `homepage`. Without it, those files say `OWNER`, and `zreg validate`
  warns.
- Without `--key`, `registry.toml` holds a placeholder. `zreg validate` refuses it and says
  how to fix it.
- `zreg init` never replaces a file.

It writes:

```
registry.toml                         name, profile, public key, catalog URL, policy
README.md  CONTRIBUTING.md  SECURITY.md
.github/workflows/validate.yml        the required pull request check
.github/workflows/publish.yml         re-host, sign and deploy
.github/CODEOWNERS
.github/PULL_REQUEST_TEMPLATE.md
.github/ISSUE_TEMPLATE/               report a bot, dispute a name, private security reports
.gitignore                            keeps secret keys and a downloaded catalog out of Git
```

There is no Dependabot file. Dependabot cannot pass registry CI: its pull requests change
`.github/`, which only a registry maintainer may change. A maintainer bumps the pinned
workflow commit and zreg release by hand, in their own pull request.

It also makes empty `publishers/`, `bots/`, `advisories/` and `collections/` directories. Git
keeps them only once they hold a file.

Read the generated `CONTRIBUTING.md` and `SECURITY.md`, and change them to say how your
registry works.

### 3. Check it

```sh
cd acme-bots
zreg validate
```

```
Acme Bots: 0 bots, 0 publishers: ok (0 warnings)
```

### 4. Pin zreg in the workflows

`validate.yml` and `publish.yml` call reusable workflows from zaun-registry. Each pins three
values that you take from a zreg release:

- the zaun-registry commit after `@` in `uses:`, the commit the `zreg-v<version>` tag points
  at;
- `zreg-version`;
- `zreg-sha256`, the SHA-256 of `zreg-v<version>-x86_64-unknown-linux-musl.tar.gz`, from its
  `.sha256` file.

Until you set them, the workflows fail with a message saying what to set. Change all three
together when you update zreg, in one pull request of your own.

The workflows download that release and check its SHA-256. They never build zreg from
source. The pull request check may not use a cache, because a cache shared with pull request
runs can be poisoned, and a build without one takes many minutes.

### 5. Create the GitHub repository

Create `acme/acme-bots` on GitHub, then commit and push the scaffold to `main`.

### 6. Teams and labels

- Create a `registry-maintainers` team and a `core` team, or edit `.github/CODEOWNERS` to name
  the people who review. For a user account rather than an organisation, write `@acme`.
- Give triage rights or higher **only** to registry maintainers. CI trusts the gating labels
  only when a maintainer applied them, and it checks this by repository role. Set the
  organisation's base repository permission to none or read: a base permission of write, or
  a custom role built on triage, would make every member a maintainer.
- Create five labels: `maintainer-override`, `key-transition`, `expands-permissions`,
  `new-publisher` and `new-bot`.
- A gating label (`maintainer-override`, `key-transition`) counts only while the maintainer
  who applied it has approved the pull request's current commit, and that maintainer is not
  the pull request's author. So every gating label needs a second person, as the approval
  to merge already does. Approve first, then apply
  the label. An approval alone does not run the check again: re-run it from the Actions tab,
  or apply the label after approving.

### 7. Protect `main`

Add a branch ruleset for `main`:

- require the `zaun-registry/validate` status, from GitHub Actions;
- require one approving review from code owners;
- dismiss stale approvals when new commits are pushed, and require approval of the most
  recent push;
- require branches to be up to date before merging (a merge queue is not supported: the
  check has no `merge_group` trigger, so a queue would wait forever);
- block force pushes and deletions;
- leave the bypass list empty. A registry with a single maintainer cannot merge at all
  then, since nobody else can approve; the Zaun registries let organisation admins bypass
  when merging a pull request until a second maintainer joins, and say so in the threat
  model.

A green check never merges anything by itself. A maintainer reviews every change.

### 8. Pages, releases and the signing key

- **Settings > Pages**: set the source to "GitHub Actions".
- **Settings > General**: turn on immutable releases. The publish workflow copies every
  package into a release of this repository, and the copy must never change.
- **Settings > Environments**: create an environment named `publish`. Allow only the `main`
  branch to deploy to it. Add the secret `ZREG_SIGNING_KEY` with the **whole text** of the
  secret key file.

`ZREG_SIGNING_KEY` must live only in the `publish` environment, never as a repository secret.
Only the job that signs the catalog can read it. `zreg` never prints it. The scaffolded
`publish.yml` passes `secrets: inherit`: without it GitHub gives the called sign job an empty
key, even though that job runs in the `publish` environment.

- **Settings > Actions > Policies**: GitHub blocks `pull_request_target` in public repositories
  by default, and `validate.yml` needs it. Add a policy that allows the `pull_request_target`
  event for the workflow path `.github/workflows/validate.yml` only. Without it every pull
  request's check fails at startup ("GitHub restricts `pull_request_target` on public
  repositories by default"). With the API:

  ```sh
  gh api -X POST repos/acme/acme-bots/actions/policies --input - <<'JSON'
  {"name": "validate.yml may run on pull_request_target", "enforcement": "active",
   "conditions": {"workflow_path": {"include": [".github/workflows/validate.yml"], "exclude": []}},
   "rules": [{"type": "restrict_action_events",
              "parameters": {"allowed_events": ["pull_request_target"]}}]}
  JSON
  ```

### 9. The first publish

Go to **Actions > Publish > Run workflow**, check **first-build**, and run it. This builds the
first catalog. Every later run compares with the live catalog, and refuses to run without it.
`zreg build --first-build` asks `catalog_url` first and refuses when a catalog is already
served there, or when it cannot tell, so first-build cannot skip that comparison later.

Also restrict the `github-pages` environment to deployments from `main`.

Then check the live catalog as a client would:

```sh
zreg verify --key ~/zaun-keys/acme-bots.key.pub https://acme.github.io/acme-bots/catalog.json
```

### 10. Tell people how to add it

Publish the catalog URL and the registry's public key (the `key` value of the `.pub` file).
Hosts and the app need both to add your registry. Show the registry id too, so people can
compare it.

## The workflows

### Validate (`validate.yml`)

It runs on `pull_request_target` for every pull request to `main`: when it is opened,
updated, reopened, labelled or unlabelled.

- It checks out the base branch and the pull request head into separate directories. The
  head is data only: nothing from it is run, installed or cached.
- `zreg validate --pr` checks the change. It reads publishers, maintainers and keys from the
  base branch only. It asks GitHub who the author is, who approved, and who applied each
  label.
- It posts the `zaun-registry/validate` commit status on the head commit. That status is the
  required check.
- A second job posts the review comment from `zreg review`, and sets or removes the
  `expands-permissions`, `new-publisher` and `new-bot` labels. It posts nothing when the
  pull request has moved on to a newer commit.
- It also runs when a pull request is edited, so a pull request whose base changes to `main`
  is checked.

Do not add steps to `validate.yml`. Every step in a `pull_request_target` workflow runs with a
token for your repository.

### Publish (`publish.yml`)

It runs on every push to `main`, once a week, and by hand. One run at a time, never
cancelled halfway. Its jobs run in order, and a failure stops everything after it:

1. **verify**: `zreg validate --previous <live catalog>` of the whole default branch. No
   secrets.
2. **stage**: `zreg stage` fetches and fully verifies every release the live catalog does not
   hold yet. No secrets.
3. **release**: copies each staged package into a GitHub release of this repository, tagged
   `<app_id>@<version>`. It downloads the copy again and checks it before publishing it.
4. **build**: `zreg build` reads every release from those copies and verifies each again.
   No secrets.
5. **sign**: in the `publish` environment. It installs zreg again from its SHA-256 pin,
   fetches nothing else, and runs only `zreg sign` and then `zreg verify` with the public key
   from `registry.toml`. Packages, pictures and proofs are parsed only in the build job,
   which never holds the key.
6. **deploy**: deploys `catalog.json`, its signature, the history files and the bots'
   pictures to GitHub Pages.
7. **keepalive**: on scheduled runs only. It re-enables the workflow, so the weekly schedule
   survives 60 days without commits.

**The weekly run re-signs the catalog.** A catalog expires 30 days after it is signed, by
default. Hosts refuse installs and updates from an expired catalog. If the schedule ever
stops, re-enable the workflow in the Actions tab and run it by hand.

**A broken new release is left out, not fatal.** If a merged release that was never
published cannot be fetched or verified (the publisher deleted or replaced the upload, or
revoked the key), `zreg stage` and `zreg build` leave it out with a warning, and the rest is
still published and re-signed. The run summary lists it under "Releases left out", and every
run tries it again. Fix it or yank it. A release that was already published and fails is
still an error: nothing is signed until a maintainer looks at it.

**A community registry depends on the official catalog.** If the official catalog has
expired, `zreg validate` refuses, and the registry is frozen until the official registry
signs a new one.

### Build a bot (`build-bot.yml`)

This one is for publishers, in their own bot repository. On a version tag it builds the bot,
signs it with `zbot` and the `ZBOT_SIGNING_KEY` secret, attests the build, and attaches the
package to the tag's release. The zaun-bot publishing guide explains it.

## Commands

Every command takes `--format text` (the default) or `--format json`.

**Exit codes:** 0 when everything passed, 1 when a check refused something, 2 for a usage or
file error.

**Findings** print on standard error, one per finding, with a hint saying what to do:

```
error[E-KEY-FILE] registry.toml: registry.toml still holds the placeholder key `zreg init` wrote
  hint: Run `zreg keygen <path outside this repository>`, then set `key` to the `key` value of the .pub file it writes.
```

They are coloured only on a terminal, and never when `NO_COLOR` is set. Control and
direction characters are removed, so text from a pull request cannot fake a log line. The
codes are listed in the registry specification.

### `zreg keygen <out>`

Makes a registry key: `<out>` (mode 0600) and `<out>.pub`. Never replaces a file.

### `zreg init <dir> --profile official|community|private --name <name> --url <url>`

Scaffolds a registry, as above. Options:

| Option | Meaning |
|---|---|
| `--key <pub>` | the `.pub` file from `zreg keygen`; a placeholder without it |
| `--source-owner <owner>` | the GitHub owner of the repository |
| `--official-key <pub or base64url>` | community only: the official registry's key |
| `--official-url <url>` | community only: the official catalog's URL |

### `zreg validate`

Checks a whole tree:

```sh
zreg validate [--repo DIR] [--previous URL_OR_DIR]
```

This is the check the publish workflow runs on `main`, with `--previous` set to the live
catalog. It does not know who made a change, so
it does not check authorship, the package download or that merged rows are unchanged. The
pull request check below does.

Both checks read each bot's `README.md` as the marketplace renders it. Text that is not
UTF-8, or that holds a bidirectional embedding, override or isolate control, is an error
(`E-README`). An `https://` link that breaks the link rules (an IP address, a port, a user
name) is an error (`E-LINK`). Other links, such as `#install`, `docs/setup.md` or `http://`
links, are a warning: the marketplace shows them as plain text. The pull request check reads
only the READMEs the change adds or edits. With `--previous` (the last published catalog,
verified with the key in `registry.toml`), a README that catalog lists unchanged gets
warnings instead of errors: it was checked when it merged, and a stricter `zreg` must not
stop the weekly re-sign. `zbot submit` does not run these README rules yet; they are in the
library as `zaun_registry::validate::readme` for it to call.

A community registry also checks app ids against the official catalog. By default it
fetches `policy.official.catalog_url` from `registry.toml`. To use a file instead:

```sh
zreg validate --official catalog.json --official-key <official key>
```

The signature is read from `catalog.json.sig` next to it. `--official-key` takes a `.pub` file
or the base64url key, and must equal `policy.official.key`.

Checks one pull request, as CI does:

```sh
zreg validate --pr --base base/ --head head/ --event "$GITHUB_EVENT_PATH" \
  [--github api] [--known URL...] [--report-out report.json]
```

- `--base` and `--head` are two checkouts. The base decides who may change what.
- `--event` is the `pull_request_target` event payload.
- `--github api` asks the GitHub API, with the `GITHUB_TOKEN` environment variable. It reads
  the author's account, repository roles, reviews, changed files and label events. Any error
  fails the check.
- `--github <file>` reads the same answers from a JSON file instead, to try a change
  locally. The file has the fields `maintainers` (account ids), `accounts` (`{id, login}`),
  `repos` (`{name, id}`), `approvals` (account ids that approved the head commit), `labels`
  (`{name, actor, applied_at}`) and `changed_files`. For example:

  ```json
  {"maintainers": [9], "accounts": [{"id": 1000001, "login": "alice"}, {"id": 9, "login": "sam"}],
   "repos": [{"name": "alice/ping", "id": 812345678}], "approvals": [9],
   "labels": [{"name": "maintainer-override", "actor": 9, "applied_at": 1796400000}]}
  ```

  `scripts/simulate-pr.sh` in zaun-registry builds complete event payloads and fixtures.
- `--known` adds other signed catalogs whose bot names a new name must not look like. The
  official catalog is always included.
- `--report-out` writes the JSON report that `zreg review` reads.

### `zreg review --report <file>`

Prints the review comment, as Markdown, for a report from `validate --pr`. Every value from
the change is escaped. It prints the labels the change should have on standard error, as
`labels: …`. It works the labels out again from the report, so only `expands-permissions`,
`new-publisher` and `new-bot` can come out.

### `zreg stage --repo DIR [--previous URL_OR_DIR] --out DIR`

Fetches and fully verifies every release row that the previous catalog does not hold. It
writes each package as `<out>/<app_id>-<version>.zbot`, and `<out>/plan.json`, the list of
releases to re-host. Without `--previous`, it stages every row. `--out` must be new or empty.
A community registry also takes `--official` and `--official-key`, as for `zreg validate`.

A release that fails is left out with a warning, and the rest is still staged. With
`--format json`, the `left_out` field lists the tag (`<app_id>@<version>`) of each release
left out; read that, not the message text. It exits 1 only when the default branch itself may not be
published. Never re-host or sign after an exit 1.

### `zreg build --repo DIR --out DIR (--previous URL_OR_DIR | --first-build)`

Builds `catalog.json`, `history/<app_id>.json` for each bot, and the bots' published files,
into a new or empty `--out`.

| Option | Meaning |
|---|---|
| `--previous` | the live catalog: its URL, the URL of its directory, or a local copy |
| `--first-build` | the registry's very first build, with no live catalog |
| `--packages DIR` | read each release from `DIR/<app_id>-<version>.zbot` instead of downloading it |
| `--asset-base URL` | where the registry's copies live, like `https://github.com/<owner>/<repo>/releases/download`; defaults to that when `homepage` is a GitHub repository |
| `--now UNIX` | build as of this time |
| `--official FILE_OR_URL`, `--official-key KEY` | community only: the official catalog and key, as for `zreg validate` |

Without `--previous` or `--first-build`, it refuses (exit 2). With `--first-build`, it asks
the registry's `catalog_url` first and refuses unless nothing is served there. With
`--previous`, it refuses to drop or change a release the live catalog holds, except to yank
it. It compares the digest, size, key, date, channel, source and changelog. It does not
compare the release's `url` today: that follows `--asset-base`, so a build with another
`--asset-base` points published releases at the new place. A release that was never published and fails is left out with a warning, and named in
the JSON `left_out` field as for `zreg stage`. A bot leaves the catalog only when an
advisory delists it.

### `zreg sign [--key PATH] <catalog.json>`

Signs the catalog and writes `<catalog.json>.sig`. The key comes from `--key`, or else from the
`ZREG_SIGNING_KEY` environment variable, which holds the whole key file. Never pass the key
on the command line.

### `zreg verify --key KEY <catalog> [--sig SIG] [--seen FILE] [--histories]`

Verifies a catalog as a client does: the signature with the pinned key, the format, the
lifetime and the clock. An expired catalog is an error.

| Option | Meaning |
|---|---|
| `--key` | the pinned registry key: a `.pub` file or base64url |
| `<catalog>` | a file or an https URL |
| `--sig` | the signature, if it is not next to the catalog |
| `--seen FILE` | keeps the highest serial seen for each registry, and refuses an older catalog |
| `--histories` | also checks every history file next to the catalog |

```
catalog.json: registry UwqWfJyIVpyozEltqOUzu_-gWEpMhMs6ryv1kNjQBIs (Acme Bots), serial 1796381869, issued 1796381869, expires 1798973869, 1 bots: ok
```

### `zreg aggregate --source NAME=CATALOG#KEY [--source …] [--kind NAME=KIND …] --out DIR`

Builds the marketplace's data from one or more registries. The site reads only this output,
so it shows nothing that was not verified.

For each source, zreg checks:

1. the catalog signature under the pinned key, and everything `zreg verify` checks;
2. that the catalog has not expired;
3. every history file of a shown bot, against the hash in the catalog;
4. every listing file (README, icon, screenshots, previews), against the size and SHA3-256 in
   the catalog, before it is copied. Pictures must also be real PNG or WebP files, and
   previews must be valid preview scripts.

If any source fails, nothing is written and the exit code is 1. `--out` is replaced only when
zreg aggregate wrote it (it has our `manifest.json`), or when it is new or empty.

| Option | Meaning |
|---|---|
| `--source NAME=CATALOG#KEY` | `NAME` is your short name for it (`a-z`, `0-9`, `-`). `CATALOG` is `catalog.json`, a file or an https URL; its `.sig`, `history/` and `bots/` are next to it. `KEY` is the pinned registry key, a `.pub` file or base64url. |
| `--kind NAME=official\|community\|third_party` | what you say the source is. Without it, a source is third party. |
| `--out DIR` | where to write |
| `--seen FILE` | keeps the highest serial seen for each registry, and refuses an older catalog |
| `--allow-expired` | development only: show an expired catalog, with a warning |
| `--now UNIX` | the time to check against (default: now) |

**Official, Community and third party.** A source is Official only when you labelled it
`official` and its catalog says `profile = "official"`. Community works the same way.
Anything else is third party, shown as "From key ⟨first 8 characters⟩ · “⟨registry name⟩”".
A catalog whose profile does not match its label is shown as third party, with a warning.
Only one source can be labelled official, and one community. Two sources cannot share a key.

**One page per app id.** When several registries list the same app id, the site shows one:
official first, then community, then the others in `--source` order. The rest are dropped
with a warning. A bot with no installable release is left out too.

Publisher handles and collection slugs are unique only inside one registry. On the site, a
later registry's clashing name gets `-<NAME>` added. Advisories and revoked keys apply only to
the bots of the registry that published them.

```
zreg aggregate \
  --source official=https://zaunchat.github.io/official-bots/catalog.json#official.key.pub \
  --source community=https://zaunchat.github.io/community-bots/catalog.json#community.key.pub \
  --kind official=official --kind community=community \
  --out site/src/data/generated
```

**Output.** All JSON, two-space indented, keys in a fixed order. Objects zreg writes are
camelCase. Objects copied from a catalog (listing, release, manifest, delta, advisory,
publisher file, preview) keep their snake_case form. `site/src/lib/types.ts` has a type for
every file.

| File | Holds |
|---|---|
| `manifest.json` | `spec` (1), `generatedBy`, `generatedAt`, each source's `registryId`, `serial` and catalog `sha3`, and the warnings |
| `registries.json` | one row per source: `source`, `name`, `id`, `origin`, `label`, `profile`, `catalogUrl`, `key` (the pinned registry public key, base64url), `homepage`, `serial`, `issuedAt`, `expires`, `expired`, `bots` (how many are shown), `revokedKeys` |
| `bots.json` | one row per shown bot, ordered by app id: name, summary, description, publisher, origin and registry, shown version, channel and date, icon, commands, reach (internet hosts, reads all messages), categories, tags, licence, permission names, capability flags, local network, storage, events, memory and CPU, package size, world, latest version per channel, `firstReleased` (the earliest release date the registry lists, yanked ones included), trust signals and covering advisories |
| `bots/<app_id>.json` | `summary` (the same row), `listing`, `publisher`, `files` (each with its `media` path), `readme`, `previews`, `releases` (every release with its delta, permission names, capability flags, `revoked` and covering advisory ids, highest first) and `advisories` |
| `publishers.json` | one row per publisher with a shown bot: `slug`, `handle`, `name`, `registry`, the publisher file and its verified namespaces, and its bots |
| `categories.json` | each category with a bot, in the specification's order, with its bots |
| `collections.json` | each collection with a shown bot: `slug`, `registry`, `title`, `description`, `bots` |
| `advisories.json` | every advisory with its `registry` and the shown bots it lists |
| `media/<registry id>/<app_id>/<path>` | the verified files |

The trust signals of a row are separate fields: `signature` (publisher and key, and
`keyChanged`), `github` (maintainers' last-known logins), `namespace` (or `null`),
`provenance` (or `null`) and `source` (repository and commit). `origin` gives the Official or
Community mark. Integrity is not there, because only the host can check the file it downloads.
No field adds the signals up.

## Day-to-day maintenance

- **Review** a pull request by reading the review comment and following its compare link.
  Approve only after the last push. To apply a gating label, approve first.
- **Bump the pinned zreg** in `validate.yml` and `publish.yml` yourself, in your own pull
  request: the commit, `zreg-version` and `zreg-sha256` together. There is no Dependabot
  file, because Dependabot cannot change `.github/` in a registry.
- **Yank** a release by setting `yanked = "<reason>"` on its row. Nothing else in a merged
  row may change.
- **Publish an advisory** in `advisories/ZBA-<year>-<number>.toml`. It can mark versions as
  affected, delist a whole bot with `delisted = true`, and revoke keys with `revoked_keys`.
- **Never delete a published bot's directory.** The publish workflow refuses to continue.
  Delist it with an advisory.

[`spec/governance.md`](../../spec/governance.md) is the Zaun project's policy for these
decisions. Your own registry can follow it or write its own.

## Private registries

A `private` registry works like the Zaun project's registries, with your own key and rules.
It never shows the Official or Community mark: hosts and the app show it by its name and key
fingerprint, and only after someone adds its catalog URL and public key.

- It may be hosted anywhere that serves files over https. The catalog URL must use a DNS
  name with at least one dot, never an IP address.
- Clients refuse private and loopback addresses by default. A host's `private = true` lets
  the catalog come from a private address. Packages may too, when every host in
  `artifact_hosts` is the catalog's host; the host then follows no redirect for a package.
  Hosts can also read a copy on disk with `mirror_dir`.
- It cannot use the `chat.zaun` and `org.zaun` namespaces.

[Running your own registry](../../spec/private-registries.md) walks through every step, from
the key to adding the registry to a host and to the app. The file formats and the client
rules are in [`spec/registry-spec.md`](../../spec/registry-spec.md).

## Not yet tested on GitHub

Everything above was run locally, with saved GitHub answers in place of the API. These parts
need a real repository to confirm:

- the commit status posted from `pull_request_target` and how it attaches to the pull
  request;
- reading repository roles, reviews and label events with the workflow token;
- environment secrets restricted to `main`, and immutable releases;
- the release, Pages and keepalive steps of the publish workflow;
- `zreg validate --pr --github api` against the real API.
- the `immutable` field on a published release, which the publish workflow requires.

The full list is in [`spec/threat-model.md`](../../spec/threat-model.md), under "Unverified
until pushed".
