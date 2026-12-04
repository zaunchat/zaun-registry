# Governance

Version 1. Status: draft. Part of the [registry specification](registry-spec.md).

This document says how the Zaun project runs its two registries, `official-bots` and
`community-bots`. It covers who decides what, how names and disputes are handled, and what
happens when something goes wrong. Each registry's `CONTRIBUTING.md` and `SECURITY.md` give
the same rules in short form for publishers.

Anyone can run an independent registry with other rules. The last section says how those
differ.

## Roles

- **Publisher**: a person or group with a file in `publishers/`. Its **maintainers** are the
  GitHub accounts listed there, by numeric account id. Only they may change the publisher's
  file and its bots.
- **Registry maintainers**: the `registry-maintainers` team of the registry's GitHub
  organisation. They review and merge pull requests, apply the gating labels, write
  advisories and collections, and handle reports and disputes. They are the only people with
  triage rights or higher on a registry repository.
- **Core team**: the `core` team. It owns the workflow files, `registry.toml` and this
  policy. It holds the registry signing keys, which live only in each repository's `publish`
  Environment. In the official registry, only the core team merges.
- **Host operators**: whoever runs a `zaun-host`. They decide what runs on their host. A
  registry never decides that for them.

Registry maintainers and the core team use two-factor authentication on GitHub. A member who
leaves either team is removed from it at once.

## How a change is reviewed

Every change is a pull request. A merge needs two things:

1. The `zaun-registry/validate` check passes. It runs the pinned `zreg` binary on the pull
   request, read as data. Nothing from the pull request is run.
2. A registry maintainer approves the pull request after its last push. A new push dismisses
   earlier approvals.

A green check never merges anything by itself. Nobody can push to `main` directly, force
push, or skip the rules.

### What the automated check proves

- The package is a well-formed `.zbot` file. Its signature verifies, and the key that signed
  it is an active key of the bot's publisher.
- The signing key is the same as for the bot's earlier releases, unless a maintainer allowed
  a key transition.
- The manifest passes the host's own rules, and the bot targets a world hosts can run.
- The release is newer than every earlier one. Merged release rows are never changed, except
  to be yanked.
- The author may make the change: they are a maintainer of the publisher, read from `main`,
  never from the pull request.
- The `app_id` sits under a namespace the publisher holds.
- Text, links, pictures and previews follow the format rules.

### What the maintainer reads

The check posts a review comment. The maintainer reads it, and follows its links:

- the permissions, capabilities and network hosts the release adds, compared with the
  previous release;
- the compare link to the source changes since the previous release;
- new publishers, new maintainers, new keys and changed key status;
- new names, and names that look like existing ones;
- the listing, README and pictures, for misleading or harmful content.

The labels `expands-permissions`, `new-publisher` and `new-bot` mark the changes that need
the closest look.

### What review does not prove

A listing is not a security audit. Review does not prove:

- that the bot is safe or honest. Nobody runs it.
- that the package was built from the linked source. Build provenance, when present, says
  which workflow built it. It does not say what the source does.
- that the publisher is who they claim to be. A GitHub link proves control of an account. A
  verified namespace proves control of a domain or login when it was checked.
- that commands, previews, screenshots or "why" texts are true. They are the publisher's own
  words.
- that a later version behaves like the one reviewed.
- that the bot is maintained.

Hosts and the Zaun app show each trust signal on its own, and never one "verified" mark. See
[trust-signals.md](trust-signals.md).

## Gating labels

Two labels let a maintainer approve what the rules would otherwise refuse:

- `maintainer-override`, for example: a transfer; a change to a publisher file by someone
  who is not its maintainer; a new maintainer added without their own approval; a name with
  "Zaun" or "Official" in it, or one that looks like another; a failed domain proof; a
  source repository whose id differs from the bot's earlier releases. It never lets anyone
  but a registry maintainer repair a publisher, listing or releases file that no longer
  parses: only a registry maintainer opens that change.
- `key-transition`: a release signed by a new key. The author must already be a maintainer of
  the publisher.

They count only when a registry maintainer other than the change's author applied them, and
that maintainer has approved the pull request's current commit. GitHub never counts an
author's approval of their own change, so a change a maintainer opens needs a second
maintainer for any gating label, as it does for the approval to merge. The check asks GitHub who applied each label and who approved
which commit, and fails when it cannot tell. So a maintainer reads the latest commits,
approves, then applies the label. After a new push the old approval no longer counts: the
maintainer reviews the new commits, approves again and applies the label again. An approval
alone does not start the check, so the maintainer re-runs it or applies the label after
approving.

