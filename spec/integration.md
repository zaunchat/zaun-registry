<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Zaun integration

Version 1. Status: draft. Part of the [registry specification](registry-spec.md).

This document says how the Zaun host, the client library and the web app use bot
registries. It covers host configuration, the host CLI, how the host resolves and verifies a
bot, how a bot's source reaches its card, the app's install link and storage. Every change
here is additive. Old apps and old hosts keep working, new fields are optional, and a peer
that does not know a field ignores it.

Three rules hold everywhere:

- **Nothing updates by itself.** Update checks are off by default. Automatic updates are off
  by default. An update that asks for more always waits for the owner.
- **A registry cannot stop a bot.** Advisories, yanks and revoked keys are shown to the
  operator and the owner. They block new installs and updates. They never disable or
  remove an installed bot.
- **Marks come from keys.** Official and Community come only from the key that verified a
  catalog, compared with a key built into the host or app. A name, a profile, a link or any
  other field never sets them.

## Contents

1. [Protocol fields](#1-protocol-fields)
2. [Host configuration](#2-host-configuration)
3. [Host CLI](#3-host-cli)
4. [How the host resolves and verifies](#4-how-the-host-resolves-and-verifies)
5. [Bot source and badges](#5-bot-source-and-badges)
6. [The app's install link](#6-the-apps-install-link)
7. [Engine storage](#7-engine-storage)
8. [Compatibility, per repository](#8-compatibility-per-repository), and
   [of hosts and bot worlds](#compatibility-of-hosts-and-bot-worlds)
9. [Known limits](#9-known-limits)

## 1. Protocol fields

These live in `zaun-community-protocol`. All are optional and left out when absent.

### Bot card: `source`

```json
{
  "bot_id": "…", "app_id": "io.github.alice.ping", "version": "1.2.0", "…": "…",
  "source": {
    "kind": "community",
    "registry_id": "hDAKDt8EIOoPG9YDjrpfx5iQXcaHMo1zRSQXzd9fU_Q",
    "registry_name": "community"
  }
}
```

| Field | Type | Rule |
|---|---|---|
| `source` | object, optional | absent from hosts that do not record it, and for bots installed before they did |
| `source.kind` | `official`, `community`, `third_party` or `direct` | set by the host only ([section 5](#5-bot-source-and-badges)); an unknown value reads as `direct` |
| `source.registry_id` | key id, optional | the registry key's id, 43 base64url characters; present unless `direct` |
| `source.registry_name` | text, 1–64, optional | the operator's name for the registry in the host's configuration; a label, never trust; present unless `direct` |

A `direct` source is `{"kind": "direct"}`. A client treats an absent `source` as `direct`.

Rust: `command::object::{BotSource, SourceKind}`, `BotCard::source: Option<BotSource>`.

### `bot.install` and `bot.update`: `source`

```json
{
  "package": "Kc9vQ1uN2mR8sT0pW4yZ6A",
  "grants": { "permissions": "65536" },
  "source": {
    "catalog": "Ab9vQ1uN2mR8sT0pW4yZ6A",
    "signature": "AcAST0KdoszJEcUoTW92Xsv0CrUr_9DcHxZAk8Oe…",
    "history": "Hs9vQ1uN2mR8sT0pW4yZ6A"
  }
}
```

`bot.update` takes the same `source` next to `bot_id` and `package`.

| Field | Type | Rule |
|---|---|---|
| `source.catalog` | attachment id | a stored attachment the owner uploaded, holding the exact bytes of `catalog.json`; at most 16 MiB |
| `source.signature` | string | the content of `catalog.json.sig`; at most 4,608 bytes |
| `source.history` | attachment id, optional | a stored attachment holding `history/<app_id>.json`; at most 16 MiB; only for a version that is not one of the catalog's `latest` releases |

The package, catalog and history attachments must all differ. The host consumes the catalog
and history attachments with the package, whether or not they verify.

They are ordinary uploads: the app uploads each with `attachment.upload` into a channel, as it
does the package. They count toward the community's storage cap until the command consumes
them. A stored upload that no command or message takes is removed at its deadline. The app
uploads the catalog (and the history file) before the package. When the host refuses the
catalog, for example because its `[attachments]` size limit is below the catalog's size, the
app stops and says why: nothing is installed and no package is left behind. The operator can
still install the bot with the host's CLI.

**Why attachments and not inline bytes.** A command envelope is at most 64 KiB. A catalog
with a few dozen bots is larger than that, and inline bytes would also grow by a third in
base64. The catalog therefore travels like the package: the app uploads it as a stored
attachment and names it. The signature is about 4.5 KB, so it stays inline. The 16 MiB cap is
the catalog cap clients already apply; the host's own attachment limit also applies.

**No other fields are needed.** The host finds the release by the package's `SHA3-256`,
which it computes itself.

Rust: `command::bot::InstallSource { catalog, signature, history }`, the field
`source: Option<InstallSource>` on `Install` and `Update`, and the limits
`REGISTRY_NAME`, `BOT_SOURCE_CATALOG_MAX`, `BOT_SOURCE_HISTORY_MAX` and
`BOT_SOURCE_SIGNATURE_MAX`. `Update` is no longer `Copy`.

## 2. Host configuration

```toml
[bots]
install_policy = "any"          # "any" | "registries" | "publishers"
trusted_publishers = []         # publisher key ids, for install_policy = "publishers"
allow_update_checks = false     # fetch registry catalogs to look for updates
auto_update = "off"             # "off" | "within-grants"
default_registries = true       # use the built-in official and community registries

[[bots.registry]]
name = "acme"                                    # 1-64, [a-z0-9-], unique
url = "https://bots.acme.example/catalog.json"   # the registry's catalog_url
key = "AZ3j6OPiClVPE5JW…"                        # the registry public key, base64url
# mirror_dir = "/srv/zaun/acme-registry"         # read the registry from disk instead
# private = false                                 # allow private network addresses
```

### Registries

- `name` is how the CLI and logs refer to the registry. `official` and `community` are
  reserved for the built-in registries. A configured entry with either name is a
  configuration error.
- `url` is the catalog URL. It must be `https`.
- `key` is the registry's public key, as in its `.pub` file. At start the host prints each
  registry's name and key id. The key id is the registry id.
- Two entries with the same key, or the same name, are a configuration error.
- `mirror_dir` makes the host read the registry from a local directory instead of the
  network: `catalog.json`, `catalog.json.sig` and `history/<app_id>.json`, laid out as
  published, and packages as `packages/<app_id>-<version>.zbot`. Those are the file names
  `zreg build --packages` reads, so a registry's package directory can be copied or linked
  there. This serves air-gapped hosts and local test registries. Verification is the same: the signature and the digests carry trust, never
  the location. `url` is still required; it identifies the registry and matches
  `update_url`.
- `private = true` lets fetches for this registry reach private and loopback addresses. It
  is off by default. It covers the catalog host. A package reaches private addresses only
  when every host in the catalog's `artifact_hosts` is the catalog host. Then no redirect is
  followed, because a registry never lists its catalog host as a redirect host. A package
  host elsewhere must be public. So a registry cannot aim the host at another internal
  machine. A registry on an internal network can also use `mirror_dir`.
- **Through a proxy.** With `[bots] http_proxy`, the host looks up no name itself: the proxy
  resolves and connects (`socks5h://` and `http://` both send the name). The library's
  fetcher does this on its own (`HttpFetch::with_proxy`); the host adds nothing. A local
  lookup would leak the registry's name to the local resolver. The private-address check
  needs a direct connection, so through a proxy only the host and redirect lists limit a
  fetch, and `private` changes nothing.

**Built-in registries.** The host has two built-in registries, `official` and `community`,
with pinned keys compiled in, each checked against its key id. A build without a key for a
built-in registry skips it and logs one line saying so, for example
`registry "official" skipped: no registry key is built into this release`. The CLI prints the
same note when a command would have used it. A host never ships or accepts a made-up key.
`default_registries = false` turns the built-in registries off.

**A built-in registry from a mirror.** An air-gapped host can read the official or
community registry from disk: set `default_registries = false` and add a `[[bots.registry]]`
entry with that registry's catalog URL and key, a `mirror_dir`, and any name other than
`official` or `community`. The mark still comes from the key, so its bots show Official or
Community once the built-in key is real. With `default_registries = true`, an entry whose key
is a built-in registry's is skipped with a note, and the built-in entry is used.

### Install policy

`install_policy` applies to every install and update, from the CLI and over the protocol.

| Value | Allows |
|---|---|
| `any` (default) | any package that passes the host's checks, as today |
| `registries` | only a package listed in a verified, unexpired catalog of a configured registry: resolved by the CLI, or sent by an app with a `source` that verifies. A file, a bare URL, or a `source` that does not verify is refused |
| `publishers` | only a package signed by a key in `trusted_publishers` |

Over the protocol a refusal is `FORBIDDEN` with no `reason` and a message saying which policy
refused it. No new error reason is added, so older apps can read the error.

The policy is checked again when the owner approves an update waiting in `pending_approval`,
since it may have changed while the update waited. It does not cover `bot.register`: an
external bot has no package, so nothing in it can be listed or signed.

### Update checks

`allow_update_checks` already exists and stays off by default. It controls only this
background fetch: `bot search`, `bot update --check` and `bot registry list` fetch catalogs
when the operator runs them, whatever it says. When on, the host fetches the catalog of each
configured registry once a day, at a random minute. It fetches only whole
catalogs, never per-bot files, and sends no identifying headers. It uses `http_proxy` when
set. It verifies each catalog ([section 4](#4-how-the-host-resolves-and-verifies)) and reports,
per installed bot:

- a newer release from the registry the bot came from, with the permission delta;
- every advisory that covers the installed version and is not withdrawn;
- a yank of the installed version, when the installed version is still one of the catalog's
  `latest` releases;
- a revoked key that signed the installed version.

The daily check reads catalogs only. `bot update --check` also reads the history file of each
bot, so it reports a yank of any installed version. Reports go to the log (daily) or the
command's output (`--check`). They change nothing.

The permission delta in a report comes from the catalog's copy of the release manifest. The
registry signs it; the host has not downloaded the package yet. When an update is applied,
the host requires the package's own manifest to equal the catalog's (step 8 of
[section 4](#4-how-the-host-resolves-and-verifies)), and decides on grants from the package's
manifest.

A bot's `update_url` counts only when it equals the `url` of a configured registry. The host
then looks up the bot's `app_id` in that registry. Any other `update_url` is shown to the
operator and never fetched.

### Automatic updates

`auto_update = "off"` is the default. `"within-grants"` needs `allow_update_checks = true`;
without it the configuration is refused. With it, after a check, the host applies an update
only when all of these hold:

- the release comes from the registry the bot was installed from;
- the catalog is unexpired, and no advisory covers the new version;
- the release is not yanked, and its key is not revoked;
- the release is signed by the bot's pinned publisher key, without `key_changed`;
- its version is strictly higher than the installed one;
- its manifest asks for nothing beyond the bot's current grants (`Grants::within`).

When the new manifest asks for more, the host does not apply it. It sends the update as an
owner would, so it waits: the bot's state becomes `pending_approval` with `requested`, and an
update already waiting is not sent again. Only the owner can grant more.

**A waiting update never stops the bot.** In `pending_approval` the bot keeps serving its
current version: its commands stay listed, interactions and the events it asked for reach
it, and it keeps taking DMs. The same holds for an update sent from the app or the CLI.

The round applies only the release it checked. It reads the catalog again to apply, and stops
when that catalog now offers another release, or an advisory now covers it; the next round
looks again.

## 3. Host CLI

```
zaun-host bot search [--registry NAME] [QUERY]
zaun-host bot install --community ID [--registry NAME] [--prerelease] [--grant-all | --grant CAP,...] [--yes] APP_ID[@VERSION]
zaun-host bot install --community ID [--sha3 HEX] [--grant-all | --grant CAP,...] [--yes] FILE|https-URL
zaun-host bot update  --community ID (BOT [FILE|https-URL] | --all) [--check] [--sha3 HEX]
zaun-host bot registry list
zaun-host bot registry reset NAME|KEY_ID [--yes]
```

Errors from the registry library start with their code, for example
`E-CATALOG-SERIAL: serial 7 after serial 9 was accepted (…)`.

- **`bot search`** lists bots from the verified catalogs of the configured registries (or one
  of them): app id, name, latest version, registry name, mark, and advisories. `QUERY`
  matches app id, name and summary. An expired catalog is still listed, with a warning.
- **`bot install APP_ID[@VERSION]`** resolves through a registry
  ([section 4](#4-how-the-host-resolves-and-verifies)). Without `--registry`, the host uses
  the only registry that lists the app id. When more than one lists it, the command stops
  and names them; the operator picks one with `--registry`. Without a version the host takes
  `latest.stable`; `--prerelease` takes `latest.prerelease`. A yanked version is installed
  only when named and confirmed.
- **The argument decides the kind of install.** `https://…` is a URL. An argument with a `/`
  or ending in `.zbot` is a file. Anything else is an app id. A file named without `.zbot`
  and without a directory needs `./` in front.
- **`bot install https://… --sha3 HEX`** downloads the package and refuses it unless its
  `SHA3-256` equals `HEX`. `--sha3` also works with a file. Without `--sha3` the host prints
  the digest it computed. Its source is `direct`.
- **`bot update --check`** reports what an update check would ([section 2](#update-checks)),
  for one bot or all, and changes nothing. A rolled-back catalog is a warning here, not an
  error: the command exits 0, names the rollback in its notes, and offers nothing from that
  catalog. `bot search` behaves the same. Only an install or update fails on it. Without
  `--check`, `bot update` applies the update under the normal rules; `--sha3` checks a file
  or URL as for `bot install`. With no file given, it resolves through the registry the bot
  was installed from, or through its `update_url` when that names a configured registry.
- **`bot registry list`** shows each registry: name, key id, mark, URL or mirror, the stored
  serial, and whether its catalog has expired.
- **`bot registry reset NAME|KEY_ID`** forgets the stored serial for that registry's id,
  after the operator confirms (`--yes` skips the question). A key id also works for a
  registry no longer configured, whose serial stays stored. It is the only way a host
  forgets a serial, for example to drop the old key's serial after a registry moves to a new
  key (the new key starts with none, so it needs no reset), or after a lagging
  `mirror_dir` is refused as a rollback ([section 5](#installs-from-the-app)).

## 4. How the host resolves and verifies

The host calls the `zaun-registry` library for every step. It never reimplements them.
Each step stops at the first failure with an actionable message.

1. **Registry.** Pick the registry as in [section 3](#3-host-cli). Its pinned key gives the
   registry id.
2. **Catalog.** Fetch `catalog.json` and `catalog.json.sig` from `url`, or read them from
   `mirror_dir`. Fetches follow the registry's download rules (`fetch::FetchPolicy`,
   `HttpFetch`), through `http_proxy` when set ([section 2](#registries)).
3. **Verify and record.** `signing::verify_catalog_and_record` with the pinned key, the
   host's clock and its seen store (`signing::FileSeenStore`, in the host's data
   directory). This checks the signature over the exact bytes, the format, the registry id,
   the lifetime and the clock, and refuses a lower serial, or the same serial with other
   bytes (rollback).
4. **Expiry.** `VerifiedCatalog::installable`. An expired catalog refuses installs and
   updates. Its advisories, yanks and revoked keys are still shown, with a warning.
5. **Release.** Take `latest.stable`, `latest.prerelease`, or the named version. For a
   version not in `latest`, fetch `history/<app_id>.json` and check it with
   `signing::verify_history`, which checks its hash against the catalog.
6. **Refusals.** Refuse a release whose key is in the catalog's `revoked_keys`, whose world
   the host cannot run, or whose manifest has members the host does not know. Refuse a yanked
   release unless it was named and confirmed. Show every advisory that covers it.
7. **Package digest.** Download the release `url` (or read it from `mirror_dir`), reading at
   most `size` bytes. Its size and `SHA3-256` must equal the release's.
8. **Package verification.** Run the host's existing full package verification. Unsigned
   packages are refused here, whatever `allow_unsigned` says. The header's app id, version,
   header hash, manifest hash and signing key id must equal the release's, and the package's
   manifest JSON must equal the release's `manifest`, so the catalog cannot describe the
   package's permissions differently.
9. **Install or update rules.** An update needs the bot's pinned publisher key and a strictly
   higher version. A release with `key_changed` is never an update; it needs a new install.
   The host compares the installed grants with the new manifest's request. When the request
   is within the grants, the new version replaces the running one. Otherwise the bot stays on
   its version in `pending_approval`. The catalog's `delta` is shown, never used to decide.
10. **Source.** Record the bot's source ([section 5](#5-bot-source-and-badges)).

## 5. Bot source and badges

### Kind

The host decides `source.kind` from the key that verified the catalog:

| Kind | When |
|---|---|
| `official` | the key equals the host's built-in official registry key |
| `community` | the key equals the host's built-in community registry key |
| `third_party` | any other configured registry key |
| `direct` | no verified catalog lists the package: a file, a bare URL, or a source that did not verify |

The registry name, the catalog's `registry.profile` and `registry.name` never set the kind.

**Tests.** Unit tests pass the built-in keys to the host's verifier directly, using keys
generated in the test or the dev keys in `target/demo/keys/`. A built binary uses its
compiled-in keys only, with one exception for end-to-end tests: the cargo feature
`test-registry-keys` of `zaun-host`, off by default and never on in release builds. With it,
the variable `ZAUN_HOST_TEST_REGISTRY_KEYS=<official .pub path>,<community .pub path>`
replaces the built-in keys, and the host logs a warning at start. Without the feature, the
end-to-end tests configure the demo registries as `[[bots.registry]]` entries named, for
example, `demo-official` and `demo-community`, and expect the `third_party` kind.

### Installs from the CLI

The host records the registry it resolved through (step 10 above). A file or a URL install
records `direct`.

### Installs from the app

The host never fetches anything for an app install. The app sends what it verified:

1. The app fetches the catalog from a registry it pins and verifies it with its own pinned
   key. It picks the release, downloads the package and checks its `SHA3-256`.
2. It uploads the exact `catalog.json` bytes, the history file for a version not in
   `latest`, and then the package, as stored attachments. When the host refuses the catalog,
   the app stops ([section 1](#botinstall-and-botupdate-source)).
3. It sends `bot.install` (or `bot.update`) with `package` and
   `source = {catalog, signature, history?}`.

The host then:

1. reads the attachments. A missing attachment, or one another member uploaded, is refused
   as for the package. One over 16 MiB is refused as too large;
2. runs its normal package checks. The source never makes a package installable that fails
   them;
3. picks the configured registry whose key id equals the catalog's `registry.id`. That field
   only selects the key; nothing is trusted before the signature verifies. No such registry
   means `direct`;
4. verifies the catalog with that key, as in step 3 of
   [section 4](#4-how-the-host-resolves-and-verifies). The catalog is authentic, so its
   serial is recorded in the seen store like any other;
5. finds the release whose `sha3` equals the package's: in `latest`, or in the history
   after `signing::verify_history`. The release's header hash, manifest hash, key, app id and
   version must equal the package's;
6. sets the kind as above, with `registry_id` and the operator's `registry_name`.

Any failure in steps 3 to 5 gives `direct`. The install still goes ahead, unless
`install_policy = "registries"` refuses it. These cases give `direct`:

- an unknown registry, a bad signature, a malformed catalog;
- a serial lower than the host's stored one, or the same serial with other bytes;
- an expired catalog;
- a package whose `SHA3-256` is not listed;
- a release whose key is in the catalog's `revoked_keys`.

A yanked release that is listed keeps its source, and the host shows the yank.

**One seen store for the host.** An app-sent catalog is authentic, so its serial moves the
host's stored serial forward, as a catalog the CLI read would. Any community owner can do
this by installing from a newer catalog. A `mirror_dir` that lags behind is then refused as a
rollback until the mirror is refreshed, or the operator runs `bot registry reset`.

The response's bot card carries the source. An app that sent a source and gets back
`direct` tells the person that the host could not confirm where the bot came from. The host
may not pin that registry.

### Updates

The source describes the running version. An update sets the source again from the update's
own `source`, or from the CLI's resolution. An update without either sets `direct`. While an
update waits in `pending_approval`, its source waits with it and applies when it runs.

### How an app shows the mark

`source.kind` is a field the host sends, so the app checks it against its own pins:

- **Official** or **Community** only when `kind` says so and `registry_id` equals the key id
  the app itself pins for that registry;
- otherwise, for `official`, `community` or `third_party` with a `registry_id`: "From key
  ⟨first 8 characters of registry_id⟩ · “⟨registry_name⟩”". The key comes first and the
  name is quoted: the name is the host operator's choice, so a name such as `zaun-official`
  must not read as a mark;
- no mark for `direct`, an absent `source`, or a `kind` the app does not know (it reads as
  `direct`, as in the protocol).

The rest of [trust-signals.md](trust-signals.md) applies.

## 6. The app's install link

The marketplace links to the app with:

```
<app origin>/install-bot?registry=<registry id>&app_id=<app_id>&version=<version>
```

The rules of [section 19 of the registry specification](registry-spec.md#19-install-links)
apply. Every parameter is an untrusted hint. In short:

- the app only uses registries it pins: official and community built in, with their keys, and
  registries the person added with a catalog URL and
  key after seeing the key fingerprint. An unknown `registry` causes no fetch;
- it fetches and verifies that registry's catalog, and refuses to install from an expired
  one;
- it takes the package URL, `SHA3-256`, size and requested permissions from the verified
  catalog, never from the link;
- the person picks a community they own. The app downloads the package. If the download is
  blocked (for example by CORS), it offers a file chooser and checks the chosen file against
  the same `SHA3-256`;
- it shows the owner's normal grant review, from the package's own manifest;
- it uploads the catalog (and history when needed), then the package, and calls
  `installBot` with `source` ([section 5](#installs-from-the-app)).

Two details of the app:

- **`community=<community id>`** is an optional extra hint. The app's own "Check for update"
  button adds it so the community is preselected. It only preselects a community the person
  owns; anything else is ignored.
- **Plain http to this computer.** A registry the person adds may use `http` only for
  `localhost`, `127.0.0.0/8` or `[::1]`, so a local test registry works. Every other catalog
  URL must be `https`.

The app's refusals use the codes of the registry library where one fits (`E-FETCH`,
`E-CATALOG-SERIAL`, `E-DIGEST`, …). Three are the app's own. Registry tools never report
them, so they are not in the library's code list; the registry specification's code table
points here:

| Code | Meaning |
|---|---|
| `E-REGISTRY-UNCONFIGURED` | the link names a built-in registry whose key is still a placeholder |
| `E-NOT-LISTED` | the verified catalog does not list the app id, or the named version |
| `E-SOURCE-UPLOAD` | the host would not take the catalog or history upload; nothing was installed |

The marketplace also shows the host command:

```
zaun-host bot install --community ID [--registry NAME] <app_id>[@version]
```

## 7. Engine storage

Migration `0013` adds nullable columns to `bots`:

| Column | Type | Meaning |
|---|---|---|
| `source_kind` | text | `official`, `community`, `third_party` or `direct`; null for rows from before the migration |
| `source_registry_id` | blob, 32 bytes | the registry key id; null for `direct` |
| `source_registry_name` | text | the operator's name for the registry at install time |
| `pending_source_kind`, `pending_source_registry_id`, `pending_source_registry_name` | | the same for an update waiting in `pending_approval` |

A null `source_kind` gives a card with no `source`. The engine only stores what the host
decided; it never derives a kind.

**Export and import.** An export carries the columns. An import never keeps them: a bundle is
signed by the old host only, so nothing in it can say which registry a package came from.
The import clears every `source_*` and `pending_source_*` column, and checks every hosted
package again: its bytes must hash to the stored digest, verify (unsigned only when the new
host allows it), name the bot's app id and publisher, be built for a world the host runs,
and pass the new host's `install_policy`. Under `registries` no imported package passes,
since none has a verified source. A bot whose running package fails is imported disabled; a
waiting update whose package fails is dropped. `zaun-host import` prints how many bots were
disabled. A bot gets a source again with its next update from a registry.

As for every earlier migration, an import needs a bundle of the same schema version: an
export from a host without migration `0013` does not import into one with it.

## 8. Compatibility, per repository

| Repository | Change | Older peers |
|---|---|---|
| zaun-community, protocol | optional `BotCard.source`; optional `source` on `bot.install` and `bot.update`; new limits | Unknown fields are ignored, so an old host ignores `source` and installs as before, and an old app ignores the card's `source`. An old host does not consume the catalog and history uploads; they are removed at their upload deadline. An unknown `kind` reads as `direct`. Rust users must add `source` to struct literals of `Install`, `Update` and `BotCard`; `Update` is no longer `Copy` |
| zaun-community, engine | migration `0013`, nullable columns | Existing rows read as no source. The migration only adds columns |
| zaun-community, host | `[[bots.registry]]`, `install_policy`, `trusted_publishers`, `auto_update`, `default_registries`; `allow_update_checks` implemented; new CLI forms | Every new key has a default that keeps today's behaviour. Existing `bot install FILE|URL` and `bot update` commands work as before, except a file argument without `/` or `.zbot` (now read as an app id) |
| zaun-client | `installBot(pkg, {grants?, rolePosition?, source?})` and `updateBot(botId, pkg, {source?})`; `BotCard.source`; `verifyCatalog` and `inspectPackage` | The new options are optional. Against an old host, `source` is ignored and the card has no `source` |
| zaun-web | `/install-bot` route; marks on the bot card and list; `capabilitiesOf` keeps `voice` and `dms` | Hosts without `source` support show no mark |
| zaun-bot | `zbot keygen`, `sign`, `pack --key`, `verify`, `check`, `release`, `submit` | Existing packages stay valid |

### Compatibility of hosts and bot worlds

A release names one bot world (`zaun:bot/bot@<version>`; for 1.x, the oldest 1.x world that
has everything the bot uses). A host runs a 0.x world only when it is in the host's supported
list (`SUPPORTED_WORLDS` in the protocol), and a `1.m.0` world when it runs `1.N.0` with
`N ≥ m`. Registry CI checks worlds by structure ([registry-spec.md section 21](registry-spec.md#21-compatibility)),
so it accepts any 1.x world without an update.

| zaun-host | Bot worlds it runs | Installs from a registry |
|---|---|---|
| before 0.3.0 | none: no hosted bots | no |
| 0.3.x | `0.1.0` only; it does not check a package's world at install | no |
| 0.4.x, 0.5.x | `0.1.0`, `0.2.0` | no |
| 0.6.x | also `0.3.0` | no |
| 0.7.x | also `0.4.0` | yes |
| 0.8.0 | also `0.5.0` | yes |
| 0.8.1 | also `0.6.0` | yes |
| the release that ships `zaun:bot@1.0.0` | also `1.0.0` | yes |

Hosts from 0.8.2 list their worlds in `bot.list` (`worlds`). A host, and the app, install the
newest release whose world the host runs: the catalog's `latest` first, then the verified
history, skipping yanked releases and revoked keys. They say which newer release was passed
over and that it needs a newer zaun-host. Asked for a version the host cannot run, they refuse
before downloading the package, and say which worlds the host runs.

## 9. Known limits

- **Key rotation** still needs a reinstall, because hosts pin the publisher key. A key
  transition object is proposed, not built.
- **Rollback** of an installed bot to an older version is a future host feature. The
  registry keeps every old version.
- **Commands and previews** are declared by the publisher. Registry CI does not run the bot.
- **Downloads from the browser** may be blocked by CORS on release hosts. The app falls back
  to a file chooser, checked against the catalog's digest.
- **Hosting.** The Zaun registries are hosted on GitHub. The formats are portable and can
  move elsewhere.
- **What the end-to-end script covers.** `scripts/e2e.sh` reads the registry through
  `mirror_dir` and drives a host built from the host library on an in-memory relay. The
  network fetch rules (https only, the host and redirect lists, the private-address check,
  the proxy, history URLs) are covered by the host's `registry/tests/fetch.rs` and the
  library's fetch tests, not end to end. The script runs one round of the daily check with
  automatic updates, but not the daily schedule itself.
- **`install_policy` and external bots.** The policy does not apply to `bot.register`
  ([section 2](#install-policy)).
