# Trust signals

Version 1. Status: draft. Part of the [registry specification](registry-spec.md).

A trust signal is one fact a client can check about a bot release. Each signal answers one
narrow question. None of them, alone or together, means a bot is safe. A bot runs in a
sandbox with only the grants its owner approves; the signals help people decide what to
approve.

## Rules for every client

- Show each signal **on its own**, with its own name. Never merge signals into one "verified"
  or "trusted" mark, and never compute a score from them.
- Show a signal only when the client derived it itself, as described below. A field in a
  manifest, a listing, a README or a link never sets a signal.
- Every mark links to an explanation that says plainly that no mark means "safe".
- A missing signal is shown as missing ("No build provenance"), not hidden, when the client
  shows the signal list at all.
- Text first: a mark has a text label, and colour is never the only cue.

## The signals

### Integrity

- **Derived from**: the `SHA3-256` and size of the downloaded `.zbot` file equal `sha3` and
  `size` of the release in a verified catalog.
- **Required**: a client never installs a file that fails it.
- **Does not mean**: the bot is safe or does what it says. It only means the file is the one
  the registry listed.
- **Present as**: part of the install step ("File checked"), not a badge.

### Publisher signature

- **Derived from**: the package signature verifies under the host's package rules, and the
  signing key's id is the release's `key`, which registry CI matched to an active key in the
  publisher's file. Registry CI accepts a key id for one publisher only. The first release a
  key signs proves its holder has the secret key; listing a key id proves nothing.
- **Required**: registries refuse unsigned packages.
- **Does not mean**: the publisher is who they claim to be in the real world, or that their
  key is still safe. A revoked key is listed in the catalog's `revoked_keys`. A release
  marked `key_changed` was signed with a new key after a maintainer-approved key transition;
  say so next to the signal.
- **Present as**: "Signed by ⟨publisher name⟩ · key ⟨first 8 characters of the key id⟩".

### GitHub-linked publisher

- **Derived from**: the publisher file's `maintainers`. Registry CI checks that the author of
  each change is one of them, by numeric GitHub account id. It checks through the GitHub API
  that each login is its account's current login when the row is added or changed, and an
  added account must approve the change itself.
- **Does not mean**: GitHub or anyone else vouches for the person. Logins can be renamed; the
  numeric id is what is checked, and a login is only the last-known name.
- **Present as**: the last-known logins, like "Maintained by @alice", linked by account id
  where the client can.

### Namespace verified

- **Derived from**: the `app_id` sits under a namespace in the catalog publisher's
  `verified_namespaces`. An `io.github.<login>` namespace is proved by the account that
  claimed it: the change's author, whose current login was `<login>` at the time. The
  catalog records that account's `github_id`. A domain namespace is proved by
  `https://<domain>/.well-known/zaun-publisher.txt` listing a proven key of the publisher,
  checked by registry CI when a release is added and again when the catalog is built.
- **Does not mean**: the domain's owner is trustworthy, or that the bot is affiliated with any
  organisation the name suggests.
- **Present as**: "Namespace verified: example.org", or for a GitHub namespace "Namespace
  verified: GitHub account ⟨github_id⟩", with the login as last known ("@alice").

### Build provenance

- **Derived from**: the release's `provenance`: a GitHub artifact attestation, made by a
  workflow in the listing's `source.repo`, whose subject is the `SHA-256` of the component
  bytes. Registry CI verified it.
- **Optional**.
- **Does not mean**: the source code is safe, or that the build is reproducible. It means the
  component came out of that repository's workflow.
- **Present as**: "Built by ⟨owner/repo⟩ ⟨workflow⟩", with a link to the commit.

### Source available

- **Derived from**: the release's `source`: a repository URL and the full commit id the
  package was built from.
- **Does not mean**: anyone has read the source, that it matches the package (that is Build
  provenance), or that the bot is safe. Without build provenance, the listed commit is the
  publisher's claim.
- **Present as**: "Source: ⟨owner/repo⟩ at ⟨short commit⟩", with a link to the commit.

### Community reviewed

- **Derived from**: the catalog was signed by the community registry key **pinned in the
  client**.
- **Does not mean**: a security audit. A maintainer reviewed the change, its permission
  delta and its source link before merging. Reviews miss things.
- **Present as**: the Community mark.

### Official

- **Derived from**: the catalog was signed by the official registry key **pinned in the
  client**. Nothing else sets it: not the catalog's `profile`, not a reserved namespace,
  not any manifest or listing field.
- **Does not mean**: the bot cannot misbehave. It means the Zaun project publishes it.
- **Present as**: the Official mark.

### Reproducible build

- **Reserved.** Version 1 defines no way to derive it. Clients MUST NOT show it.

## Where a bot came from

The origin decides the Official and Community marks. A client computes it from the key that
signed the catalog it used:

| Origin | When | Mark |
|---|---|---|
| `official` | the pinned official registry key | Official |
| `community` | the pinned community registry key | Community |
| `third_party` | another key the person or operator added | "From key ⟨first 8 characters of the registry id⟩ · “⟨name⟩”" |
| `direct` | no verified catalog: a file or a bare URL | no mark |

- A third-party registry can never show Official or Community, whatever its `profile` says.
- In the third-party mark, the key comes first and the name is quoted. The name is the one
  the operator or person gave the registry when adding it, never the catalog's own name, so
  a name such as "zaun-official" cannot read as a mark.
- The Official and Community marks have equal visual weight and clearly different shapes.
- When the same `app_id` is in more than one registry, a client shows the registry it will
  actually install from.

## Advisories and yanked releases

These are not trust signals, but clients show them next to the signals:

- An advisory that covers the release, and is not withdrawn, is shown with its severity and
  summary, at install, at update and on every check.
- A yanked release is never offered as latest. It is installed only when its version is
  named and the person confirms. A host with it installed shows the reason.
- A release signed by a key in a catalog's `revoked_keys` is never offered as latest, and a
  client refuses to install it from that registry, even when its version is named and
  confirmed. A host already running it shows a warning and keeps running it: a registry
  cannot stop a bot. Revocations in other registries' catalogs are shown as warnings.