The labels `expands-permissions`, `new-publisher` and `new-bot` are informational. The check
sets them.

## Names and namespaces

Every `app_id` sits under a namespace its publisher holds. Namespaces are first come, first
served, with proof:

- **GitHub namespace**, `io.github.<login>`: held by the publisher whose maintainer claimed it
  while their GitHub login was `<login>`. It stays with the publisher if the account is
  renamed.
- **Domain namespace**, such as `org.example`: held once a release under it is merged, and
  `https://example.org/.well-known/zaun-publisher.txt` lists a key of the publisher.

A claim in a publisher file that is not held reserves nothing and blocks nobody. Two
publishers never hold overlapping namespaces.

`chat.zaun` and `org.zaun` belong to the official registry. The community registry refuses
every `app_id` that the official catalog lists.

## Impersonation and squatting

Maintainers refuse or remove:

- a bot or publisher name that pretends to be another person, project or organisation;
- a name that looks like an existing one (the check flags look-alike letters);
- a name containing "Zaun" or "Official", unless the Zaun project publishes it;
- a listing whose text, icon or screenshots suggest an endorsement it does not have;
- a namespace claim, bot or name taken only to hold it from someone else.

A claim that is not held can be removed by a registry maintainer at any time. A held
namespace or a published bot changes hands only through a dispute.

## Disputes and transfers

Use the "Publisher or name dispute" issue form. Say what you ask for and why it is yours. For
a domain namespace, the proof file on the domain is the strongest evidence.

- **Transfer by agreement.** The current publisher agrees in the issue or the pull request.
  A registry maintainer makes the change, or approves it with `maintainer-override`.
- **Transfer without agreement.** Maintainers decide from the evidence: control of the
  domain, the source repository and the original GitHub account. They explain the decision
  in the issue.

A transfer moves the listing. It does not move the signing key. Hosts trust the key they
installed first, so a release from the new publisher, signed with its own key, needs
`key-transition`. Every host that installed the bot must then reinstall it.

## Abandoned bots

The registry does not check that bots are maintained. It shows how recent each release is.

A bot whose publisher stops answering stays listed. If it breaks, misleads or becomes unsafe,
maintainers handle it like any other report: a yank, an advisory or a delisting. Someone who
wants to take over an abandoned bot opens a dispute. Maintainers try to reach the publisher
through its maintainers' GitHub accounts and the bot's support link before they decide.

A fork of an abandoned bot can always be published under the new publisher's own namespace.

## Copyright and takedowns

Report a bot that copies your work with the "Report a bot" issue form. If the report needs
to stay private, use the repository's private security report instead.

Maintainers check the claim and may ask the publisher to answer. They can delist the bot
with an advisory. The publisher can appeal (see below).

Packages, pictures and source code are hosted on GitHub: in the publisher's own repository
and in the registry's release copies. GitHub's own copyright process applies to all of them.
A takedown by GitHub of a release copy stops the registry from publishing until maintainers
delist the bot.

## Malicious packages

A bot that steals data, abuses its grants or hides what it does is reported privately, from
the registry repository's Security tab. Do not open a public issue.

Maintainers then:

1. confirm the report, and keep it private while they work;
2. delist the bot, or the affected versions, with an advisory;
3. revoke the publisher's key, when it was used to sign the malicious package without the
   publisher's knowledge;
4. publish the advisory, which reaches hosts on their next update check.

The registry cannot turn off a bot on any host. See "Delisting and local disable".

## Vulnerability disclosure

- **A bug in a bot**: report it to the bot's publisher first, through its source repository.
  If the publisher does not answer, or the bot is being abused now, report it privately to
  the registry.
- **A bug in the registry rules, `zreg` or the reusable workflows**: report it privately to
  the zaun-registry repository.
- **A bug in `zbot` or the bot SDKs**: report it privately to the zaun-bot repository.
- **A bug in the host or its sandbox**: report it privately to the zaun-community repository.

Reports go through GitHub private vulnerability reporting. The receiving side confirms the
report, works on a fix with the reporter, and publishes when the fix is out. For a listed
bot, the registry publishes an advisory naming the fixed version.

## Advisories and yanking

