# Zaun bot registry specification

Version 1. Status: draft.

This document defines a **bot registry** for Zaun: a Git repository of bot listings, the
files in it, who may change them, and the signed catalog a registry publishes. You can run a
registry, write a client or build a marketplace from it. The threats these rules answer, and
the requirements they meet (`SEC-n`), are in [`threat-model.md`](threat-model.md).

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are to be read as in RFC 2119 and
RFC 8174 when they appear in capitals.

Machine-readable JSON Schemas of every file format are in [`schemas/`](../schemas/). They are
generated from the Rust types in `crates/zaun-registry/src/spec/`. Where a schema and this
text disagree, this text wins and the schema is a bug. A schema cannot express every rule
here (uniqueness by key, rules across fields); the Rust types and their checks do.

## Contents

1. [Terminology](#1-terminology)
2. [Encodings](#2-encodings)
3. [Registry identity: `registry.toml`](#3-registry-identity-registrytoml)
4. [Repository layout](#4-repository-layout)
5. [Publishers: `publishers/<handle>.toml`](#5-publishers-publishershandletoml)
6. [Names and namespaces](#6-names-and-namespaces)
7. [Listings: `listing.toml`](#7-listings-listingtoml)
8. [Releases: `releases.toml`](#8-releases-releasestoml)
9. [Advisories](#9-advisories)
10. [Collections](#10-collections)
11. [Previews](#11-previews)
12. [Immutable and mutable data](#12-immutable-and-mutable-data)
13. [The catalog: `catalog.json`](#13-the-catalog-catalogjson)
14. [History files](#14-history-files)
15. [Catalog signature](#15-catalog-signature)
16. [Client verification](#16-client-verification)
17. [Artifacts and downloads](#17-artifacts-and-downloads)
18. [`update_url`](#18-update_url)
19. [Install links](#19-install-links)
20. [Trust signals](#20-trust-signals)
21. [Compatibility](#21-compatibility)
22. [Limits](#22-limits)
23. [Error codes](#23-error-codes)
24. [Authorization](#24-authorization)
25. [Text, links and Markdown](#25-text-links-and-markdown)
26. [Decisions](#26-decisions)
27. [Key files](#27-key-files)

## 1. Terminology

- **Bot**: a WebAssembly component that a Zaun host runs in a sandbox. It is shipped as a
  **package**, a signed `.zbot` file.
- **Package header**: the signed part of a package. It names the `app_id`, `version`,
  `publisher_key`, `world`, and the `SHA3-256` of the manifest and of the component.
- **Manifest**: the JSON inside a package that says what the bot asks for: permission bits,
  capabilities, events, limits and settings. The host's manifest rules apply unchanged.
- **Publisher**: a person or group that publishes bots. A publisher has a **handle**, one or
  more GitHub **maintainers**, namespaces, and one or more **publisher keys**.
- **Key id**: `SHA3-256("zaun/publisher-id/v1" ‖ 0x00 ‖ public key)`, over the 1985-byte
  composite public key including its suite byte. This is the protocol's `PublisherId`. It
  names both publisher keys and registry keys.
- **Proven key**: a publisher key that signed a release the registry accepted for that
  publisher. The package signature shows its holder has the secret key. A key that is not
  proven grants nothing except the right to sign the publisher's next release.
- **Held namespace**: a namespace a publisher has proved ([section 6](#6-names-and-namespaces)).
  A claim that is not held reserves nothing.
- **Registry**: a Git repository laid out as in [section 4](#4-repository-layout), plus the
  catalog it publishes. A registry has one **registry key**.
- **Registry id**: the key id of the registry key.
- **Registry maintainer**: a member of the registry's maintainers team on GitHub. Not the
  same as a publisher's maintainers.
- **Catalog**: `catalog.json`, the signed index a registry publishes, with its detached
  signature `catalog.json.sig`.
- **Client**: anything that reads a catalog: a Zaun host, the Zaun app, a marketplace.
- **Pinned key**: a registry key that a client was configured with ahead of time. Trust in a
  catalog comes only from a pinned key, never from the catalog's own content.
- **Profile**: what a registry says it is: `official`, `community` or `private`.
- **Release**: one version of one bot, recorded as a row in `releases.toml`.
- **Channel**: `stable` or `prerelease`, implied by the version.
- **Yanked**: a release that stays in the history but is never offered as "latest".
- **Delisted**: a bot removed from the catalog by an advisory.
- **Base**: the default branch of the registry before the change under review. **Author**:
  the GitHub account that opened the change, by numeric id.

## 2. Encodings

| Value | Encoding |
|---|---|
| Key id, registry id | base64url without padding, 43 characters |
| Public key | base64url without padding of the 1985-byte composite key |
| Signature | base64url without padding of the 3374-byte composite signature |
| `SHA3-256` digest (`sha3`, `header_hash`, `manifest_sha3`, history hash) | 64 lowercase hex digits |
| `SHA-256` digest (build attestation subject) | 64 lowercase hex digits |
| Git commit | 40 or 64 lowercase hex digits (the full id) |
| Date | `YYYY-MM-DD` in UTC, as a string, naming a real calendar day |
| `issued_at`, `expires`, `serial` | Unix time, whole seconds |
| `created_at` | ms since the Unix epoch (from the package header) |
| Permission bits | decimal string of a 64-bit unsigned integer, as in manifests |
| Version | Semantic Versioning 2.0.0 without build metadata, at most 64 bytes |

TOML files MUST be UTF-8. Dates in TOML files are quoted strings, not TOML dates. JSON files
MUST be UTF-8 without a byte order mark, and nested at most 32 levels deep.

## 3. Registry identity: `registry.toml`

Every registry has a `registry.toml` at the root of its repository.

```toml
spec = 1
name = "Zaun Community Bots"
profile = "community"
key = "<base64url of the registry's 1985-byte public key>"
catalog_url = "https://zaunchat.github.io/community-bots/catalog.json"
homepage = "https://github.com/zaunchat/community-bots"

[policy]
max_package_bytes = 68157440
artifact_hosts = ["github.com"]
redirect_hosts = ["objects.githubusercontent.com", "release-assets.githubusercontent.com"]
catalog_lifetime_days = 30
max_memory_bytes = 268435456

[policy.official]
catalog_url = "https://zaunchat.github.io/official-bots/catalog.json"
key = "<base64url of the official registry key>"
```

| Field | Type | Rule |
|---|---|---|
| `spec` | integer | `1`. It governs every input file in the repository; those files have no `spec` of their own. |
| `name` | name | 1–64 characters ([section 25](#25-text-links-and-markdown)) |
| `profile` | `"official"` \| `"community"` \| `"private"` | see below |
| `key` | public key | the key that signs `catalog.json` |
| `catalog_url` | link | where `catalog.json` is published |
| `homepage` | link, optional | a page about the registry |
| `policy` | table, optional | every field has a default |

`[policy]`:

| Field | Type | Default | Rule |
|---|---|---|---|
| `max_package_bytes` | integer | 68157440 (65 MiB) | largest `.zbot` accepted; 1 to 65 MiB |
| `artifact_hosts` | list of host names, 1–8 | `["github.com"]` | hosts a release `url` may name |
| `redirect_hosts` | list of host names, 1–8 | the two GitHub asset hosts | hosts a download may be redirected to; never an artifact host |
| `catalog_lifetime_days` | integer | 30 | `expires - issued_at`, in days; 1 to 45 |
| `max_memory_bytes` | integer, optional | none | cap on a manifest's `limits.memory_bytes` |
| `official` | table, optional | none | `{catalog_url, key}` of the official registry |

A **host name** is lowercase ASCII letters, digits and hyphens in dot-separated labels, with
at least one dot. Its last label starts with a letter, so no IP address in any notation is a
host name. `localhost` and names under it are refused. Non-ASCII names are written in their
`xn--` form.

The **registry id** is the key id of `key`. It is not written in `registry.toml`; it is
always computed. The registry key MUST NOT be a publisher key: no publisher file may list the
registry id, or the id of any registry key the registry pins (such as `policy.official`).

The profile is a claim, not a credential:

- `official`: the Zaun project's own registry. Only it may use the reserved namespaces.
- `community`: the Zaun project's reviewed community registry. It MUST set `policy.official`
  and MUST refuse any `app_id` that the official catalog lists.
- `private`: anyone else's registry, public or not.

Clients MUST NOT derive an Official or Community mark from `profile`. See
[section 20](#20-trust-signals).

Rotating the registry key changes the registry id. Clients then need new configuration. This
is deliberate: one key, one role.

## 4. Repository layout

```
registry.toml
publishers/<handle>.toml
bots/<app_id>/
  listing.toml          mutable presentation and links
  releases.toml         append-only release rows
  README.md             required
  icon.webp | icon.png  optional
  screenshots/*.webp|png
  previews/*.json
advisories/ZBA-YYYY-NNNN.toml
collections/<slug>.toml
```

- The directory name under `bots/` MUST equal the bot's `app_id`.
- A publisher file's stem MUST be the publisher's handle.
- An advisory file's stem MUST equal its `id`. A collection file's stem is its slug.
- Every file is a plain file with an ASCII path. Paths that differ only in case are
  refused, and so are links, submodules and Git LFS pointers
  ([section 24](#24-authorization)).
- Bot source code is not stored in the registry. A listing points at the source repository,
  and each release names the commit it was built from.
- Packages are not stored in Git. They are re-hosted as release assets
  ([section 17](#17-artifacts-and-downloads)).
- Who may change which path is in [section 24](#24-authorization).

## 5. Publishers: `publishers/<handle>.toml`

```toml
name = "Alice"
url = "https://alice.example"
description = "Bots for small communities."

[[maintainers]]
login = "alice"
github_id = 583231

[[namespaces]]
name = "io.github.alice"
github_id = 583231

[[namespaces]]
name = "org.example"

[[keys]]
id = "p3VQhJ8Vb2a4Y9cQ1Xr0mE7fKsLwTq6uZnD5oA2iGx8"
added = "2026-11-02"
status = "active"
```

| Field | Type | Rule |
|---|---|---|
| handle (file stem) | string | 1–39 of `a-z`, `0-9`, single `-` not at either end |
| `name` | name | 1–64 characters |
| `url` | link, optional | |
| `description` | text, optional | 1–280 characters |
| `maintainers` | list, 1–16 | `{login, github_id}`, no login or id twice |
| `maintainers.login` | string | the account's GitHub login, 1–39 characters |
| `maintainers.github_id` | integer | the numeric GitHub account id |
| `namespaces` | list, 0–8 | `{name, github_id?}`, no name twice, no two overlapping ([section 6](#6-names-and-namespaces)) |
| `namespaces.github_id` | integer | required for `io.github.<login>` and forbidden otherwise; a maintainer's id |
| `keys` | list, 1–16 | oldest first, no id twice |
| `keys.id` | key id | as `zbot keygen` prints it |
| `keys.added` | date | |
| `keys.status` | `"active"` \| `"retired"` \| `"revoked"` | |
| `keys.revoked` | date | required exactly when `status = "revoked"`, not before `added` |

Maintainers:

- Ownership is checked by `github_id`, never by login.
- Registry CI MUST check through the GitHub API that each new or changed row's `login` is
  the current login of its `github_id`. A row whose account was renamed MAY be updated to the
  new login. Logins are shown as last known.
- Adding a maintainer other than the author needs that account's consent: it approves the
  change with a GitHub review, or a registry maintainer applies `maintainer-override`.

Keys:

- A key id belongs to one publisher. A change MUST NOT add a key id that another publisher
  file lists as a proven key, that already signed a release, or that is a registry id
  ([section 3](#3-registry-identity-registrytoml)) (`E-KEY-DUPLICATE`). A row that is not
  proven reserves nothing. When the release that first proves a key would leave a copy of
  its id in another publisher file, that change is refused until a registry maintainer
  removes the copy.
- A key that signed a release and is listed by several publisher files is reported on each
  of those files alike (`E-KEY-DUPLICATE`): its owner is unknown, since after a transfer the
  publisher that lists the bot is not necessarily the key's owner. A registry maintainer
  finds the owner and removes the row from every other file. A key listed by several files
  that has signed nothing is a warning on each.
- A key is **proven** for the publisher whose file lists it once a release signed with it is
  merged for one of its bots; the release row's `key` field records it. It stays proven
  after the bot is transferred, as long as no other publisher file lists it. Until then it
  counts for nothing but signing the publisher's next release. It is never used for a
  domain proof of another release, and never put in the catalog's `revoked_keys`.
- Key rows are never removed, except that a registry maintainer may remove a row that is not
  proven for its publisher. A key's status only moves forward: `active` to `retired` or
  `revoked`, `retired` to `revoked`.
- Only a key that is `active` on base may sign a new release. A key added or changed in a
  change MUST NOT sign a release in the same change. A new publisher therefore adds its file
  in one change and its first release in a later one.
- A proven key with status `revoked` appears in the catalog's `revoked_keys`. Releases it
  signed are never latest, like yanked ones, and clients refuse to install them even when
  named ([section 16](#16-client-verification)).

## 6. Names and namespaces

### App ids

An `app_id` is lowercase reverse-DNS: `[a-z0-9-]+(\.[a-z0-9-]+)+`, 3–64 bytes. This is the
same rule the host applies to the package header. The `app_id` in the package, the bot
directory name and the release row MUST all be equal.

### Namespaces

A namespace is a reverse-DNS prefix under the same character rules. An `app_id` sits under a
namespace when it equals the namespace or starts with the namespace followed by `.`. So
`io.github.alice` covers `io.github.alice.ping` but not `io.github.alicebot.ping`. Two
namespaces **overlap** when one sits under the other.

A namespace MUST NOT be a public suffix: a name under which many unrelated people own names,
like `io.github` or `app.netlify`. The Rust type refuses a built-in list of common ones.
Checking the whole Public Suffix List is planned ([section 26](#26-decisions)); until then,
registry maintainers refuse a claim on any other public suffix. A namespace starting `io.github.` is exactly
`io.github.<login>`.

Every `app_id` MUST sit under a namespace its publisher holds. Two publishers MUST NOT hold
overlapping namespaces (`E-NAMESPACE-TAKEN`). The first publisher to hold a namespace keeps
it, unless the registry's maintainers decide a dispute otherwise.

A publisher holds a namespace when it is proved one of two ways:

- **GitHub namespace**: `io.github.<login>`. It is held when it is claimed in a change whose
  author's current login, resolved from the author's numeric id at that time, is `<login>`
  (compared lowercase), and no other publisher holds it. The claim records that id as
  `github_id`, and the author is a maintainer of the publisher. No other account can claim
  it. If the account is later renamed, the namespace stays with the publisher.
- **Domain namespace**: any other namespace. It is held once a release of a bot under it,
  listed by the publisher, is merged: that release passed the proof below. Reverse its
  labels to get a domain:
  `org.example` gives `example.org`, `org.example.bots` gives `bots.example.org`. The file
  `https://<domain>/.well-known/zaun-publisher.txt` MUST list the key id of a **proven** key
  of the publisher, or the key that signs the release in the same change (whose signature
  proves possession). A key id copied from someone else's proof file therefore proves
  nothing.

The proof file is plain text. Each line is a key id. Blank lines and lines starting with `#`
are ignored, and spaces around a line are trimmed.

```
# Zaun publisher keys for example.org
p3VQhJ8Vb2a4Y9cQ1Xr0mE7fKsLwTq6uZnD5oA2iGx8
```

The proof is fetched over https only. It follows no redirect to another host, reads at most
4 KiB, sends no credentials and times out ([section 17](#17-artifacts-and-downloads)). Any
fetch failure is a failed proof.

When the proof is checked:

- **When a change adds a release under a domain namespace**, including the change that first
  claims it: a failed proof refuses the change (`E-NAMESPACE-PROOF`) until it is fixed or a
  registry maintainer applies `maintainer-override`.
- **When the publish workflow builds the catalog**: a failed recheck leaves the namespace out
  of `verified_namespaces`. Its bots stay listed without the "Namespace verified" signal. It
  does not stop the catalog from being published.

A claim in a publisher file that is not held blocks no one and grants nothing. A change that
adds a claim overlapping a namespace another publisher holds, or a new bot under one, is
refused (`E-NAMESPACE-TAKEN`). Whole-repository validation reports a claim that is not held
and overlaps another publisher's claim as a warning; registry maintainers remove it.

### Reserved namespaces and words

`chat.zaun` and `org.zaun`, and every namespace under them, are reserved. Only a registry
with profile `official` may list them (`E-RESERVED`). A `community` registry MUST also refuse
an `app_id` that the current, verified official catalog lists (`E-OFFICIAL-CONFLICT`). If
that catalog cannot be fetched and verified, validation fails.

A bot name or publisher name that contains "Zaun" or "Official" (any case, after confusable
mapping) needs a registry maintainer's `maintainer-override` (`E-RESERVED-WORD`).

## 7. Listings: `listing.toml`

The listing says how a bot is presented. It can change in any later change to the bot; it is
never part of a release.

```toml
publisher = "alice"
summary = "Answers /ping with the round-trip time."
categories = ["utility"]
tags = ["ping", "latency"]
license = "MIT OR Apache-2.0"
icon = "icon.webp"
previews = ["previews/ping.json"]

[source]
repo = "https://github.com/alice/zaun-ping"

[links]
homepage = "https://alice.example/ping"
docs = "https://github.com/alice/zaun-ping#readme"
support = "https://github.com/alice/zaun-ping/issues"

[[screenshots]]
path = "screenshots/reply.webp"
alt = "The bot answering /ping with Pong! 42 ms"

[[commands]]
name = "ping"
description = "Replies with the round-trip time."

[[commands.options]]
name = "ephemeral"
description = "Only you see the answer."

[why]
SEND_MESSAGES = "To answer /ping in the channel where you run it."
network = "Fetches the weather from api.weather.example."
```

| Field | Type | Rule |
|---|---|---|
| `publisher` | handle | an existing `publishers/<handle>.toml` |
| `summary` | text | 1–140 characters |
| `categories` | list, 1–3, no repeats | `community`, `developer`, `fun`, `games`, `integrations`, `moderation`, `music`, `productivity`, `utility` |
| `tags` | list, at most 8, no repeats | 2–24 of `a-z`, `0-9`, single `-` |
| `license` | string | an SPDX licence expression |
| `source.repo` | link | the source repository, without trailing `/` or `.git` |
| `links.homepage`, `links.docs`, `links.support` | link, optional | |
| `icon` | picture path, optional | square, see [section 22](#22-limits) |
| `screenshots` | list, at most 8, no path twice | `{path, alt}`; `alt` is text, 1–200 characters |
| `commands` | list, at most 100, no name twice | `{name, description, options?}` |
| `commands.name`, `commands.options.name` | string | 1–32 of `a-z`, `0-9`, `-`, `_` |
| `commands.description`, `commands.options.description` | text | 1–100 characters |
| `commands.options` | list, at most 25, no name twice | `{name, description, required?}` |
| `why` | table, at most 64 keys | key: a capability or permission name; value: text, 1–300 characters |
| `previews` | list, at most 4, no repeats | `previews/<name>.json` paths |

Rules:

- A **picture path** is relative to `bots/<app_id>/`. It is lowercase segments
  `[a-z0-9][a-z0-9._-]*` joined by `/`, ending `.webp` or `.png`, at most 128 bytes. It is
  never a URL and never contains `..`.
- Pictures MUST be WebP or PNG. Registry CI checks the leading bytes, not only the name, and
  reads the dimensions from the header before decoding. SVG is never accepted.
- Pictures MUST be still images. An animated PNG (an `acTL` chunk) or WebP (an animation
  flag, `ANIM` or `ANMF`) is refused, because its frames multiply the pixels a decoder
  makes beyond what the header shows. Nothing may follow the image's last chunk.
- No HTML or SVG markup may sit in a chunk that holds no pixels, so a picture cannot also be
  another kind of file. Registry CI does not inflate compressed data, so it refuses
  compressed PNG text: `zTXt`, and `iTXt` with its compression flag set (or too short to
  hold the flag). A compressed `iCCP` colour profile is allowed and is not scanned. The
  marketplace re-encodes every picture before serving it.
- Every link follows [section 25](#25-text-links-and-markdown).
- `why` keys are capability names (`message_content`, `members`, `presence`, `timers`,
  `attachments`, `voice`, `dms`, `storage_bytes`, `network`, `local_network`) or permission
  names in upper case (`SEND_MESSAGES`). A key SHOULD name something the latest release asks
  for; CI warns otherwise.
- `commands` are **declared by the publisher**. Commands exist only when the bot runs, so
  nothing checks them. Clients MUST label them as declared.
- `README.md` MUST exist next to the listing. Clients render it as described in
  [section 25](#25-text-links-and-markdown).
- The bot's display name is the manifest's `name` of its latest release. A listing has no name
  of its own, so it cannot claim a different one.

## 8. Releases: `releases.toml`

```toml
[[release]]
version = "1.2.0"
channel = "stable"
url = "https://github.com/alice/zaun-ping/releases/download/v1.2.0/io.github.alice.ping-1.2.0.zbot"
sha3 = "5f2c0c3e2d1b7e0a9e4b8d6f1a3c5e7092b4d6f8a0c2e4f6b8d0a2c4e6f8b0d2"
header_hash = "0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f9"
size = 1843201
key = "p3VQhJ8Vb2a4Y9cQ1Xr0mE7fKsLwTq6uZnD5oA2iGx8"
source_rev = "4b825dc642cb6eb9a060e54bf8d69288fbee4904"
repo_id = 812345678
date = "2026-12-01"
changelog = "Adds the Again button."
```

`zbot submit` writes this file after it has verified the signed package. People do not write
rows by hand. An empty file, or one without rows, is valid.

| Field | Type | Rule |
|---|---|---|
| `version` | version | equal to the package header's; no version twice in the file |
| `channel` | `"stable"` \| `"prerelease"` | `prerelease` exactly when the version has a pre-release part |
| `url` | link | where the publisher uploaded the file ([section 17](#17-artifacts-and-downloads)) |
| `sha3` | hex digest | `SHA3-256` of the whole `.zbot` file |
| `header_hash` | hex digest | `SHA3-256` of the signed header bytes |
| `size` | integer | bytes of the `.zbot` file |
| `key` | key id | the key id of the header's publisher key |
| `source_rev` | git commit | the commit the package was built from |
| `repo_id` | integer | the numeric GitHub id of `source.repo`; required when it is on `github.com` |
| `date` | date | the day the row was added |
| `changelog` | Markdown, optional | at most 4000 characters |
| `yanked` | text, optional | why it was withdrawn, 1–200 characters |

Versioning rules:

- Versions are Semantic Versioning 2.0.0 without build metadata, at most 64 bytes, the same
  rule as the host.
- No version may appear twice.
- A new version MUST have higher precedence than every earlier version of its own channel and
  every earlier stable version. A stable fix below a running pre-release is allowed:
  `1.0.1` after `1.1.0-beta.1` is accepted if no stable `1.1.0` exists.
- Precedence is the Semantic Versioning precedence, never string order. Numeric pre-release
  identifiers compare as numbers of any length.

Package rules, checked by registry CI for every new row:

- The file at `url` is fetched ([section 17](#17-artifacts-and-downloads)). Its size and
  `SHA3-256` MUST match `size` and `sha3`.
- The package MUST parse and verify with the host's package rules. **Unsigned packages are
  refused.**
- `header_hash` MUST equal the `SHA3-256` of the signed header bytes, and `key` the key id of
  the header's publisher key.
- The header's `app_id` and `version` MUST equal the directory and the row.
- The signing key MUST be an `active` key of the bot's publisher on base, not added or changed
  in this change, and not in the registry's `revoked_keys`.
- The signing key MUST be the key of the bot's previous release. A different key is refused
  (`E-KEY-CHANGED`) unless the author is a base maintainer of the publisher and a registry
  maintainer applied the `key-transition` label ([section 24](#24-authorization)). Hosts pin
  the key of the first install, so the catalog marks such a release `key_changed`.
- `repo_id` MUST equal the id the GitHub API gives for `source.repo` now, and the `repo_id` of
  the bot's previous release. A different id is refused (`E-SOURCE-REPO`). A registry
  maintainer's `maintainer-override` waives only the comparison with the previous release,
  never a mismatch with the API's current id.
- The header's `world` MUST follow the world rules of [section 21](#21-compatibility)
  (`E-WORLD`). They are structural: a registry never needs a new zreg for a new 1.x world.
- The manifest MUST pass the host's manifest validation, and MUST NOT have a member the
  host's manifest type does not define (`E-MANIFEST`). Its `name` MUST be a name of 1–32
  characters and its `description` restricted Markdown of at most 400 characters
  ([section 25](#25-text-links-and-markdown)); the host checks only their lengths. The
  component MUST be valid WebAssembly.
- Manifest limits MUST be within the registry policy.

For the review, registry CI compares the new release with the previous release that is not
yanked. It fetches that release's file from its `url` and uses it only when it is the merged
file (size, `SHA3-256`, header hash, key, `app_id` and version all match its row). Otherwise
the comparison is unknown: the change is labelled `expands-permissions`, the review says so,
and the new release's name is checked as if it were new.

## 9. Advisories

`advisories/ZBA-YYYY-NNNN.toml`, written by the registry's maintainers.

```toml
id = "ZBA-2026-0001"
published = "2026-12-02"
severity = "high"
summary = "Versions before 1.2.1 log the bot's API token."
details = "The token was written to the host log at start-up. Update to 1.2.1 and rotate the token."
references = ["https://github.com/alice/zaun-weather/security/advisories/GHSA-xxxx-xxxx-xxxx"]

[[affected]]
app_id = "io.github.alice.weather"
introduced = "1.0.0"
fixed = "1.2.1"
```

| Field | Type | Rule |
|---|---|---|
| `id` | string | `ZBA-` year `-` 4–8 digits, equal to the file stem |
| `published` | date | |
| `updated` | date, optional | not before `published` |
| `withdrawn` | date, optional | not before `published`; see below |
| `severity` | `"low"` \| `"medium"` \| `"high"` \| `"critical"` | |
| `summary` | text | 1–200 characters |
| `details` | Markdown, optional | at most 8000 characters |
| `affected` | list, at most 32 | `{app_id, introduced?, fixed?, delisted?}`; one app id may have several ranges |
| `revoked_keys` | list of key ids, at most 16, no repeats | keys of this registry's publishers that it revokes |
| `references` | list of links, at most 16, no repeats | |

An advisory MUST list at least one affected bot or one revoked key.

A version `v` is affected when `introduced <= v < fixed` in Semantic Versioning precedence.
A missing `introduced` means every version before `fixed`. A missing `fixed` means no fix yet.
`introduced` MUST be below `fixed` when both are set.

`delisted = true` removes the whole bot from the catalog, whatever its range says. Delisting
is for the bot, not a version: to withdraw single versions, set `yanked` on their rows.

`withdrawn` marks an advisory published in error. A withdrawn advisory stays in the catalog
so clients can show that it was withdrawn, but it affects nothing: no version counts as
affected, no bot is delisted and no key is revoked by it.

A registry cannot disable a bot on any host. Hosts show advisories to their operator, who
decides.

## 10. Collections

`collections/<slug>.toml`, written by the registry's maintainers.

```toml
title = "Moderation essentials"
description = "Bots that help keep a community calm."
bots = ["io.github.alice.automod", "org.example.reports"]
```

| Field | Type | Rule |
|---|---|---|
| slug (file stem) | string | 1–48 of `a-z`, `0-9`, single `-` |
| `title` | name | 1–60 characters |
| `description` | text, optional | 1–280 characters |
| `bots` | list of app ids, 1–48, no repeats | each listed in the same registry |

## 11. Previews

A preview is a scripted conversation that shows what a bot does. The publisher writes it. A
marketplace plays it back and MUST label it "Preview: scripted by the publisher, not the
running bot". Nothing runs the bot.

```json
{
  "spec": 1,
  "title": "Ping and ask again",
  "steps": [
    { "kind": "invoke", "command": "ping" },
    {
      "kind": "bot_message",
      "message": {
        "content": "Pong! 42 ms",
        "components": [
          { "type": 1, "components": [
            { "type": 2, "style": 2, "label": "Again", "custom_id": "ping:again" }
          ] }
        ]
      }
    },
    { "kind": "click", "custom_id": "ping:again" },
    { "kind": "bot_message", "replace": true, "message": { "content": "Pong! 38 ms" } }
  ]
}
```

| Field | Type | Rule |
|---|---|---|
| `spec` | integer | `1` |
| `title` | text | 1–80 characters |
| `steps` | list, 1–40 | played in order |

The file is at most 64 KiB and 32 levels deep. Unknown fields are refused everywhere in it.

### Steps

Each step is an object with a `kind`. "You" are the person trying the bot. The bot's name
comes from its manifest and its picture from the listing's icon.

| `kind` | Fields | Meaning |
|---|---|---|
| `invoke` | `command`, `options?: [{name, value}]` | You run `/command`. `value` is text, at most 400 characters; at most 25 options. |
| `user_message` | `content` | You send a message: Markdown, 1–400 characters. |
| `bot_message` | `message`, `replace?` | The bot sends a message. With `replace: true` it updates its last message instead. |
| `click` | `custom_id` | You click a button of the bot's last message. |
| `select` | `custom_id`, `values` | You choose 1–25 values in a select of the bot's last message. |
| `modal` | `modal: {custom_id, title, components}` | The bot opens a modal: title 1–45 characters, 1–5 components. |
| `submit` | `values?: [{custom_id, value}]` | You submit the open modal. |

A `click` MUST name a button, and a `select` a select, of the bot's last message. A `submit`
MUST follow a `modal`, and each `custom_id` MUST name an input of it.

### Messages

A `message` uses the Zaun message wire shapes, limited as follows:

| Field | Rule |
|---|---|
| `content` | Markdown, 1–4000 characters, optional |
| `embeds` | at most 10 embeds |
| `components` | at most 40 components in total, nested ones included |
| `flags` | only `64` (only you can see it) and `32768` (components are the whole message) |

An **embed** has the wire fields `title`, `description`, `url`, `color`, `timestamp`,
`author {name, url?, icon?}`, `footer {text, icon?}`, `image`, `thumbnail` and
`fields [{name, value, inline?}]`, with the wire limits. `image`, `thumbnail` and the icons are
**picture paths** of the listing, where the wire names an attachment of the message.

A **component** is an object whose numeric `type` selects its kind, with the wire field names
and limits:

| `type` | Kind | Notes |
|---|---|---|
| 1 | action row | 1–5 buttons or one select |
| 2 | button | `style` 1–5. Styles 1–4 have a `custom_id` and no `url`; style 5 has a `url` and no `custom_id` |
| 3 | string select | 1–25 options |
| 4 | text input | modal only, inside a label |
| 5–8 | user, role, mentionable, channel select | placeholder only: no default values or channel types |
| 9 | section | 1–3 text displays and a button or thumbnail |
| 10 | text display | Markdown |
| 11 | thumbnail | `media` is a picture path |
| 12 | media gallery | 1–10 items; each `media` is a picture path |
| 14 | separator | |
| 17 | container | 1 or more components |
| 18 | label | modal only, around one input |
| 21 | radio group | modal only |
| 22 | checkbox group | modal only |
| 23 | checkbox | modal only |

Types 13 (file) and 19 (file upload) are not available in previews. Any other number is
refused. Emoji are Unicode text, at most 16 characters.

Every picture a preview shows is a picture path of the listing; no picture field takes a URL.
Every URL in a preview (a style 5 button, an embed `url`, an author `url`) is shown with its
host and is never opened or fetched. Markdown in a preview follows the restricted profile of
[section 25](#25-text-links-and-markdown), which draws no images. A marketplace MUST NOT load
anything for a preview other than the listing's own files.

## 12. Immutable and mutable data

| Data | Where | Can change? |
|---|---|---|
| Manifest, world, digests, size, publisher key, `created_at` | the signed package | never |
| `version`, `channel`, `url`, `sha3`, `header_hash`, `size`, `key`, `source_rev`, `repo_id`, `date`, `changelog` | a merged release row | never |
| `yanked` | a merged release row | may be set once, never cleared |
| Presentation and links | `listing.toml`, README, pictures, previews | any later change by the bot's publisher |
| Maintainers, namespace claims, new keys, key status | the publisher file | by its maintainers only ([section 24](#24-authorization)) |

`releases.toml` is append-only. Registry CI compares the changed file with base. Every base
row MUST be present, in the same order, unchanged except for a newly set `yanked`. New rows go
at the end.

## 13. The catalog: `catalog.json`

The catalog is a build output of the registry's publish workflow. It is never committed. It
is published at `catalog_url`, with these files next to it:

```
catalog.json
catalog.json.sig
history/<app_id>.json
bots/<app_id>/README.md, icon.webp, screenshots/…, previews/…
```

Paths in a catalog are relative paths with no scheme, no authority, no leading `/` and no
`..`. A file's path is `bots/<app_id>/<files[].path>` and a history's path is
`history/<app_id>.json`, both next to `catalog.json`.

```json
{
  "spec": 1,
  "registry": {
    "id": "Zk1n3r0Jx8b6Q2yVt4sLm9pA7cHd5eFg0iKoWuRzN1E",
    "name": "Zaun Community Bots",
    "profile": "community",
    "catalog_url": "https://zaunchat.github.io/community-bots/catalog.json",
    "artifact_hosts": ["github.com"],
    "redirect_hosts": ["objects.githubusercontent.com", "release-assets.githubusercontent.com"]
  },
  "serial": 1796300000,
  "issued_at": 1796300000,
  "expires": 1798892000,
  "bots": [
    {
      "app_id": "io.github.alice.ping",
      "listing": { "publisher": "alice", "summary": "…", "categories": ["utility"], "license": "MIT", "source": { "repo": "https://github.com/alice/zaun-ping" } },
      "files": [ { "path": "README.md", "sha3": "…", "size": 412 } ],
      "latest": {
        "stable": {
          "version": "1.2.0",
          "channel": "stable",
          "date": "2026-12-01",
          "url": "https://github.com/zaunchat/community-bots/releases/download/io.github.alice.ping%401.2.0/io.github.alice.ping-1.2.0.zbot",
          "sha3": "…",
          "size": 1843201,
          "header_hash": "…",
          "manifest_sha3": "…",
          "key": "p3VQhJ8Vb2a4Y9cQ1Xr0mE7fKsLwTq6uZnD5oA2iGx8",
          "world": "zaun:bot/bot@0.2.0",
          "created_at": 1796200000000,
          "manifest": { "app_id": "io.github.alice.ping", "version": "1.2.0", "name": "Ping", "permissions": "65536" },
          "delta": { "from": "1.1.0", "network_added": ["api.example.org"] },
          "source": { "repo": "https://github.com/alice/zaun-ping", "repo_id": 812345678, "rev": "4b825dc642cb6eb9a060e54bf8d69288fbee4904" },
          "changelog": "Adds the Again button."
        }
      },
      "history": { "sha3": "…", "releases": 3 }
    }
  ],
  "publishers": [
    { "handle": "alice", "publisher": { "name": "Alice", "maintainers": [ { "login": "alice", "github_id": 583231 } ], "namespaces": [ { "name": "io.github.alice", "github_id": 583231 } ], "keys": [ { "id": "p3VQ…", "added": "2026-11-02", "status": "active" } ] }, "verified_namespaces": [ { "namespace": "io.github.alice", "github_id": 583231 } ] }
  ],
  "advisories": [],
  "collections": [],
  "revoked_keys": []
}
```

### Top level

| Field | Type | Rule |
|---|---|---|
| `spec` | integer | `1`. A client MUST refuse a value it does not support (`E-CATALOG-SPEC`). |
| `registry.id` | key id | the key id of the signing key |
| `registry.name` | name | from `registry.toml`, 1–64 characters; a claim, shown with the key fingerprint |
| `registry.profile` | profile | from `registry.toml`; a claim, never a badge |
| `registry.catalog_url` | link | from `registry.toml` |
| `registry.homepage` | link, optional | from `registry.toml` |
| `registry.artifact_hosts` | list of host names | `policy.artifact_hosts`; hosts a release `url` may name |
| `registry.redirect_hosts` | list of host names | `policy.redirect_hosts`; hosts a package download may be redirected to |
| `serial` | integer | see below |
| `issued_at` | integer | Unix seconds when it was signed |
| `expires` | integer | `issued_at + catalog_lifetime_days × 86400`; at most 45 days after `issued_at` |
| `bots` | list | ordered by `app_id`, no app id twice |
| `publishers` | list | publishers with at least one listed bot, ordered by handle |
| `advisories` | list | every advisory file, as written, ordered by `id` |
| `collections` | list | `{slug, collection}`, ordered by slug |
| `revoked_keys` | list | `{id, revoked, publisher?, advisory?}`, no id twice; see below |

**Serial.** `serial = max(previous published serial + 1, issued_at)`, in seconds. The
previous value is read from the live published catalog. A registry MUST NOT publish two
different catalogs with the same serial, or a serial more than a day ahead of the time it
signs. Publishing runs one at a time.

**Expiry.** The publish workflow re-signs the catalog on a schedule, at least weekly, so a
live registry never lets it expire.

**Revoked keys.** `revoked_keys` lists only keys of this registry's own publishers: proven
keys whose own publisher file marks them `revoked` (with `publisher` set), and keys listed by
an advisory that is not withdrawn (with `advisory` set). A key that is not proven is never
listed from a publisher file.

### Bots

| Field | Type | Rule |
|---|---|---|
| `app_id` | app id | |
| `listing` | listing | as merged, in the JSON form of `listing.toml` |
| `files` | list of `{path, sha3, size}` | README, icon, screenshots and previews; `path` is `README.md`, a picture path or a preview path; no path twice |
| `latest.stable` | release, optional | the highest stable release that is not yanked |
| `latest.prerelease` | release, optional | the highest pre-release that is not yanked, only when it is higher than `latest.stable` |
| `history.sha3` | hex digest | `SHA3-256` of `history/<app_id>.json`'s exact bytes |
| `history.releases` | integer | how many releases it holds |

A bot is listed when it has at least one release that passed every check in
[section 17](#17-artifacts-and-downloads), and no advisory delists it. A release signed by a
key in `revoked_keys` counts as yanked.

### Releases

A catalog release is a release row plus what the registry read from the verified package.

| Field | Type | Rule |
|---|---|---|
| `version`, `channel`, `date`, `changelog`, `yanked` | | from the release row |
| `url` | link | the registry's immutable copy ([section 17](#17-artifacts-and-downloads)), not the publisher's upload; its host is in `registry.artifact_hosts` |
| `sha3`, `size`, `header_hash` | | as verified |
| `manifest_sha3` | hex digest | the header's `SHA3-256` of the manifest bytes |
| `key` | key id | the signing key's id |
| `key_changed` | boolean, default `false` | the key differs from the bot's earlier releases (a key transition) |
| `world` | string | from the header |
| `created_at` | integer | from the header, ms |
| `manifest` | object | the verified manifest JSON, exactly as read from the package |
| `delta` | object, optional | for display only; compared with the highest lower version that is not yanked; none for the first release |
| `source` | `{repo, repo_id?, rev}` | `listing.source.repo` at release time, the row's `repo_id` and `source_rev` |
| `provenance` | object, optional | a verified build attestation: `{repo, workflow, subject_sha256}` |

The manifest's `app_id` and `version` MUST equal the bot's and the release's, the manifest
MUST pass the host's manifest validation, and its `name` and `description` MUST follow the
text rules of [section 8](#8-releases-releasestoml).

**Permission delta.** The delta helps people read a release. It is **for display only**: a
host or app decides whether an update needs the owner's approval by comparing the grants
installed now with the new manifest's request (the protocol's `Grants::within`), never from
the delta. A client that knows the installed version SHOULD show the difference from that
version. Every field except `from` is left out when empty or unchanged.

| Field | Meaning |
|---|---|
| `from` | the version compared with |
| `permissions_added`, `permissions_removed` | permission bits, decimal strings |
| `capabilities_added`, `capabilities_removed` | `message_content`, `members`, `presence`, `timers`, `attachments`, `voice`, `dms` |
| `network_added`, `network_removed` | internet host names |
| `local_network_added`, `local_network_removed` | local `host:port` addresses |
| `events_added`, `events_removed` | event types |
| `storage_bytes` | `{from, to}` when the storage quota changed |
| `update_url` | `{from, to}` when the manifest's `update_url` changed |
| `config_added` | settings added: `{key, secret?}` |
| `config_removed` | settings removed |
| `memory_bytes`, `cpu_ms` | `{from, to}` when the manifest's limits changed |

### Forward compatibility

Clients MUST ignore fields they do not know in the catalog's and history's own objects: the
top level, `registry`, bots, `latest`, `files`, `history`, releases, `delta`, `source`,
`provenance`, publishers' wrappers, `verified_namespaces`, collections' wrappers and
`revoked_keys`. A later revision of `spec = 1` may add optional fields there.

The objects a catalog embeds from input files keep their input rules and refuse unknown
fields: `listing`, `publisher`, advisories and `collection`. Adding a field to any of these,
or any change a client must understand, needs a new `spec` number.

The `manifest` is kept as the package's JSON. A client MUST NOT offer a release whose
manifest has a member the client's manifest type does not define; it MAY list it as needing a
newer client. Registry CI refuses such manifests, so this only happens when a client is older
than the registry.

## 14. History files

`history/<app_id>.json` holds every release of one bot, yanked ones included, highest version
first. The catalog names its `SHA3-256`, so it needs no signature of its own.

```json
{
  "spec": 1,
  "app_id": "io.github.alice.ping",
  "releases": [ { "version": "1.2.0", "…": "…" }, { "version": "1.1.0", "…": "…" } ]
}
```

| Field | Type | Rule |
|---|---|---|
| `spec` | integer | `1` |
| `app_id` | app id | equal to the bot's |
| `releases` | list of releases | the release form of [section 13](#13-the-catalog-catalogjson); as many as `history.releases`; versions strictly decreasing |

Each release in `latest` MUST appear in the history with the same `version`, `sha3`,
`header_hash`, `manifest_sha3` and `key`.

## 15. Catalog signature

`catalog.json.sig` is a detached signature over the exact bytes of `catalog.json`.

- **Algorithm**: the protocol's composite signature, ML-DSA-65 with Ed25519
  (`id-MLDSA65-Ed25519-SHA512`). Both parts MUST verify.
- **Context**: `zaun/v1/registry-catalog`. The verifier supplies it; it is never read from
  the input.
- **Message**: the bytes of `catalog.json` exactly as served. Clients MUST NOT parse and
  re-serialize before verifying.
- **File content**: the base64url encoding, without padding, of the 3374-byte signature.
  Trailing ASCII whitespace (space, tab, CR, LF) is ignored. Anything else is an error.
- **Key**: the registry key. The registry key MUST NOT be used for any other context, and
  MUST NOT be a publisher key.

The signing job holds the registry's secret key. On GitHub it is kept in a deployment
environment restricted to the default branch. That restriction is repository configuration,
which cannot be tested before it exists; see "Unverified until pushed" in the threat model.

## 16. Client verification

A client is configured with pinned registries. Each is a catalog URL and a registry public
key. For each registry id, a client stores `(serial, sha3)`: the highest serial it accepted
and the `SHA3-256` of that catalog's bytes. A client MUST follow these steps, in order, and
stop at the first failure.

1. **Pinned key.** Compute the registry id as the key id of the pinned key.
2. **Fetch.** Download `catalog.json` (at most 16 MiB) and `catalog.json.sig` from the pinned
   catalog URL ([section 17](#17-artifacts-and-downloads)).
3. **Signature.** Decode the signature ([section 15](#15-catalog-signature)) and verify it
   with the pinned key and the context `zaun/v1/registry-catalog` over the exact catalog
   bytes. On failure: `E-CATALOG-SIGNATURE`.
4. **Format.** Parse the JSON, at most 32 levels deep. Refuse a `spec` the client does not
   support (`E-CATALOG-SPEC`). Refuse a catalog whose `bots` are out of order or repeat an
   app id, or whose `latest` releases break the rules of [section 13](#13-the-catalog-catalogjson)
   (`E-CATALOG-INVALID`).
5. **Registry.** `registry.id` MUST equal the pinned key's id (`E-CATALOG-REGISTRY`).
6. **Lifetime.** Refuse when `expires <= issued_at` or `expires - issued_at` is more than 45
   days (`E-CATALOG-LIFETIME`).
7. **Clock.** Refuse when `issued_at` or `serial` is more than 86400 seconds ahead of the
   client's clock (`E-CATALOG-FUTURE`).
8. **Serial.** Refuse a `serial` lower than the stored one, or equal to it with a different
   `SHA3-256` (`E-CATALOG-SERIAL`). Otherwise, when it is higher, store `(serial, sha3)`.
9. **Expiry.** If the current time is at or after `expires`, the catalog has expired
   (`E-CATALOG-EXPIRED`). A client MUST refuse installs and updates from it. A host MAY offer
   an explicit operator override that prints the catalog's age. Browsing, advisories, yanks
   and `revoked_keys` from it still apply, with a visible warning.
10. **Release.** Pick the release: `latest.stable` by default, `latest.prerelease` on request.
    For any other version, fetch `history/<app_id>.json` (at most 16 MiB) next to the
    catalog. Its `SHA3-256` MUST equal `history.sha3` (`E-HISTORY-HASH`), and it MUST match
    the catalog entry as in [section 14](#14-history-files) (`E-CATALOG-INVALID`). Take the
    release from it.
11. **Refusals.** Refuse a release whose `key` is in this catalog's `revoked_keys`
    (`E-KEY-REVOKED`), whose `world` the client cannot run (`E-WORLD`), or whose manifest has
    members the client does not know. A yanked release is never picked as latest; a client
    installs one only when the version is named explicitly and the person confirms
    (`E-YANKED` otherwise). Show every advisory that covers the version and is not withdrawn.
12. **Package digest.** Download `url` ([section 17](#17-artifacts-and-downloads)), reading at
    most `size` bytes. Its size and `SHA3-256` MUST equal `size` and `sha3` (`E-DIGEST`).
13. **Package verification.** Run the host's own full package verification: parse the
    container, verify the signature (unsigned refused, whatever `allow_unsigned` says),
    check both hashes, check the manifest against the header. The header's `app_id` and
    `version`, the header hash, the manifest hash (`manifest_sha3`) and the signing key's id
    MUST equal the catalog release's. The grant review MUST show the package's own manifest.
    Then the host's normal install or update rules apply: the pinned publisher key on update,
    a strictly higher version, and the owner's review of what the manifest asks for. A
    release with `key_changed` is never an update: the host treats it as a new install.

Revoked keys apply per registry. A host refuses and flags a bot signed by a key in a
catalog's `revoked_keys` when the bot was installed from that registry. A revocation in
another configured registry's catalog is shown to the operator as a warning, not applied.

A host or CLI that keeps this state in a file uses JSON
`{"spec": 1, "registries": {"<registry id>": {"serial": <n>, "sha3": "<hex>"}}}`. A file that
cannot be read or parsed fails closed (`E-CATALOG-SERIAL`); it is never taken as empty.
Writers hold a lock while they read, change and write it, and replace the file atomically.
On Unix the file and its lock are created readable by their owner only (`0600`).
Under the lock, a write that would lower the stored serial, or store another `SHA3-256` for
the stored serial, is refused (`E-CATALOG-SERIAL`): another verifier accepted a newer
catalog meanwhile, or the registry signed two catalogs with one serial. The same serial
with the same hash is accepted.

If a client must forget its stored serial (for example after a registry rotates its key), it
needs an explicit operator action, such as a host command that resets the stored state for
one registry id. A client never resets it on its own.

The catalog adds checks before the package arrives. It never replaces the host's package
verification.

## 17. Artifacts and downloads

### Publisher uploads

- A release row's `url` MUST be a link whose host is in `policy.artifact_hosts`
  (`E-ARTIFACT-URL`).
- On `github.com`, the path MUST be `/<owner>/<repo>/releases/download/<tag>/<file>`, where
  `<owner>/<repo>` is the listing's `source.repo` (compared without regard to case).

### Fetching

Registry CI and clients fetch packages, catalogs, histories and proofs with the same rules:

- https only, for the first request and every redirect;
- at most 3 redirects. The first request goes to an artifact host (or the catalog URL's
  host); every redirect goes only to a host in the redirect list, never back to an artifact
  host (`E-REDIRECT`). A rename redirect inside `github.com` is therefore refused;
- every address a host name resolves to is checked before connecting, for the first request
  and every redirect: loopback, private, link-local, unique-local and other non-public
  addresses are refused, unless the client is configured for a private registry;
- through a proxy, the client resolves no host name itself: the proxy resolves and connects,
  so no address is checked and the host lists are what limit a fetch. A lookup on the client
  would tell its resolver which registry it uses. A proxy kind that needs names resolved on
  the client (`socks4://`, `socks5://`) is refused (`E-FETCH`); use `socks5h://`,
  `socks4a://` or an `http://` proxy;
- at most `policy.max_package_bytes` bytes (65 MiB by default) for CI, at most the release's
  `size` for clients, counted after any content decoding;
- a connect timeout of 10 seconds, and a whole-request timeout of 60 seconds for catalogs,
  histories and proofs and 600 seconds for packages, for each request of a redirect chain
  (so a chain of 4 requests is bounded by 4 times that);
- no cookies and no credentials;
- in registry CI, any failure or timeout fails the check (`E-FETCH`). It never passes.

The default redirect hosts are `objects.githubusercontent.com` and
`release-assets.githubusercontent.com`. A client takes the artifact and redirect hosts of a
catalog's releases from that catalog's `registry.artifact_hosts` and
`registry.redirect_hosts`. A client MAY narrow them in its own configuration.

### Re-hosting

After a change is merged, the publish workflow:

1. fetches the publisher's file, verifies it again, and checks that its size, `SHA3-256` and
   header hash equal the merged row's `size`, `sha3` and `header_hash`;
2. creates a draft release on the registry's own repository, tag `<app_id>@<version>`;
3. uploads the asset `<app_id>-<version>.zbot`;
4. publishes the release, which locks the tag and asset;
5. downloads the asset again and checks its size, `SHA3-256`, header hash and package
   signature against the merged row.

A mismatch at step 1 or 5 stops publishing that release. Only a release that passed step 5
appears in the catalog. Its `url` is the registry's copy. Before signing, the workflow also
validates the whole default branch, and compares it with the previously published catalog
and history files: a release row may not disappear or change, except to become yanked, and
a published release keeps its `url`: a build that would name its copy at another address
(another asset base) is refused (`E-APPEND-ONLY`). A
release that was published and fails to build again (for example because its copy cannot
be fetched) stops publishing, and so does a published bot directory that is gone: a bot
leaves the catalog only when an advisory delists it.

A release row that was never published is **accepted** only when its key is not in
`revoked_keys` and is listed by the bot's publisher file as `active` or `retired`, or is the
key of an earlier published or accepted row of the bot. When such a row's key is not
accepted, or the row fails at step 1 or when the catalog is built (its file cannot be
fetched, does not match its row, does not verify, or names a world that is not supported),
the row is left out with a warning. The rest of
the registry is still staged, built and signed, and the row is tried again on the next run.
The publish workflow then fails the run, naming each row it left out, once the rest is
deployed: a run that succeeds published every merged row.
So one publisher who deletes or replaces an upload, or whose key is revoked, cannot hold up
every other release or the scheduled re-sign. A published row is never left out this way.

The very first build of a registry has no live catalog to compare with. `zreg build
--first-build` skips that comparison only after it asks the registry's `catalog_url`: any
file served there refuses the build (`E-APPEND-ONLY`), and any answer other than "not
found" (HTTP 404) refuses it too (`E-FETCH`). Every other build needs the live catalog.

## 18. `update_url`

A manifest's `update_url`, when set, is the URL of a registry's `catalog.json`. There is no
second format. A host looks up its own `app_id` in that catalog.

A host uses `update_url` only when it equals the catalog URL of a registry the operator
configured, and then verifies that catalog with that registry's pinned key, as in
[section 16](#16-client-verification). Any other value is shown to the operator and never
fetched. An `update_url` never adds trust. A newer release found there is an update only
under the host's normal rules, including the pinned publisher key.

## 19. Install links

The marketplace links to the Zaun app with:

```
<app origin>/install-bot?registry=<registry id>&app_id=<app_id>&version=<version>
```

`version` is optional; without it the app offers `latest.stable`.

**Every parameter is a hint.** The app MUST:

- look up `registry` among the registries it already pins (built in, or added by the person
  in the app's settings). An unknown registry causes no fetch. The app MAY offer its "add
  registry" step instead: the person supplies the catalog URL and public key, the app shows
  the key fingerprint, compares the key's id with the link's `registry`, and adds nothing
  until the person confirms;
- fetch and verify that registry's catalog ([section 16](#16-client-verification));
- take the package URL, `SHA3-256`, size and requested grants from the verified catalog,
  never from the link. If it falls back to a file chooser, it checks the chosen file against
  the same `SHA3-256`;
- show the owner's normal review of what the bot asks for, from the package's own manifest,
  before anything is installed.

## 20. Trust signals

A client shows each trust signal on its own. None is merged into a single "verified" mark,
and no mark means "safe". The signals are:

- **Integrity**: the file's `SHA3-256` equals the one in the verified catalog.
- **Publisher signature**: the package signature verifies with the release's key, which
  registry CI matched to a key of the publisher.
- **GitHub-linked publisher**: the publisher's maintainers, by numeric account id, with
  their last-known logins.
- **Namespace verified**: the `app_id` sits under a namespace in the publisher's
  `verified_namespaces`.
- **Build provenance**: the registry verified a build attestation from `source.repo`.
- **Source available**: a source repository and a pinned commit are listed.
- **Community reviewed**: the catalog was signed by the pinned community registry key.
- **Official**: the catalog was signed by the pinned official registry key.
- **Reproducible build**: reserved; not defined in version 1.

[`trust-signals.md`](trust-signals.md) defines how each is derived, what it does not mean,
and how a client presents it. The Official and Community marks come **only** from which
pinned key signed the catalog. A third-party registry can never show Official.

## 21. Compatibility

A package names one WIT world, `zaun:bot/bot@<version>`. There are two kinds:

- **0.x worlds** (`0.1.0` to `0.6.0`) are frozen: no new 0.x world is made. The header MUST
  name one of the protocol's supported 0.x worlds, and when the component imports `zaun:bot`
  interfaces of one version at its top level, the header MUST name that version. A host
  picks its bindings for a 0.x bot by the header.
- **From 1.0, one world per major version grows additively**: a minor adds functions,
  interfaces and types, never changes one. The header names `1.m.0`, the oldest 1.x world that
  has every item the component imports: the bot's minimum host. Every `zaun:bot` interface the
  component imports MUST be `@1.n.p` with `n ≥ m` (the version it was built against), and the
  header MUST NOT name a patch or a pre-release. No list of minors is kept: a 1.x minor no
  registry has seen is accepted.
- Any other major is refused until a zreg that knows it.

A host runs a 0.x package when the world is in its supported list, and a `1.m.0` package when
it runs `1.N.0` with `N ≥ m` (hosts report their worlds in `bot.list`). A client shows "works
with this host" only then, and otherwise installs the newest release the host runs, or says
which zaun-host is needed. [integration.md](integration.md#compatibility-of-hosts-and-bot-worlds)
lists which host versions run which worlds.

## 22. Limits

Text lengths count Unicode scalar values. Sizes are bytes. `crates/zaun-registry/src/spec/limits.rs`
holds every number in this table, and a test checks that the two agree.

| What | Limit |
|---|---|
| `.zbot` file | 65 MiB |
| `app_id`, namespace | 3–64 bytes |
| version | at most 64 bytes |
| registry name, publisher name | 1–64 |
| publisher description | 280 |
| handle | 1–39 bytes |
| maintainers per publisher | 1–16 |
| namespaces per publisher | 0–8 |
| keys per publisher | 1–16 |
| summary | 1–140 |
| categories | 1–3 |
| tags | 8 |
| screenshots | 8 |
| screenshot alt text | 1–200 |
| declared commands | 100 |
| options per declared command | 25 |
| declared command description | 1–100 |
| `why` entries | 64 |
| `why` text | 1–300 |
| previews per listing | 4 |
| icon | 256 KiB |
| screenshot or preview picture | 1 MiB |
| picture path | 128 bytes |
| changelog | 4000 |
| yank reason | 1–200 |
| releases per bot | 1000 |
| advisory summary | 1–200 |
| advisory details | 8000 |
| advisory affected entries | 32 |
| advisory references | 16 |
| keys one advisory revokes | 16 |
| collection title | 1–60 |
| collection description | 280 |
| bots per collection | 1–48 |
| preview title | 1–80 |
| preview steps | 1–40 |
| preview input text | 400 |
| link | 2048 bytes |
| hosts in a policy list | 8 |
| TOML file | 64 KiB |
| preview file | 64 KiB |
| README | 256 KiB |
| `catalog.json` a client reads | 16 MiB |
| `catalog.json` size at which the builder warns | 8 MiB |
| history file a client reads | 16 MiB |
| catalog passed to a host as a badge source | 8 MiB |
| JSON nesting depth | 32 |
| Markdown nesting depth rendered | 32 |
| namespace proof file read | 4 KiB |
| redirects per download | 3 |
| catalog lifetime | 30 days by default, at most 45 |
| clock skew a client allows | 1 day |

Icons are square, 64–1024 px. Screenshot and preview pictures are at most 2560 px on each
side. Message, embed and component limits inside previews are the Zaun message wire limits.
A registry MAY set lower limits in its own policy. It MUST NOT accept higher ones.

## 23. Error codes

Registry tools report each finding with a stable code, a message and a hint. Every code is an
error that blocks the change or the client action, except the warning uses listed after the
table.

| Code | Meaning |
|---|---|
| `E-PARSE` | not valid TOML or JSON, or does not match its format |
| `E-LIMIT` | a file, text, list or nesting depth is over a limit |
| `E-NAMESPACE` | the `app_id` is not under a namespace the publisher holds, or a namespace claim is malformed |
| `E-NAMESPACE-PROOF` | a domain proof is missing, failed to fetch, or does not list a proven key of the publisher |
| `E-NAMESPACE-TAKEN` | another publisher holds the namespace or one overlapping it |
| `E-RESERVED` | a reserved namespace outside the official registry |
| `E-RESERVED-WORD` | "Zaun" or "Official" in a name without a maintainer override |
| `E-OFFICIAL-CONFLICT` | the `app_id` is in the official catalog |
| `E-OWNERSHIP` | the author may not change these files |
| `E-PR-SHAPE` | more than one bot, or a path outside the allowlist, in one change |
| `E-PROTECTED-PATH` | a maintainer-only path was changed, or something was deleted |
| `E-PATH` | a path is a link, a submodule, an LFS pointer, not ASCII, or collides with another |
| `E-LABEL-ACTOR` | a gating label does not count: its actor is not a registry maintainer, is the author, has not approved the head commit, or could not be checked, or it was applied before the last push |
| `E-MAINTAINER` | a maintainer's login is not its account's current login, or the account did not consent |
| `E-APPEND-ONLY` | a merged release row was edited or removed |
| `E-VERSION` | an invalid version, or not the package's |
| `E-VERSION-ORDER` | a version not higher than earlier ones, or repeated |
| `E-CHANNEL` | `channel` is not the one the version implies |
| `E-ARTIFACT-URL` | the release URL is not allowed |
| `E-REDIRECT` | a download was redirected to a host that is not allowed |
| `E-FETCH` | a download failed or timed out |
| `E-DIGEST` | size or `SHA3-256` differs |
| `E-PACKAGE` | the package is malformed or its hashes do not match |
| `E-UNSIGNED` | the package is unsigned |
| `E-SIGNATURE` | the package signature does not verify |
| `E-KEY-UNKNOWN` | the signing key is not an active key of the publisher on base |
| `E-KEY-REVOKED` | the signing key is revoked |
| `E-KEY-CHANGED` | the signing key differs from earlier releases |
| `E-KEY-DUPLICATE` | the key id is another publisher's proven key, or a registry key |
| `E-KEY-FILE` | a key file or signing-key variable is malformed, fails its checksum, is the wrong kind, or is readable by others, or a registry file holds a secret key ([section 27](#27-key-files)) |
| `E-SOURCE-REPO` | the source repository id differs from earlier releases or from the API |
| `E-WORLD` | the world is not supported, or is not the world the component imports |
| `E-MANIFEST` | the manifest fails the host's validation, or has members the host does not define |
| `E-WASM` | the component is not valid WebAssembly |
| `E-MEDIA` | a picture is not an accepted image |
| `E-LINK` | a link is not allowed |
| `E-CONFUSABLE` | a name looks like another publisher's existing name, without a maintainer override |
| `E-PREVIEW` | a preview is invalid |
| `E-README` | the README is missing, too large, not UTF-8, or holds a bidirectional control |
| `E-LICENSE` | the licence is not a valid SPDX expression |
| `E-CATALOG-SIGNATURE` | the catalog signature does not verify against the pinned key |
| `E-CATALOG-SERIAL` | the catalog serial is lower than one accepted before, or equal with other bytes |
| `E-CATALOG-EXPIRED` | the catalog has expired; installs and updates are refused |
| `E-CATALOG-FUTURE` | `issued_at` or `serial` is more than a day ahead of the client's clock |
| `E-CATALOG-LIFETIME` | the catalog's lifetime is empty or longer than 45 days |
| `E-CATALOG-SPEC` | the catalog's or history's `spec` is not supported |
| `E-CATALOG-INVALID` | the catalog or a history file is inconsistent |
| `E-CATALOG-REGISTRY` | the catalog's registry id is not the pinned key's |
| `E-HISTORY-HASH` | a history file does not match its hash in the catalog |
| `E-YANKED` | a yanked release was asked for without naming and confirming it |

Warnings, which never block:

- `E-LIMIT`: `catalog.json` is over 8 MiB ([section 26](#26-decisions)).
- `E-MEDIA`: a file in a bot directory that nothing names, so it is never published.
- `E-MANIFEST`: a `why` key for something the release does not ask for.
- `E-KEY-DUPLICATE`: a key id listed by several publishers that has signed nothing.
- `E-NAMESPACE-TAKEN`: a claim that is not held overlaps another publisher's claim.
- `E-RESERVED-WORD` and `E-CONFUSABLE` in whole-repository validation, since a maintainer
  may have overridden them; a change that introduces the name gets the error.
- `E-NAMESPACE-PROOF`: a domain proof that fails when the catalog is built.
- `E-KEY-UNKNOWN`: an advisory names a key no publisher of this registry lists.
- `E-PROTECTED-PATH`: a published bot directory is gone and an advisory delists the bot.
- `E-DIGEST` or `E-FETCH`: the previous release's file could not be verified for the review.
- `E-PARSE`: a collection names a bot the catalog does not list; it is left out.
- `E-LINK`: a README link that is not an `https://` link (relative, `#anchor`, `http:`,
  `mailto:`); the marketplace shows it as plain text.
- `E-README`: a README whose quotes and lists nest deeper than the Markdown depth limit.
- `E-README` or `E-LINK`, in the publish run, for a README the catalog published last lists
  unchanged ([section 25](#readme)).
- Any code, when staging or building the catalog, for a release row that was never
  published and is left out ([section 17](#17-artifacts-and-downloads)), including
  `E-KEY-UNKNOWN` for a key that is not accepted. The same failure of a published release
  is an error.

Codes also cover these cases, beyond the wording of the table:

- `E-PARSE`: a file that exists on base but does not parse there, a missing listing or
  releases file, a listing naming a missing publisher, a collection naming a missing bot,
  and a change refused while a publisher file on base does not parse
  ([section 24](#24-authorization)).
- `E-PATH`: a file the registry layout does not allow.
- `E-APPEND-ONLY`: a removed or backward key row, a published release or bot that is
  missing from a new build, a published release whose `url` a new build would change, and a
  first build when a file is already served at `catalog_url`.
- `E-DIGEST`: a row's key or header hash that is not the package's.
- `E-FETCH`: the official catalog or a previous history was not given to the tool, and a
  first build that cannot tell whether a catalog is already served.
- `E-CATALOG-EXPIRED`: the official catalog given to registry CI has expired.
- `E-CATALOG-SERIAL`: the stored serial state cannot be read, or a write would lower the
  stored serial or give it another hash.
- `E-CATALOG-FUTURE`: no current time is available.
- `E-KEY-FILE`: a malformed pinned key, a key of the wrong kind given to a signing
  function, a failure of the random generator, and any file registry tools read from the
  registry repository that holds the first line of a secret key file. That key counts as
  leaked: remove the file, revoke the key and make a new one.
- `E-README`: a README that is not UTF-8 or holds a bidirectional embedding, override or
  isolate control.
- `E-LINK`: an `https://` link in a README that breaks the link rules.
- `E-FETCH`: a proxy that needs host names resolved on the client.

The Zaun app adds three codes of its own for its install link: `E-NOT-LISTED`,
`E-REGISTRY-UNCONFIGURED` and `E-SOURCE-UPLOAD`. Registry tools never report them;
[integration.md](integration.md#6-the-apps-install-link) defines them.

## 24. Authorization

Registry CI decides who may make a change. It reads registry maintainers, publisher files,
keys and namespaces **from base only**, never from the change. It identifies the author by
the numeric `pull_request.user.id` of the event, never by login.

### Paths

A change from an author who is not a registry maintainer may add or change files only under
exactly one `bots/<app_id>/` directory and that bot's `publishers/<handle>.toml`, or only one
publisher file. Every other path is refused (`E-PR-SHAPE`), except the maintainer-only paths
below (`E-PROTECTED-PATH`). This is an allowlist: a path is refused unless it matches.

Only registry maintainers may delete anything: a bot directory, a publisher file, a release
row, a file under a bot, or any file outside `bots/` and `publishers/` (`E-PROTECTED-PATH`).
Only they change `registry.toml`, `advisories/`, `collections/` and repository
configuration: any path whose first segment starts with `.`, such as `.github/`. A published
bot directory is never deleted, even by them: the publish workflow refuses to continue. To
remove a published bot, they delist it with an advisory.

A file that exists on base but does not parse there decides nothing about who may change
it. A broken publisher file, `listing.toml` or `releases.toml` is repaired only by a change
whose author is a registry maintainer. `maintainer-override` is not enough: base cannot say
who owns the file, a repaired publisher file could add maintainers without their consent,
and a repaired listing would take its publisher from the change itself. Any other change to
a broken file is refused (`E-PARSE`). A repair is checked as if the file were new: every
release row in it is checked as a new row, and every maintainer and GitHub namespace in a
publisher file is checked again. The other rules still apply to the repair, so a registry
maintainer who is not a maintainer of the publisher also needs a second registry
maintainer's `maintainer-override`.

While any publisher file on base does not parse, nobody can tell which keys and namespaces
that publisher holds. Until a registry maintainer repairs it, a change whose author is not a
registry maintainer is refused (`E-PARSE`) when it adds a key row or a namespace claim to a
publisher file (so every new publisher file), or adds a release row to a bot whose `app_id`
is not under `io.github.`. `maintainer-override` does not lift this.

The change is read as data, never executed. Registry CI refuses (`E-PATH`) a change that
contains a symbolic link, a submodule, a Git LFS pointer or any file that is not a regular
file, or a path that is absolute, contains `..`, is not ASCII, or equals another path when
both are lower-cased. It never follows links. A picture or preview path resolves only inside
the bot's own directory.

### Bots

- **A change to an existing bot** (`listing.toml`, `releases.toml`, README, pictures,
  previews) needs an author who is a maintainer, on base, of the publisher that
  `listing.publisher` names on base (`E-OWNERSHIP`).
- **A new bot** needs an author who is a maintainer, on base, of a publisher that holds a
  namespace covering the `app_id`, or that holds it by the proof in this change
  ([section 6](#6-names-and-namespaces)).
- **Changing `listing.publisher`** is a transfer. Only a registry maintainer may make it, or
  approve it with `maintainer-override`.

### Publishers

- **A new publisher file** MUST list the author as a maintainer. Its keys are not yet proven
  and sign nothing in this change.
- **A change to an existing publisher file** needs an author who is a maintainer of it on
  base, or a registry maintainer's `maintainer-override`.
- **Adding a maintainer** other than the author needs that account's GitHub review approving
  the change, or `maintainer-override` (`E-MAINTAINER`).
- **Removing a namespace claim** that a listed bot's `app_id` sits under needs a registry
  maintainer, so that no one else can claim it while the bot is listed.
- A key's status only moves forward; key rows and maintainers' `github_id`s are never edited
  in place.

### Labels

The labels `maintainer-override` and `key-transition` are gating labels. Registry CI counts
one only when all of these hold, and otherwise refuses it (`E-LABEL-ACTOR`):

- the account that last applied it is a registry maintainer;
- that account is not the change's author. GitHub never counts an author's approval of
  their own change, so a change a registry maintainer opens needs a second one for any
  gating label;
- that account's latest deciding review (approved, changes requested or dismissed) approves
  the head commit under review;
- when the time the head commit was pushed is known, the label was last applied strictly
  after it. A label whose time is not known then does not count.

Registry CI asks the GitHub API who last applied each label and when (the latest `labeled`
event for its name), whether that account holds the triage role or higher on the
repository, and which commit each review approved. It fails closed when any answer is
missing. Only registry maintainers hold triage rights or higher on the repository. The push
time is GitHub's own time from the event, never a commit date: `pull_request.updated_at` of
an `opened`, `synchronize` or `reopened` event. Other events do not carry it, and then the
approval of the head commit alone binds the label to the reviewed commits.

So a registry maintainer reviews the latest commits, approves, then applies the label.
After a new push the old approval no longer counts: they review the new commits, approve
again and apply the label again. An approval alone does not start validation.

One gap remains. After a push and a new approval, a label applied before the push counts
again, without being applied again, on an event that carries no push time (such as
`edited`). Approving the new commits is the maintainer's own decision, so this is accepted
([section 26](#26-decisions)).

`key-transition` also needs an author who is a base maintainer of the publisher. A release
it lets through is marked `key_changed`.

### Review

Registry CI also writes a review report for each change. It is data, never Markdown: the
review comment is rendered from it with every value escaped again. It names the bot and its
publisher, each new release with what it asks for compared with the previous release, the
publisher files the change touches (`publisher_files`), and each ownership change in
them: a namespace claimed or removed, a maintainer added or removed, a key added or removed,
and a key whose status changed.

From the report, registry CI sets three informational labels and removes them when they no
longer apply. They gate nothing.

- `expands-permissions`: a new release asks for more than the previous one, the previous
  one could not be verified, or a release with no earlier one to compare with (a new bot's
  first, or any release of a bot whose `releases.toml` does not parse on base) asks for
  anything.
- `new-publisher`: the change adds a publisher file.
- `new-bot`: the bot's directory does not exist on base. A repaired listing is not a new
  bot.

### Network checks

Registry CI checks through the network: the artifact, the official catalog (community
profile, which MUST be current: an expired one is refused, `E-CATALOG-EXPIRED`), domain
proofs, maintainer logins, label actors and times, reviews, and repository ids. Any
failure or timeout of any of these fails the change (`E-FETCH` or the specific code). It
never passes.

## 25. Text, links and Markdown

### Text

Every free-text field of every file is one of three kinds:

- **Name**: names and titles (publisher name, registry name, collection title). One line.
- **Text**: one line of prose (summary, descriptions, alt text, yank reason, preview text).
- **Markdown**: several lines (changelog, advisory details, preview message content).

All three MUST be in Unicode NFC, within their length in scalar values, and free of control
characters, bidirectional controls, private-use characters, line or paragraph separators and
invisible (default-ignorable) characters. A name or a line of text MUST NOT start or end with
white space. Markdown may hold line breaks and tabs. Text and Markdown may hold the joiners
U+200C and U+200D and the variation selectors U+FE0E and U+FE0F, because scripts and emoji
need them; a name may not.

A bot name, publisher name or handle whose Unicode confusable skeleton (UTS #39) equals that
of another publisher's entry in the official or community catalog is refused
(`E-CONFUSABLE`) unless a registry maintainer applies `maintainer-override`. Case never
tells names apart: a name is compared by the skeleton of its lower-case form and by the
skeleton of its own skeleton in lower case, and two names look alike when any of these are
equal. So `PING`, `Ping` and a Cyrillic `Рing` look alike, and so do `AIice` and `alice`.

### Links

A link is an absolute `https://` URL of printable ASCII, at most 2048 bytes. Its host is a
host name ([section 3](#3-registry-identity-registrytoml)): no IP address, no `localhost`, no
user name or password, no port. It contains no backslash and no white space; anything else
is percent-encoded. The host a standard URL parser reads MUST equal the host as written.

A marketplace renders links with `rel="noopener nofollow ugc"` and shows the destination
host next to the link text.

### Restricted Markdown

Changelogs, advisory details, and preview message content, embed descriptions, field values
and text displays use **restricted Markdown**: the Zaun chat Markdown subset, with:

- no raw HTML;
- no images: an image is shown as its text;
- links shown as text plus the destination host, following the link rules; a client MAY make
  them clickable only outside previews;
- quotes and lists nested deeper than the Markdown depth limit shown as plain text;
- nothing fetched while rendering.

### README

A README is CommonMark rendered with raw HTML removed and an allowlist sanitizer. Images load
only from files in the bot's own directory, rewritten to the marketplace's own paths; remote
images are dropped. Heading ids get a fixed prefix. Bidirectional embedding, override and
isolate controls (U+202A to U+202E, U+2066 to U+2069) are removed. A link that follows the
link rules is a link; any other link is shown as plain text. Quotes and lists nested deeper
than the Markdown depth limit ([section 22](#22-limits)) are shown as plain text.

Registry CI checks a README the same way. It MUST be UTF-8 (`E-README`). It MUST NOT hold
those bidirectional controls, since they can make a link's host read backwards
(`E-README`); the marks U+200E and U+200F, which right-to-left text needs, are allowed. An
`https://` link MUST follow the link rules (`E-LINK`). Any other link, and nesting beyond
the depth limit, is a warning.

A pull request check reports these findings for every README the change adds or changes. The
publish run checks every README of the default branch against the catalog it published last:
a README that catalog lists with the same `SHA3-256` was checked when it merged, so its
findings are warnings there. A newer, stricter registry tool therefore cannot stop the
scheduled re-sign of listings already published; the README's next change must meet the
rules. A README that is new or changed since the last catalog is checked in full.

## 26. Decisions

These choices were made where the security requirements left room, or where this
specification departs from them.

- **Catalog size: keep the 16 MiB cap; sharding is the growth path.** A script that wrote
  the shapes of [section 13](#13-the-catalog-catalogjson) produced a catalog of 5,000 bots
  from 2,500 publishers, each with a full listing and one stable release with a mid-sized
  manifest, of about 15.5 MiB of compact JSON, about 3.2 KB per bot. Pre-releases and longer
  listings make it larger. The client cap stays at 16 MiB. The catalog builder warns when
  `catalog.json` is over 8 MiB. Sharding, a catalog split into parts, is the documented
  growth path for `spec` version 2, and a catalog over 8 MiB is its trigger. The builder
  refuses to write a catalog over 16 MiB.

- **Whole-repository errors a change brings in block it.** PR validation runs
  whole-repository validation on base and on the merged result, and reports every error that
  is new in the result, whatever file it sits in. So a change that passes never breaks
  validation of the default branch, and the publish workflow never stalls on it.
- **Held, not claimed.** Ownership of a namespace comes from what CI accepted: the recorded
  `github_id` of a GitHub namespace, or a merged release under a domain namespace. A claim
  that is not held is only a warning, so a squatter's claim never blocks the real owner.
- **An expired official catalog is refused in CI.** CI keeps no stored serial, so the
  catalog's expiry is what bounds the replay of an old official catalog that hides app ids
  added since.
- **Published bots leave only by advisory.** Deleting a published bot directory would drop
  its history from the signed catalog, which SEC-17 forbids. A delisting advisory keeps the
  record.
- **The previous release is checked against its row.** A publisher can replace or delete
  the file at a release URL after merge. The review never trusts it unless it is the merged
  file, and an unknown comparison counts as widening.
- **Per-request timeouts.** The fetch timeouts apply to each request of a redirect chain.
  Time is read only through the clock seam, which has no monotonic clock, and the chain is
  at most 4 requests.
- **Public Suffix List not yet embedded.** No suffix-list crate is vendored for the offline
  build. The built-in list stays the only automated check until one is added and
  licence-checked.

- **Proving a key at first use, not when it is added.** Possession is shown by the first
  release a key signs, which the registry verifies anyway. A key that is not proven reserves
  nothing and counts for nothing. This avoids a second signed object and a second signing
  context, at the cost of a new publisher needing two changes (keys, then first release).
- **A failed domain proof** blocks a release in review but only drops the signal when the
  catalog is built, so one lapsed domain never stops a registry from publishing.
- **Revocations stay inside their registry.** A host applies a catalog's `revoked_keys` only
  to bots installed from that registry, and shows other registries' revocations as warnings.
  Otherwise any configured registry could disable another registry's publishers.
- **`issued_at`** replaces the earlier `generated_at`. `serial` is in seconds, so the same
  one-day clock bound applies to both.
- **One set of size limits.** Where the specification and the threat model disagreed, the
  threat model's values were taken: catalog and history 16 MiB, README 256 KiB, proof 4 KiB,
  3 redirects. `limits.rs` now holds them all.
- **Yanked releases** may be installed only when named and confirmed, matching the host's
  operator-first model.
- **Joiners in prose.** Text and Markdown keep ZWNJ, ZWJ and the emoji variation selectors.
  Refusing them would break several scripts and emoji. Names refuse them, and the confusable
  check covers names.
- **Host names only, no ports.** Links and policy hosts never name an IP address or a
  single-label host, and links never carry a port, not even `:443`, so a host is written one
  way only. A private registry on an internal network uses a DNS name with at least one dot. The
  separate rule against private addresses at connect time (section 17) is what a private
  registry's clients relax.
- **Manifest kept as JSON.** The catalog stores the package's manifest JSON so no member is
  dropped, and clients that do not know a member do not offer that release.
- **Schemas are published under a fixed `$id`** at the repository's raw URL. Definitions are
  repeated in each schema file rather than shared across files; all are generated and checked
  to be current, so the copies cannot drift.

- **Gating labels are bound by the applier's approval.** GitHub's review records the commit
  it approved, so requiring the label's actor to approve the head commit binds the label on
  every event. The push time is used as well when the event gives it. The author may not
  apply a gating label, because their own approval never counts. After a new push and a new
  approval, an older label counts again on an event without a push time; re-approving is
  the maintainer's decision, so this was accepted rather than asking for the label again.
- **The header names the world the component imports.** A host picks bindings by the
  header, so a mismatch is refused. A component that imports no `zaun:bot` interface, or
  several versions, is not compared.
- **A secret key in a registry file is refused everywhere.** Any file holding the first line
  of a secret key file is refused before its path or format is checked, and the message
  never quotes it. Once a key is in a pull request it is public, so the hint says to revoke
  it.
- **Compressed PNG text is refused, colour profiles are not.** The markup scan does not
  inflate data, so compressed text could hide markup from it and is refused. A colour
  profile is allowed unscanned; the marketplace's re-encoding of every picture is the
  second line.
- **Unpublished releases that fail are left out, not fatal.** A publisher can delete or
  replace an upload, or have a key revoked, after merge. Failing the whole build would let
  one publisher stop every release and the scheduled re-sign, so the row is left out with a
  warning and tried again next run. A published release that fails still stops publishing
  (SEC-17).
- **A first build proves that nothing is live.** `--first-build` skips the comparison with
  the live catalog, so it refuses unless `catalog_url` answers "not found". An unclear answer
  refuses too.
- **A broken publisher file freezes ownership changes.** While one does not parse, the
  registry cannot know which keys and namespaces it holds, so non-maintainer changes that add
  keys, claims or domain-namespace releases wait for its repair. Its repair needs a registry
  maintainer as author, not an override, because a repaired file could add maintainers who
  never consented. A broken listing or releases file needs one too: under an override alone,
  the repaired listing would name its own publisher.

## 27. Key files

Publishers (`zbot`) and registry operators (`zreg`) keep secret keys in the same file format.
A key has a **kind**: `publisher` keys sign packages (context `zaun/v1/bot-package`) and
`registry` keys sign catalogs (context `zaun/v1/registry-catalog`). A tool that needs one kind
MUST refuse a key of the other kind (`E-KEY-FILE`).

### Secret key file

UTF-8 text, at most 4096 bytes, six lines:

```
-----BEGIN ZAUN SECRET KEY-----
Kind: publisher
Key-Id: <key id, 43 base64url characters>
<secret key, 86 base64url characters>
Checksum: <16 lowercase hex digits>
-----END ZAUN SECRET KEY-----
```

- The secret key is the protocol's 64-byte composite secret key (the ML-DSA-65 seed, then the
  Ed25519 secret key), in base64url without padding.
- `Key-Id` is the key id of the matching public key. A reader derives the public key and
  refuses the file when the id differs.
- `Checksum` is the first 8 bytes of `SHA3-256("zaun/secret-key-file/v1" ‖ 0x00 ‖ kind ‖ 0x00 ‖
  secret key)`, where `kind` is the ASCII of the `Kind` value. It finds a damaged, cut or
  edited key. It is not a signature.
- A reader ignores CR, spaces and tabs at the end of a line, and blank lines before and after
  the armor. Anything else that differs is refused. An error never quotes the file.
- A writer creates the file with mode 0600 and never replaces an existing file. On Unix, a
  reader refuses a file that group or others may read or write.
- In CI, the whole text is passed in an environment variable: `ZBOT_SIGNING_KEY` for a
  publisher key, `ZREG_SIGNING_KEY` for a registry key. Tools never print or log it, and
  never take a key on the command line.

### Public key file

The `.pub` file, written next to the secret key file with `.pub` appended to its name, is TOML
that refuses unknown fields:

```toml
# Zaun publisher key. Share this file; keep the secret key private.
kind = "publisher"
id = "<key id>"
key = "<1985-byte public key, base64url without padding>"
```

A reader refuses a file whose `id` is not the key id of `key` (`E-KEY-FILE`). For a publisher
key, `id` is what a publisher file lists under `keys`; for a registry key, `key` is the
`key` of `registry.toml` and `id` is the registry id.
