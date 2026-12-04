<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Known limitations

Status: draft. Part of the [registry specification](registry-spec.md).

This page lists what the bot registry does not do yet, what it will not do, and what has not
been checked. Each item says what it means for you and what to do about it. Nothing here is
hidden elsewhere: the same limits appear where they apply in the specification.

## Keys

- **A new publisher key means a reinstall.** A host pins the key that signed a bot's first
  install, and refuses an update signed by any other key. A registry can list a release made
  with a new key (a "key transition"), but every host treats it as a new install. A signed
  object linking an old key to a new one is proposed, not built. Back up your publisher key.
- **A new registry key means new configuration everywhere.** The registry id is the key's id,
  so hosts and apps must be given the new key. zreg has no command for the change. Bots
  installed under the old key stop getting updates from the registry until they are installed
  again. [Running your own registry](private-registries.md#rotating-the-registry-key) shows
  the steps that work today.
- **A leaked registry key stays usable for a while.** It can sign catalogs that hosts accept
  until their operators change the key, and the app accepts them until the person changes it.
  Installed bots are safe, because updates still need each bot's pinned publisher key. New
  installs from that registry are not.
- **The official and community keys do not exist yet.** Hosts and the app hold placeholders,
  skip both built-in registries with a note, and show no Official or Community mark outside
  tests. Making the keys is the project owner's decision.

## Installed bots

- **No rollback command.** The host keeps the previous version's package, but no command
  switches a bot back to it yet. The registry keeps every version. Today you remove the bot
  and install the older version by name (`bot install … APP_ID@VERSION`), which deletes its
  storage, and its owner reviews its grants again.
- **Nothing updates by itself, by design.** Update checks and automatic updates are off by
  default. An update that asks for more always waits for the owner. A registry cannot stop or
  remove an installed bot; advisories, yanks and revoked keys are shown, and the operator
  decides.

## What the registry checks, and what it does not

- **Commands and previews come from the publisher.** The listing declares a bot's commands,
  and its preview is a script the publisher wrote. Registry checks never run the bot. The
  marketplace labels every preview as scripted, not the running bot.
- **Build provenance is not checked yet.** The catalog has a field for a verified build
  attestation, but the build never fills it, so no client shows the "Build provenance"
  signal. A release's source commit is the publisher's claim.
- **Reproducible builds are reserved.** Version 1 defines no way to check one, and clients
  must not show it.
- **Review is not an audit.** A maintainer reads the change, its permission changes and its
  source link. Reviews miss things. Read a bot's permissions before you grant them.

## Publishing

- **TypeScript bots cannot be published yet.** `@zaun/bot` is not on npm, so a new TypeScript
  project cannot install its SDK. Rust bots work.
- **`zbot submit` does not check READMEs.** `zreg validate` and the pull request check refuse a
  README that is not UTF-8, holds a hidden text-direction character, or links to an IP
  address, a port or a user name. `zbot submit` does not check these yet. Run
  `zreg validate` before you open a pull request.
- **zreg has no release yet.** The registry workflows run a released zreg pinned by commit and
  SHA-256, and those pins are placeholders. Until the first release, no registry can publish
  through GitHub Actions; local builds with `zreg build` and `zreg sign` work.
- **The signing step trusts the build step.** In the publish workflow, the job that holds the
  registry key signs the catalog that the build job produced. It runs no checks of its own
  beyond verifying its signature, so the build job and the artifact between them must be
  trusted.
- **Every publish downloads every package again.** The build re-reads each published release
  from the registry's own copies and verifies it, on every push and every weekly re-sign. The
  time grows with the number of releases.
- **A first build needs the network.** `zreg build --first-build` asks the registry's
  `catalog_url` and goes ahead only on "not found". It cannot run on a machine without network
  access.
- **The project's registries depend on GitHub.** Pull requests, checks, Actions, releases
  that hold the packages, and Pages that serve the catalog are all GitHub. By default a
  release must link to a GitHub release download. The formats do not depend on GitHub: the
  catalog and every package are signed, so any copy on any host is as good as the original,
  and catalog URLs are configuration. A private registry can serve packages from other hosts
  (`policy.artifact_hosts`).

## Marketplace and app

- **Pictures are served at their uploaded size.** Smaller versions (64, 128 and 160 pixels)
  are not made yet.
- **Not tested with real assistive technology or every browser.** Automated accessibility
  checks (axe) and keyboard checks ran in Chromium only. Real screen readers, Firefox and Safari have
  not been tried.
- **Downloads from the browser may be blocked.** Whether GitHub release downloads allow
  cross-origin requests (CORS) is unverified. When a download is blocked, the app asks you to
  choose the file and checks it against the catalog's SHA3-256.
- **Marks have not been seen on real pages.** The "From key … · “name”" mark of a bot from
  another registry was checked in tests and demo data only.
- **The app's install flow is untested with a real registry.** Only demo registries with
  development keys were used, and the steps after choosing a community have not run in a real
  browser.
- **Changing a registry in the app means removing and adding it.** Settings can add, remove
  and reset a registry, not edit it.

## Hosts

- **The end-to-end test reads the registry from disk.** It uses `mirror_dir`. Fetching over
  the network (https only, the host and redirect lists, private addresses, the proxy) is
  covered by unit tests only. The daily update check runs once in the test, not on its
  schedule. The test runs the host's library on an in-memory relay; the real `zaun-host run`
  start-up with registries has not run end to end.
- **Some host refusals have no error code.** Errors from the registry library start with a
  code such as `E-CATALOG-SERIAL`. Messages the host writes itself, such as "did not come from
  a configured registry", do not.
- **`install_policy` does not cover external bots.** A bot registered over the protocol has
  no package, so nothing in it can be listed or signed.

## A stricter zreg can stop a registry

The publish workflow runs whole-tree `zreg validate` before every publish, including the
weekly re-sign. README findings no longer stop it: the run passes the live catalog with
`--previous`, and a README that catalog lists unchanged gets warnings instead of errors.
Other whole-tree rules have no such allowance. If a newer zreg adds one that an old, already
merged file breaks, publishing stops until the file is fixed. The catalog then expires about
30 days later, and hosts refuse new installs from it. Run the new zreg on a registry, with
`--previous` and the live catalog, before raising its pinned version.

## The app's install page is only partly tried

The app's install page was tried in a browser up to choosing a community. Downloading the
package, the grant review and the install with a source were never run in a browser, because
that needs a community you own on a live host. The host side of that path is covered by
tests.

## Not verifiable before the repositories are on GitHub

Some protections rely on GitHub behaviour that cannot be tried locally: rulesets and required
reviews, how check results attach to pull requests, immutable releases, secrets limited to one
environment, build attestations, CORS on release downloads, and keeping the weekly re-sign
schedule alive. The [threat model](threat-model.md#9-unverified-until-pushed) lists each one.
They stay unverified until they have been checked on real repositories.

The Zaun repositories also build against each other locally for now. Their `Cargo.toml` files
point at local checkouts, their `Cargo.lock` files were resolved from local commits, and the
web app uses a locally built client package. Builds on CI fail until the branches are
published and these are put back.