- **Yanking** withdraws one release. The publisher, or a maintainer, sets
  `yanked = "<reason>"` on its row. A yanked release stays in the history but is never
  offered as latest. A yank cannot be undone.
- **An advisory** is written by maintainers in `advisories/ZBA-<year>-<number>.toml`. It names
  the affected bot and version range, the severity, and the fixed version if there is one.
  Hosts show it at install, at update and on every check.
- **A withdrawn advisory** was published in error. It stays in the catalog, marked withdrawn,
  and affects nothing.

## Delisting and local disable

**Delisting** removes a bot from the catalog. Maintainers do it with an advisory that sets
`delisted = true`. The advisory stays, so hosts and the app can say why the bot is gone. A
published bot's directory is never deleted; the publish workflow refuses to continue if it
is.

**Local disable** is what a host operator does on their own host. The registry cannot do it.
A delisted bot keeps running on every host that installed it until its operator removes it.
Hosts show the advisory, and the operator decides.

## Compromised keys

A publisher key is compromised when someone else may hold the secret key file.

1. The publisher reports it privately at once.
2. The publisher sets the key's `status` to `"revoked"`, with the date, in their publisher
   file. If the publisher cannot act, a maintainer revokes it instead.
3. A maintainer publishes an advisory that lists the key in `revoked_keys` and names the
   affected bots. The advisory tells hosts what happened and what to do.
4. The catalog lists the key in `revoked_keys`. Every release it signed is treated as
   yanked.
5. Hosts that installed the publisher's bots from this registry refuse updates signed by the
   key and flag the installed bots. The operator decides what to do.

A revocation applies only within its own registry. Another registry's catalog shows it as a
warning.

Packages signed with the stolen key outside the registry, such as files sent directly to an
operator, are still accepted by hosts that trust that key, until their operator acts.

## Key rotation and its limits

Hosts trust the key of a bot's first install. An update signed by another key is refused. So
a new key always means a reinstall on every host.

To change keys:

1. Make a new key with `zbot keygen`.
2. Open a pull request that adds it to your publisher file. Set the old key to `"retired"`,
   or `"revoked"` if it leaked. Key rows are never removed, and a status only moves forward:
   active, then retired, then revoked.
3. After it merges, release with the new key. The pull request needs `key-transition`. The
   catalog marks the release as a key change, and hosts treat it as a new install.

A lost key cannot be recovered and cannot sign again. Keep a backup of the key file
somewhere safe and offline.

## The registry key

Each registry has one key, which signs its catalog. It lives only in the `publish`
Environment of the registry repository, which only `main` can use. Hosts and the app pin
it.

If a registry key leaks, the core team makes a new key and publishes the new public key.
Clients and hosts need a new release or a configuration change to trust it. Until then, the
old key can sign catalogs until the last one it signed expires, and longer for clients that
never update their configuration.

## Stale pull requests

A pull request that waits on its author for 14 days gets a reminder. If there is no answer
14 days after that, a maintainer closes it. The author can reopen it at any time.

## Appeals

Any decision can be appealed: a refused pull request, a removed name, a transfer, a yank by a
maintainer, a delisting.

1. Comment on the issue or pull request, or open a new dispute issue that links to it. For a
   private matter, use a private security report.
2. A registry maintainer who did not make the first decision reviews the appeal, where the
   team has one.
3. The core team decides appeals that maintainers cannot settle. Its decision is final for
   the Zaun project's registries.

A publisher can always publish in an independent registry instead.

## Independent registries

Anyone can run a registry with `zreg init --profile private`. It uses the same formats, tools
and workflows, and its own rules and maintainers. It differs from the Zaun project's
registries in these ways:

- **It never shows Official or Community.** Those marks come only from the pinned official
  and community keys, never from a catalog's own content. A host or the app shows an
  independent registry as "From key ⟨first 8 characters of its key id⟩ · “⟨name⟩”", where
  the name is the one the operator or person gave it.
- **It is trusted only where someone added it.** A host operator, or a person in the app,
  adds its catalog URL and public key.
- **It cannot use the reserved namespaces** `chat.zaun` and `org.zaun`.
- **Its revocations and advisories apply only to bots installed from it.**
- **This policy does not bind it.** Its own `CONTRIBUTING.md` and `SECURITY.md` say how it
  works.

The Zaun project cannot remove a bot from an independent registry, and an independent
registry cannot remove one from the Zaun project's registries.
